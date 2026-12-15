//! What the host can show and control about its displays.
//!
//! Monitors come from Hyprland, the backlight from `brightnessctl`. External monitors that only
//! answer to DDC/CI are not driven here: the phone is told what the host actually changed instead
//! of being promised a level the host cannot set.

use std::io;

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
    #[serde(default = "one")]
    scale: f64,
    #[serde(default)]
    transform: u32,
}

fn one() -> f64 {
    1.0
}

fn yes() -> bool {
    true
}

/// The monitors Hyprland knows about, in its own order.
pub fn monitors() -> io::Result<Vec<MonitorInfo>> {
    let output = crate::tool("hyprctl")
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
        .map(|monitor| {
            let (logical_width, logical_height) = logical(&monitor);
            MonitorInfo {
            name: monitor.name,
            description: monitor.description,
            width: monitor.width,
            height: monitor.height,
            focused: monitor.focused,
            dpms: monitor.dpms_status,
            logical_width,
            logical_height,
            }
        })
        .collect())
}

/// The monitor's size in Hyprland's layout: the pointer moves in these units.
fn logical(monitor: &HyprMonitor) -> (u32, u32) {
    omacontrol_core::host::logical_size(
        monitor.width.max(1),
        monitor.height.max(1),
        monitor.scale,
        monitor.transform,
    )
}

/// Where the kernel lists the backlights.
const BACKLIGHT_ROOT: &str = "/sys/class/backlight";

/// One backlight from `/sys/class/backlight`: its device name and raw range.
///
/// The phone speaks percent of `max_brightness`, both ways: what it reads and what it sets go
/// through [`percent`] and [`raw_for_percent`] on the same device, so a value set from the phone
/// reads back as the same value, and a change made on the laptop shows on the phone's scale.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Backlight {
    pub name: String,
    pub dir: std::path::PathBuf,
    pub max: u64,
}

impl Backlight {
    /// The backlight the laptop's own panel uses under `root`: a `firmware` one first (ACPI,
    /// what the brightness keys drive), then `platform`, then `raw` (GPU drivers), and by name
    /// within each kind so the choice never changes between two reads.
    pub fn find(root: &std::path::Path) -> Option<Backlight> {
        let mut found: Vec<(u8, Backlight)> = std::fs::read_dir(root)
            .ok()?
            .filter_map(|entry| {
                let entry = entry.ok()?;
                let dir = entry.path();
                let max: u64 = read_number(&dir.join("max_brightness"))?;
                if max == 0 {
                    return None;
                }
                let kind = std::fs::read_to_string(dir.join("type")).unwrap_or_default();
                let rank = match kind.trim() {
                    "firmware" => 0,
                    "platform" => 1,
                    _ => 2,
                };
                Some((
                    rank,
                    Backlight {
                        name: entry.file_name().to_string_lossy().into_owned(),
                        dir,
                        max,
                    },
                ))
            })
            .collect();
        found.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.name.cmp(&b.1.name)));
        found.into_iter().next().map(|(_, backlight)| backlight)
    }

    /// The raw level the panel is at: `actual_brightness` (what the hardware reports) when the
    /// driver has it, the requested `brightness` otherwise.
    pub fn raw(&self) -> Option<u64> {
        read_number(&self.dir.join("actual_brightness"))
            .or_else(|| read_number(&self.dir.join("brightness")))
            .map(|raw| raw.min(self.max))
    }

    /// The level as percent of `max_brightness`.
    pub fn percent(&self) -> Option<u8> {
        percent(self.raw()?, self.max)
    }

    /// Sets the level to `percent` of `max_brightness`, through the `brightness` file when this
    /// user may write it (a udev rule, root) and `brightnessctl -d <name> set <raw>` otherwise
    /// (it goes through logind), so both paths use the same raw value. Returns the level the
    /// panel reports afterwards.
    pub fn set_percent(&self, percent: u8) -> io::Result<u8> {
        let raw = raw_for_percent(percent, self.max);
        if std::fs::write(self.dir.join("brightness"), raw.to_string()).is_err() {
            let output = crate::tool("brightnessctl")
                .args(["-d", &self.name, "set", &raw.to_string()])
                .output()
                .map_err(|error| io::Error::new(error.kind(), format!("brightnessctl: {error}")))?;
            if !output.status.success() {
                return Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    format!(
                        "brightnessctl -d {} set {raw}: {}. Add the Omarchy user to the `video` group.",
                        self.name,
                        String::from_utf8_lossy(&output.stderr).trim()
                    ),
                ));
            }
        }
        // `actual_brightness` can lag the request by a frame on some panels; the request is
        // what the phone asked for, so fall back to it rather than to a stale read.
        Ok(self
            .percent()
            .filter(|now| raw_for_percent(*now, self.max) == raw)
            .unwrap_or_else(|| self::percent(raw, self.max).unwrap_or(percent.min(100))))
    }
}

fn read_number(path: &std::path::Path) -> Option<u64> {
    std::fs::read_to_string(path).ok()?.trim().parse().ok()
}

