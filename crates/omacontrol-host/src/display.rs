//! What the host can show and control about its displays.
//!
//! Monitors come from Hyprland, the backlight from `brightnessctl`. External monitors that only
//! answer to DDC/CI are not driven here: the phone is told what the host actually changed instead
//! of being promised a level the host cannot set.

use std::io;
use std::process::Command;

use omacontrol_core::host::MonitorInfo;
use serde::Deserialize;

#[derive(Debug, Deserialize)]
struct HyprMonitor {
    name: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    width: u32,
    #[serde(default)]
    height: u32,
    #[serde(default)]
    focused: bool,
    #[serde(default = "yes", rename = "dpmsStatus")]
    dpms_status: bool,
}

fn yes() -> bool {
    true
}

/// The monitors Hyprland knows about, in its own order.
pub fn monitors() -> io::Result<Vec<MonitorInfo>> {
    let output = Command::new("hyprctl")
        .args(["monitors", "-j"])
        .output()
        .map_err(|error| io::Error::new(error.kind(), format!("hyprctl: {error}")))?;
    if !output.status.success() {
        return Err(io::Error::other(format!(
            "hyprctl monitors: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        )));
    }
    parse_monitors(&String::from_utf8_lossy(&output.stdout))
}

/// Parse `hyprctl monitors -j`. Kept separate so the shape is tested without a display.
pub fn parse_monitors(json: &str) -> io::Result<Vec<MonitorInfo>> {
    let monitors: Vec<HyprMonitor> = serde_json::from_str(json).map_err(|error| {
        io::Error::new(io::ErrorKind::InvalidData, format!("monitors: {error}"))
    })?;
    Ok(monitors
        .into_iter()
        .map(|monitor| MonitorInfo {
            name: monitor.name,
            description: monitor.description,
            width: monitor.width,
            height: monitor.height,
            focused: monitor.focused,
            dpms: monitor.dpms_status,
        })
        .collect())
}

/// The internal backlight as a percentage, when the host has one.
pub fn brightness() -> Option<u8> {
    let get = read("brightnessctl", &["get"]).ok()?;
    let max = read("brightnessctl", &["max"]).ok()?;
    percent(get.trim().parse().ok()?, max.trim().parse().ok()?)
}

/// `get` out of `max` as 0-100, rounded.
pub fn percent(get: u64, max: u64) -> Option<u8> {
    if max == 0 {
        return None;
    }
    let value = ((get as u128 * 100 + max as u128 / 2) / max as u128) as u64;
    u8::try_from(value.min(100)).ok()
}

pub fn set_brightness(percent: u8) -> io::Result<()> {
    let percent = percent.min(100);
    let output = Command::new("brightnessctl")
        .args(["set", &format!("{percent}%")])
        .output()
        .map_err(|error| io::Error::new(error.kind(), format!("brightnessctl: {error}")))?;
    if output.status.success() {
        Ok(())
    } else {
        Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            format!(
                "brightnessctl set {}%: {}. Add the Omarchy user to the `video` group.",
                percent,
                String::from_utf8_lossy(&output.stderr).trim()
            ),
        ))
    }
}

/// Focus a monitor by name, so the phone's view and keystrokes land where the user is looking.
pub fn focus(name: &str) -> io::Result<()> {
    let output = Command::new("hyprctl")
        .args(["dispatch", "focusmonitor", name])
        .output()
        .map_err(|error| io::Error::new(error.kind(), format!("hyprctl: {error}")))?;
    if output.status.success() {
        Ok(())
    } else {
        Err(io::Error::other(format!(
            "focusmonitor {name}: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        )))
    }
}

fn read(program: &str, args: &[&str]) -> io::Result<String> {
    let output = Command::new(program).args(args).output()?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).to_string())
    } else {
        Err(io::Error::other(format!(
            "{program}: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_the_monitors_hyprland_reports() {
        let json = r#"[
            {"name":"eDP-1","description":"AU Optronics 0xFCAD","width":1920,"height":1080,
             "focused":true,"dpmsStatus":true},
            {"name":"HDMI-A-1","description":"Dell U2720Q","width":2560,"height":1440,
             "focused":false,"dpmsStatus":false}
        ]"#;
        let monitors = parse_monitors(json).unwrap();
        assert_eq!(monitors.len(), 2);
        assert_eq!(monitors[0].name, "eDP-1");
        assert!(monitors[0].focused);
        assert!(monitors[0].dpms);
        assert_eq!(monitors[1].width, 2560);
        assert!(!monitors[1].dpms);
    }

    #[test]
    fn backlight_percent_rounds_and_clamps() {
        assert_eq!(percent(0, 65535), Some(0));
        assert_eq!(percent(65535, 65535), Some(100));
        assert_eq!(percent(34078, 65535), Some(52));
        assert_eq!(percent(5, 0), None);
    }

    #[test]
    fn rejects_a_monitors_reply_that_is_not_json() {
        assert!(parse_monitors("not json").is_err());
    }
}
