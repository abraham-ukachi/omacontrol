//! Still frames of the host desktop.
//!
//! A frame is one JPEG, captured with `grim` and scaled down with ImageMagick before it goes on
//! the wire. The phone asks for a frame when it wants one, so an idle session costs nothing.

use std::io;
use std::process::{Command, Stdio};

use base64::Engine;

use crate::display;

/// The longest edge, in pixels, of a frame sent to the phone.
pub const MAX_EDGE: u32 = 720;
/// JPEG quality for the wire; a desktop reads fine at this size.
const QUALITY: u8 = 45;

/// One frame as base64 JPEG, with the size the phone should draw it at.
pub fn capture(monitor: Option<&str>) -> io::Result<(String, u32, u32)> {
    let monitors = display::monitors()?;
    let source = monitors
        .iter()
        .find(|m| Some(m.name.as_str()) == monitor)
        .or_else(|| monitors.iter().find(|m| m.focused))
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no monitor to capture"))?;
    let (width, height) = scaled(source.width.max(1), source.height.max(1));
    let jpeg = grab(monitor)?;
    let scaled = if (width, height) == (source.width, source.height) {
        jpeg
    } else {
        resize(&jpeg, width, height)?
    };
    let encoded = base64::engine::general_purpose::STANDARD.encode(&scaled);
    Ok((encoded, width, height))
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

fn grab(monitor: Option<&str>) -> io::Result<Vec<u8>> {
    let mut args = vec!["-t", "jpeg", "-q", "50"];
    if let Some(name) = monitor {
        args.extend(["-o", name]);
    }
    args.push("-");
    let output = Command::new("grim")
        .args(&args)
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
    let mut child = Command::new("magick")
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

    #[test]
    fn frames_are_scaled_to_the_longest_edge() {
        assert_eq!(scaled(1920, 1080), (720, 405));
        assert_eq!(scaled(3840, 2160), (720, 405));
        assert_eq!(scaled(640, 480), (640, 480));
        assert_eq!(scaled(1, 1), (1, 1));
    }
}
