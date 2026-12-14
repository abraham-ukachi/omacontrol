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
    pub width: u32,
    pub height: u32,
    #[serde(default)]
    pub focused: bool,
    #[serde(default = "default_true")]
    pub dpms: bool,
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
    },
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
        ];
        for command in commands {
            // A tagged enum cannot serialize a newtype variant holding a plain string, so
            // this catches any variant that slips back into that shape.
            let body = serde_json::to_vec(&command).unwrap();
            let back: HostCommand = serde_json::from_slice(&body).unwrap();
            assert_eq!(back, command);
        }
    }
}
