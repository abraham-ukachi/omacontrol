use serde::{Deserialize, Serialize};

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
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum HostEvent {
    Pong,
    Closed { reason: String },
    Error { message: String },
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
