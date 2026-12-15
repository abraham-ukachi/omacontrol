use serde::{Deserialize, Serialize};

/// The `Closed` reason a host sends to every live connection of a phone it just revoked.
pub const CLOSED_REVOKED: &str = "revoked";
/// The `Closed` reason a host sends when it ends a phone's session but keeps the pairing.
pub const CLOSED_DISCONNECTED: &str = "disconnected by the host";
/// The `Error` message a host answers with when the phone's pairing is gone.
pub const NOT_PAIRED: &str = "device is not paired";

/// What the host says it can do. Capabilities are advertised, not assumed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct HostCapabilities {
    #[serde(default)]
    pub keyboard: bool,
    #[serde(default)]
    pub pointer: bool,
    #[serde(default)]
    pub desktop_view: bool,
    #[serde(default)]
    pub displays: bool,
    #[serde(default)]
    pub audio_out: bool,
    #[serde(default)]
    pub mic_in: bool,
    /// The host pushes frames on a connection of their own (`ScreenStream`), so the
    /// phone never asks for each one. Hosts before 0.13 answer `ScreenCapture` only.
    #[serde(default)]
    pub frame_stream: bool,
    /// The host answers `BrightnessGet` on its own, so the backlight reaches the phone
    /// even when the monitor list can't be read. Hosts before 0.13 only send it with
    /// `DisplayList`.
    #[serde(default)]
    pub brightness: bool,
}

/// mDNS/TXT summary shown before pairing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostAnnouncement {
    pub name: String,
    pub host: String,
    pub port: u16,
    #[serde(default)]
    pub session_port: u16,
    pub id: String,
    pub version: String,
    #[serde(default)]
    pub capabilities: HostCapabilities,
}

/// Sent by the phone on the pairing port.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairRequest {
    pub device_name: String,
    pub device_id: String,
    /// PEM-encoded client certificate the host should trust after approval.
    pub client_cert_pem: String,
}

/// Sent by the host after the user approves the code on the host.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairAccept {
    pub host_id: String,
    pub host_name: String,
    pub host_cert_pem: String,
    pub capabilities: HostCapabilities,
}

/// A monitor the host can show and control.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MonitorInfo {
    pub name: String,
    pub description: String,
    /// The monitor's mode in physical pixels (what the picker shows).
    pub width: u32,
    pub height: u32,
    #[serde(default)]
    pub focused: bool,
    #[serde(default = "default_true")]
    pub dpms: bool,
    /// The monitor's size in the compositor's layout (logical pixels: the mode divided
    /// by its scale, turned with its transform), the space the pointer moves in. `0`
    /// from hosts before 0.13; [`MonitorInfo::pointer_size`] falls back to the mode.
    #[serde(default)]
    pub logical_width: u32,
    #[serde(default)]
    pub logical_height: u32,
}

impl MonitorInfo {
    /// The size the host's pointer moves across on this monitor: the logical size when
    /// the host sends it, the mode otherwise.
    pub fn pointer_size(&self) -> (u32, u32) {
        if self.logical_width > 0 && self.logical_height > 0 {
            (self.logical_width, self.logical_height)
        } else {
            (self.width, self.height)
        }
    }
}

/// The size a monitor of `width`x`height` physical pixels has in the compositor's
/// layout at `scale` with `transform` (Wayland's `wl_output.transform`: odd values turn
/// it a quarter, so width and height swap).
pub fn logical_size(width: u32, height: u32, scale: f64, transform: u32) -> (u32, u32) {
    let scale = if scale.is_finite() && scale > 0.0 { scale } else { 1.0 };
    let w = (f64::from(width) / scale).round().max(1.0) as u32;
    let h = (f64::from(height) / scale).round().max(1.0) as u32;
    if transform % 2 == 1 {
        (h, w)
    } else {
        (w, h)
    }
}

/// How many host pointer units one phone point covers when `drawn` points show the
/// monitor's `host` pointer units (a frame drawn on the page, or the trackpad's width).
/// The frame's own pixel size never enters: frames are downscaled JPEGs.
pub fn pointer_scale(host: u32, drawn: f32) -> f32 {
    if host == 0 || !drawn.is_finite() || drawn <= 0.0 {
        1.0
    } else {
        host as f32 / drawn
    }
}

fn default_true() -> bool {
    true
}

/// Sent by the phone after a mutual-TLS connection is established.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionHello {
    pub device_id: String,
    pub protocol: u32,
}