/// The internal backlight as a percentage, when the host has one.
pub fn brightness() -> Option<u8> {
    if let Some(backlight) = Backlight::find(std::path::Path::new(BACKLIGHT_ROOT)) {
        return backlight.percent();
    }
    // No sysfs backlight (a container, an unusual driver): brightnessctl's own default device.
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

/// The raw level for `percent` of `max`, rounded to the nearest step, so that
/// `percent(raw_for_percent(p, max), max) == p` whenever `max` has at least 100 steps. Any
/// non-zero percent stays at least one step, so a low setting never blanks the panel.
pub fn raw_for_percent(percent: u8, max: u64) -> u64 {
    let percent = u128::from(percent.min(100));
    let raw = ((percent * max as u128 + 50) / 100) as u64;
    if percent > 0 { raw.max(1) } else { 0 }
}

/// Sets the backlight to `percent` and returns the level it reads afterwards.
pub fn set_brightness(percent: u8) -> io::Result<u8> {
    let percent = percent.min(100);
    if let Some(backlight) = Backlight::find(std::path::Path::new(BACKLIGHT_ROOT)) {
        return backlight.set_percent(percent);
    }
    let output = crate::tool("brightnessctl")
        .args(["set", &format!("{percent}%")])
        .output()
        .map_err(|error| io::Error::new(error.kind(), format!("brightnessctl: {error}")))?;
    if output.status.success() {
        Ok(brightness().unwrap_or(percent))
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
    let output = crate::tool("hyprctl")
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
    let output = crate::tool(program).args(args).output()?;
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
        // Without a scale, the layout size is the mode.
        assert_eq!(monitors[0].pointer_size(), (1920, 1080));
    }

    #[test]
    fn monitors_carry_their_layout_size_for_the_pointer() {
        let json = r#"[
            {"name":"eDP-1","description":"","width":2880,"height":1800,"scale":2.00,
             "transform":0,"focused":true},
            {"name":"DP-1","description":"","width":3840,"height":2160,"scale":1.50,
             "transform":1,"focused":false}
        ]"#;
        let monitors = parse_monitors(json).unwrap();
        assert_eq!((monitors[0].width, monitors[0].height), (2880, 1800));
        assert_eq!(monitors[0].pointer_size(), (1440, 900));
        // Turned a quarter: the layout is taller than wide.
        assert_eq!(monitors[1].pointer_size(), (1440, 2560));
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

    #[test]
    fn percent_and_raw_round_trip_on_every_common_range() {
        // Intel (96000, 120000, 19393), AMD (255), ACPI (15, 7, 100), Apple (1023).
        for max in [96000u64, 120000, 19393, 255, 100, 1023, 937] {
            for p in 0..=100u8 {
                let raw = raw_for_percent(p, max);
                assert!(raw <= max, "max {max}: {p}% gave {raw}");
                assert_eq!(percent(raw, max), Some(p), "max {max}: {p}% -> {raw}");
            }
        }
    }

    #[test]
    fn small_ranges_stay_close_and_never_blank_a_lit_panel() {
        for max in [7u64, 15, 10] {
            assert_eq!(raw_for_percent(0, max), 0);
            assert_eq!(raw_for_percent(100, max), max);
            for p in 1..=100u8 {
                let raw = raw_for_percent(p, max);
                assert!(raw >= 1, "max {max}: {p}% blanked the panel");
                let back = percent(raw, max).unwrap();
                // One raw step is the best a coarse range can do.
                assert!((back as i32 - p as i32).abs() <= (100 / max as i32) + 1, "max {max}: {p}% -> {back}%");
                // Reading back then setting again is stable (no drift on each sync).
                assert_eq!(raw_for_percent(back, max), raw, "max {max}: {p}% drifted");
            }
        }
    }

    #[test]
    fn raw_for_percent_clamps_above_100() {
        assert_eq!(raw_for_percent(250, 255), 255);
    }

    fn fake_backlight(root: &std::path::Path, name: &str, kind: &str, max: u64, level: u64) -> std::path::PathBuf {
        let dir = root.join(name);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("max_brightness"), format!("{max}\n")).unwrap();
        std::fs::write(dir.join("brightness"), format!("{level}\n")).unwrap();
        std::fs::write(dir.join("type"), format!("{kind}\n")).unwrap();
        dir
    }

    fn scratch(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("omacontrol-backlight-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn picks_the_firmware_backlight_over_a_raw_gpu_one() {
        let root = scratch("pick");
        fake_backlight(&root, "amdgpu_bl0", "raw", 255, 128);
        fake_backlight(&root, "acpi_video0", "firmware", 100, 40);
        let backlight = Backlight::find(&root).unwrap();
        assert_eq!(backlight.name, "acpi_video0");
        assert_eq!(backlight.percent(), Some(40));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn reads_actual_brightness_and_writes_the_same_scale_back() {
        let root = scratch("rw");
        let dir = fake_backlight(&root, "intel_backlight", "raw", 96000, 48000);
        std::fs::write(dir.join("actual_brightness"), "62400\n").unwrap();
        let backlight = Backlight::find(&root).unwrap();
        // A change made on the laptop (keys, brightnessctl) shows as the hardware's level.
        assert_eq!(backlight.percent(), Some(65));
        // The phone sets 30%: the brightness file gets 30% of max_brightness...
        std::fs::remove_file(dir.join("actual_brightness")).unwrap();
        assert_eq!(backlight.set_percent(30).unwrap(), 30);
        assert_eq!(std::fs::read_to_string(dir.join("brightness")).unwrap(), "28800");
        // ...and reads back as 30%.
        assert_eq!(backlight.percent(), Some(30));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn no_backlight_means_none() {
        let root = scratch("none");
        assert!(Backlight::find(&root).is_none());
        fake_backlight(&root, "broken", "raw", 0, 0);
        assert!(Backlight::find(&root).is_none());
        let _ = std::fs::remove_dir_all(&root);
    }
}
