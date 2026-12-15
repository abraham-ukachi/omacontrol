//! Injecting keyboard and pointer input on the host.
//!
//! The host talks to `ydotoold` over its own private socket, so nothing is injected into the
//! user's session through a shared, world-reachable daemon. The daemon is started on demand and
//! stopped with the host. `uinput` access is needed (the Omarchy user is in the `input` group);
//! when it is missing, injection fails with a message the phone can show.

use std::io;
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::time::{Duration, Instant};

use omacontrol_core::host::keycode;

/// How long to wait for `ydotoold` to create its socket.
const DAEMON_TIMEOUT: Duration = Duration::from_secs(3);

pub struct InputInjector {
    socket: PathBuf,
    daemon: Option<Child>,
    /// The virtual wheel device, opened on the first scroll.
    wheel: Option<crate::wheel::WheelDevice>,
}

impl InputInjector {
    /// A private socket inside the host's data directory.
    pub fn new(data_dir: &Path) -> Self {
        Self {
            socket: data_dir.join("ydotool.sock"),
            daemon: None,
            wheel: None,
        }
    }

    pub fn socket(&self) -> &Path {
        &self.socket
    }

    /// Whether the tools this host needs are installed.
    pub fn tools_present() -> bool {
        crate::tool("ydotool")
            .arg("--help")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok()
            && crate::tool("ydotoold")
                .arg("--help")
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .is_ok()
    }

    fn ensure_daemon(&mut self) -> io::Result<()> {
        if self.daemon.is_some() {
            return Ok(());
        }
        if self.socket.exists() {
            return Ok(());
        }
        let child = crate::tool("ydotoold")
            .arg("--socket-path")
            .arg(&self.socket)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|error| injection_error(&error))?;
        let deadline = Instant::now() + DAEMON_TIMEOUT;
        while Instant::now() < deadline {
            if self.socket.exists() {
                self.daemon = Some(child);
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        self.daemon = Some(child);
        Err(injection_error(&io::Error::new(
            io::ErrorKind::TimedOut,
            "ydotoold did not start",
        )))
    }

    /// Starts `ydotoold` ahead of the first click, so the first input of a session
    /// answers within the phone's reply time instead of waiting for the daemon.
    pub fn warm_up(&mut self) {
        let _ = self.ensure_daemon();
    }

    fn run(&mut self, args: &[&str]) -> io::Result<()> {
        self.ensure_daemon()?;
        let output = crate::tool("ydotool")
            .args(args)
            .env("YDOTOOL_SOCKET", &self.socket)
            .stdin(Stdio::null())
            .output()
            .map_err(|error| injection_error(&error))?;
        if output.status.success() {
            Ok(())
        } else {
            let message = String::from_utf8_lossy(&output.stderr);
            Err(injection_error(&io::Error::other(
                message.trim().to_string(),
            )))
        }
    }

    /// Scrolls by whole wheel ticks (positive `dy` down), through the host's own
    /// `uinput` wheel device. `ydotool` has no scroll, so this bypasses it.
    pub fn scroll(&mut self, dx: i32, dy: i32) -> io::Result<()> {
        if dx == 0 && dy == 0 {
            return Ok(());
        }
        if self.wheel.is_none() {
            self.wheel =
                Some(crate::wheel::WheelDevice::open().map_err(|error| injection_error(&error))?);
        }
        self.wheel
            .as_mut()
            .expect("the wheel device")
            .scroll(dx, dy)
    }

    pub fn move_relative(&mut self, dx: i32, dy: i32) -> io::Result<()> {
        if dx == 0 && dy == 0 {
            return Ok(());
        }
        let (dx, dy) = (dx.to_string(), dy.to_string());
        self.run(&["mousemove", "--", &dx, &dy])
    }

    pub fn move_to(&mut self, x: i32, y: i32) -> io::Result<()> {
        let (x, y) = (x.to_string(), y.to_string());
        self.run(&["mousemove", "--absolute", &x, &y])
    }

    pub fn button(&mut self, button: &str, down: bool) -> io::Result<()> {
        let code = button_code(button).ok_or_else(|| {
            injection_error(&io::Error::new(
                io::ErrorKind::InvalidInput,
                "unknown button",
            ))
        })?;
        // ydotool encodes "down" as 0x40 and "up" as 0x80 on top of the button number.
        let value = if down { code | 0x40 } else { code | 0x80 };
        let arg = format!("0x{value:02X}");
        self.run(&["click", &arg])
    }

    pub fn click(&mut self, button: &str) -> io::Result<()> {
        let code = button_code(button).ok_or_else(|| {
            injection_error(&io::Error::new(
                io::ErrorKind::InvalidInput,
                "unknown button",
            ))
        })?;
        let arg = format!("0x{:02X}", code | 0xC0);
        self.run(&["click", &arg])
    }

    pub fn key(&mut self, key: &str, down: bool) -> io::Result<()> {
        let code = keycode(key).ok_or_else(|| {
            injection_error(&io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("unknown key: {key}"),
            ))
        })?;
        let arg = format!("{}:{}", code, if down { 1 } else { 0 });
        self.run(&["key", &arg])
    }

    pub fn text(&mut self, text: &str) -> io::Result<()> {
        if text.is_empty() {
            return Ok(());
        }
        self.run(&["type", text])
    }
}

impl Drop for InputInjector {
    fn drop(&mut self) {
        if let Some(mut child) = self.daemon.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        let _ = std::fs::remove_file(&self.socket);
    }
}

/// The ydotool button number for a name the phone sends.
pub fn button_code(button: &str) -> Option<u8> {
    match button.trim().to_ascii_lowercase().as_str() {
        "left" => Some(0x00),
        "right" => Some(0x01),
        "middle" => Some(0x02),
        _ => None,
    }
}

fn injection_error(error: &io::Error) -> io::Error {
    io::Error::new(
        error.kind(),
        format!(
            "{error}. Input needs ydotool and ydotoold, and the Omarchy user in the `input` group for /dev/uinput."
        ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn button_names_map_to_wire_values() {
        assert_eq!(button_code("left"), Some(0x00));
        assert_eq!(button_code("RIGHT"), Some(0x01));
        assert_eq!(button_code("middle"), Some(0x02));
        assert_eq!(button_code("wheel"), None);
    }

    #[test]
    fn socket_lives_with_the_host_data() {
        let injector = InputInjector::new(Path::new("/tmp/omacontrol-test"));
        assert_eq!(
            injector.socket(),
            Path::new("/tmp/omacontrol-test/ydotool.sock")
        );
    }
}