/// Sent by the host when a paired session is ready.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionWelcome {
    pub session_id: String,
    pub host_name: String,
    pub capabilities: HostCapabilities,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum HostCommand {
    Ping,
    Close,
    /// Move the pointer by a relative delta, as a trackpad does.
    PointerMove { dx: i32, dy: i32 },
    /// Scroll by whole wheel ticks: positive `dy` scrolls down, positive `dx` right.
    PointerScroll { dx: i32, dy: i32 },
    /// Move the pointer to an absolute position in the focused output's layout.
    PointerTo { x: i32, y: i32 },
    /// A mouse button: `left`, `right` or `middle`.
    PointerButton { button: String, down: bool },
    /// A key by name ("a", "F5", "ctrl", "page_up"), pressed or released.
    Key { key: String, down: bool },
    /// Type a string as if on the host's keyboard. A struct variant because serde cannot
    /// put a tag on a newtype variant holding a plain string.
    Text { text: String },
    /// Ask for the monitors and the backlight level.
    DisplayList,
    /// Set the internal backlight, 0-100.
    DisplayBrightness { percent: u8 },
    /// Focus a monitor by name.
    DisplayFocus { name: String },
    /// Ask for one still frame of the desktop.
    ScreenCapture { monitor: Option<String> },
    /// Turn this connection into a frame stream: the host captures the focused monitor
    /// (or `monitor`) at most `fps` times a second and pushes each `ScreenFrame`
    /// unprompted, on a connection of its own so input never waits behind a capture.
    /// A frame that can't go out at once is skipped, never queued. Only sent to hosts
    /// with `capabilities.frame_stream`.
    ScreenStream {
        #[serde(default)]
        monitor: Option<String>,
        fps: u8,
    },
    /// Ask for the backlight on its own (`capabilities.brightness`).
    BrightnessGet,
    /// Start streaming the host's audio (its default output's monitor) as raw
    /// little-endian s16 PCM chunks, on the connection that asks.
    AudioStart { sample_rate: u32, channels: u16 },
    /// Stop the audio stream on this connection.
    AudioStop,
    /// Turn this connection into the phone's microphone: the host opens a virtual
    /// mic source and the phone's PCM chunks feed it. `sample_rate`/`channels`
    /// describe what the phone will send (the host's source is told the same).
    AudioInputStart { sample_rate: u32, channels: u16 },
    /// One raw PCM chunk (little-endian s16, interleaved) from the phone's mic,
    /// as base64. Sent unprompted, no reply until the stream ends.
    AudioInputChunk { data: String },
    /// End the phone's microphone stream; the host answers `AudioInputStopped`.
    AudioInputStop,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum HostEvent {
    Pong,
    Closed { reason: String },
    Error { message: String },
    PointerMoved,
    KeySent,
    TextSent,
    Displays {
        monitors: Vec<MonitorInfo>,
        /// The internal backlight, when the host has one.
        brightness: Option<u8>,
    },
    DisplaySet { ok: bool, message: String },
    /// A still frame, JPEG bytes encoded as base64.
    ScreenFrame {
        image: String,
        width: u32,
        height: u32,
        /// The captured monitor's pointer size (logical pixels), so the phone maps a
        /// drag on the downscaled frame to the real screen. `0` from older hosts.
        #[serde(default)]
        source_width: u32,
        #[serde(default)]
        source_height: u32,
    },
    /// The internal backlight, when the host has one (answer to `BrightnessGet`).
    Brightness { percent: Option<u8> },
    /// The audio stream started, at the rate and channel count the host actually
    /// captured with.
    AudioStarted { sample_rate: u32, channels: u16 },
    /// A raw PCM chunk (little-endian s16, interleaved) as base64. The host sends
    /// these unprompted on an audio connection, one every few milliseconds.
    AudioChunk { data: String },
    /// The audio stream stopped.
    AudioStopped,
    /// The phone's microphone stream started; its virtual source is on the host.
    AudioInputStarted,
    /// The phone's microphone stream stopped and the virtual source removed.
    AudioInputStopped,
}

/// What an audio stream started with, echoed to the phone so its player matches.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AudioStarted {
    pub sample_rate: u32,
    pub channels: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostError {
    pub message: String,
}

impl From<&str> for HostError {
    fn from(message: &str) -> Self {
        HostError {
            message: message.to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_command_round_trips_through_json() {
        let commands = [
            HostCommand::Ping,
            HostCommand::Close,
            HostCommand::PointerMove { dx: 3, dy: -4 },
            HostCommand::PointerScroll { dx: 0, dy: 2 },
            HostCommand::PointerTo { x: 1, y: 2 },
            HostCommand::PointerButton {
                button: "left".into(),
                down: true,
            },
            HostCommand::Key {
                key: "a".into(),
                down: false,
            },
            HostCommand::Text { text: "héllo".into() },
            HostCommand::DisplayList,
            HostCommand::DisplayBrightness { percent: 40 },
            HostCommand::DisplayFocus {
                name: "eDP-1".into(),
            },
            HostCommand::ScreenCapture { monitor: None },
            HostCommand::ScreenStream {
                monitor: Some("DP-1".into()),
                fps: 10,
            },
            HostCommand::BrightnessGet,
        ];
        for command in commands {
            // A tagged enum cannot serialize a newtype variant holding a plain string, so
            // this catches any variant that slips back into that shape.
            let body = serde_json::to_vec(&command).unwrap();
            let back: HostCommand = serde_json::from_slice(&body).unwrap();
            assert_eq!(back, command);
        }
    }

    #[test]
    fn frames_and_monitors_from_older_hosts_still_parse() {
        // A 0.12 host's frame has no source size and its monitors no logical size.
        let frame: HostEvent = serde_json::from_str(
            r#"{"type":"screen_frame","image":"AA==","width":720,"height":450}"#,
        )
        .unwrap();
        assert_eq!(
            frame,
            HostEvent::ScreenFrame {
                image: "AA==".into(),
                width: 720,
                height: 450,
                source_width: 0,
                source_height: 0,
            }
        );
        let monitor: MonitorInfo = serde_json::from_str(
            r#"{"name":"eDP-1","description":"","width":2880,"height":1800,"focused":true}"#,
        )
        .unwrap();
        assert_eq!(monitor.pointer_size(), (2880, 1800));
        let welcome: SessionWelcome = serde_json::from_str(
            r#"{"session_id":"s","host_name":"h","capabilities":{"keyboard":true}}"#,
        )
        .unwrap();
        assert!(!welcome.capabilities.frame_stream);
        assert!(!welcome.capabilities.brightness);
    }

    #[test]
    fn newer_fields_are_ignored_by_older_shapes() {
        // A 0.13 host's frame, read the way a 0.12 phone reads it (no source size).
        #[derive(Deserialize)]
        #[serde(tag = "type", rename_all = "snake_case")]
        enum Old {
            ScreenFrame { image: String, width: u32, height: u32 },
        }
        let body = serde_json::to_string(&HostEvent::ScreenFrame {
            image: "AA==".into(),
            width: 720,
            height: 450,
            source_width: 1440,
            source_height: 900,
        })
        .unwrap();
        let Old::ScreenFrame { image, width, height } = serde_json::from_str(&body).unwrap();
        assert_eq!((image.as_str(), width, height), ("AA==", 720, 450));
    }

    #[test]
    fn logical_size_divides_by_scale_and_turns_with_the_transform() {
        assert_eq!(logical_size(2880, 1800, 2.0, 0), (1440, 900));
        assert_eq!(logical_size(2560, 1600, 1.6, 0), (1600, 1000));
        assert_eq!(logical_size(3840, 2160, 1.5, 0), (2560, 1440));
        assert_eq!(logical_size(1920, 1080, 1.0, 1), (1080, 1920));
        assert_eq!(logical_size(1920, 1080, 1.0, 5), (1080, 1920));
        assert_eq!(logical_size(1920, 1080, 0.0, 0), (1920, 1080));
        assert_eq!(logical_size(1920, 1080, f64::NAN, 2), (1920, 1080));
    }

    #[test]
    fn pointer_scale_maps_the_drawn_frame_to_the_real_monitor() {
        let monitor = MonitorInfo {
            name: "eDP-1".into(),
            description: String::new(),
            width: 2880,
            height: 1800,
            focused: true,
            dpms: true,
            logical_width: 1440,
            logical_height: 900,
        };
        // The frame is a 720 px JPEG drawn 360 points wide: one point is four logical
        // pixels on the laptop, not two (the JPEG's own width).
        let (host_width, _) = monitor.pointer_size();
        assert_eq!(pointer_scale(host_width, 360.0), 4.0);
        // A drag across the whole drawn frame crosses the whole monitor.
        assert_eq!((360.0 * pointer_scale(host_width, 360.0)) as u32, 1440);
        assert_eq!(pointer_scale(0, 360.0), 1.0);
        assert_eq!(pointer_scale(1440, 0.0), 1.0);
    }
}
