//! Still frames of the host desktop.
//!
//! A frame is one JPEG of one monitor (the focused one unless the phone names another),
//! captured and scaled down by `grim` itself (`-s`, straight to JPEG), so a frame costs
//! one process. A `grim` too old for `-s` falls back to a full-size capture scaled with
//! ImageMagick. The phone either asks for a frame (`ScreenCapture`) or opens a frame
//! stream (`ScreenStream`, see `server.rs`) on a connection of its own.
//!
//! Every frame says how big its monitor is in the compositor's layout (logical pixels),
//! the space the pointer moves in, so the phone maps a drag on the small JPEG to the
//! real screen.

use std::io;
use std::process::Stdio;

use base64::Engine;
use omacontrol_core::host::MonitorInfo;

use crate::display;

/// The longest edge, in pixels, of a frame sent to the phone.
pub const MAX_EDGE: u32 = 720;
/// JPEG quality for the wire; a desktop reads fine at this size.
const QUALITY: u8 = 45;

/// One captured frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Captured {
    /// JPEG bytes as base64.
    pub image: String,
    /// The size the frame was scaled to.
    pub width: u32,
    pub height: u32,
    /// The monitor's layout size (logical pixels), for the phone's pointer.
    pub source_width: u32,
    pub source_height: u32,
}

/// One frame of `monitor` (or the focused one), reading the monitor list first.
pub fn capture(monitor: Option<&str>) -> io::Result<Captured> {
    let monitors = display::monitors()?;
    capture_from(&monitors, monitor)
}

/// One frame of `monitor` (or the focused one) from a monitor list read earlier, so a
/// stream reads `hyprctl` once in a while rather than once per frame.
pub fn capture_from(monitors: &[MonitorInfo], monitor: Option<&str>) -> io::Result<Captured> {
    let source = pick(monitors, monitor)
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no monitor to capture"))?;
    let (source_width, source_height) = source.pointer_size();
    let (width, height) = scaled(source_width.max(1), source_height.max(1));
    let jpeg = match grab(&source.name, Some(grim_factor(source_width, source_height))) {
        Ok(jpeg) => jpeg,
        // A grim without `-s`: the full frame, scaled here.
        Err(_) => {
            let full = grab(&source.name, None)?;
            resize(&full, width, height)?
        }
    };
    Ok(Captured {
        image: base64::engine::general_purpose::STANDARD.encode(&jpeg),
        width,
        height,
        source_width,
        source_height,
    })
}

/// The monitor a capture shows: the named one, else the focused one, else the first.
pub fn pick<'a>(monitors: &'a [MonitorInfo], monitor: Option<&str>) -> Option<&'a MonitorInfo> {
    monitors
        .iter()
        .find(|m| Some(m.name.as_str()) == monitor)
        .or_else(|| monitors.iter().find(|m| m.focused))
        .or_else(|| monitors.first())
}

/// The size a source of `width`x`height` is sent at, never above [`MAX_EDGE`].
pub fn scaled(width: u32, height: u32) -> (u32, u32) {
    let longest = width.max(height).max(1);
    if longest <= MAX_EDGE {
        return (width, height);
    }
    let width = ((width as u64 * MAX_EDGE as u64) / longest as u64) as u32;
    let height = ((height as u64 * MAX_EDGE as u64) / longest as u64) as u32;
    (width.max(1), height.max(1))
}

/// `grim -s`: grim draws an output at its layout size times this factor, so the frame
/// comes out at [`scaled`]'s size without a second tool.
pub fn grim_factor(logical_width: u32, logical_height: u32) -> f64 {
    let longest = logical_width.max(logical_height).max(1);
    (f64::from(MAX_EDGE) / f64::from(longest)).min(1.0)
}

fn grab(output: &str, factor: Option<f64>) -> io::Result<Vec<u8>> {
    let quality = QUALITY.to_string();
    let factor = factor.map(|f| format!("{f:.4}"));
    let mut args = vec!["-t", "jpeg", "-q", quality.as_str(), "-o", output];
    if let Some(factor) = factor.as_deref() {
        args.extend(["-s", factor]);
    }
    args.push("-");
    let output = crate::tool("grim")
        .args(&args)
        .stdin(Stdio::null())
        .output()
        .map_err(|error| io::Error::new(error.kind(), format!("grim: {error}")))?;
    if output.status.success() && !output.stdout.is_empty() {
        Ok(output.stdout)
    } else {
        Err(io::Error::other(format!(
            "grim: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        )))
    }
}

fn resize(jpeg: &[u8], width: u32, height: u32) -> io::Result<Vec<u8>> {
    let mut child = crate::tool("magick")
        .args([
            "-",
            "-resize",
            &format!("{width}x{height}!"),
            "-quality",
            &QUALITY.to_string(),
            "jpeg:-",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| io::Error::new(error.kind(), format!("magick: {error}")))?;
    if let Some(mut stdin) = child.stdin.take() {
        use std::io::Write;
        let _ = stdin.write_all(jpeg);
    }
    let output = child
        .wait_with_output()
        .map_err(|error| io::Error::new(error.kind(), format!("magick: {error}")))?;
    if output.status.success() && !output.stdout.is_empty() {
        Ok(output.stdout)
    } else {
        Err(io::Error::other("magick could not scale the frame"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn monitor(name: &str, focused: bool) -> MonitorInfo {
        MonitorInfo {
            name: name.into(),
            description: String::new(),
            width: 2880,
            height: 1800,
            focused,
            dpms: true,
            logical_width: 1440,
            logical_height: 900,
        }
    }

    #[test]
    fn frames_are_scaled_to_the_longest_edge() {
        assert_eq!(scaled(1920, 1080), (720, 405));
        assert_eq!(scaled(3840, 2160), (720, 405));
        assert_eq!(scaled(640, 480), (640, 480));
        assert_eq!(scaled(1, 1), (1, 1));
    }

    #[test]
    fn grim_scales_the_layout_size_down_to_the_frame() {
        // A 2880x1800 panel at scale 2 is 1440x900 in the layout: grim -s 0.5 gives
        // the 720x450 frame directly.
        assert_eq!(grim_factor(1440, 900), 0.5);
        assert_eq!(
            ((1440.0 * grim_factor(1440, 900)) as u32, (900.0 * grim_factor(1440, 900)) as u32),
            scaled(1440, 900)
        );
        // Small outputs are never blown up.
        assert_eq!(grim_factor(640, 480), 1.0);
        assert_eq!(grim_factor(0, 0), 1.0);
    }

    #[test]
    fn captures_the_named_then_the_focused_then_the_first_monitor() {
        let monitors = [monitor("eDP-1", false), monitor("DP-1", true)];
        assert_eq!(pick(&monitors, Some("eDP-1")).unwrap().name, "eDP-1");
        assert_eq!(pick(&monitors, None).unwrap().name, "DP-1");
        assert_eq!(pick(&monitors, Some("HDMI-A-9")).unwrap().name, "DP-1");
        let unfocused = [monitor("eDP-1", false)];
        assert_eq!(pick(&unfocused, None).unwrap().name, "eDP-1");
        assert!(pick(&[], None).is_none());
    }
}
