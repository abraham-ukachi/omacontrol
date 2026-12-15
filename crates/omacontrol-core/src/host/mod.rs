//! LAN host pairing and control protocol.
//!
//! The Linux host advertises `_omacontrol-host._tcp.local.` over mDNS. Phones discover it,
//! pair with an explicit host-approved code, then open an authenticated mutual-TLS session.
//! 1.0 is LAN-only: no relay, no unsolicited internet access, no silent grant of control.

pub mod brightness;
pub mod client;
pub mod discovery;
#[cfg(target_os = "linux")]
pub mod firewall;
pub mod identity;
pub mod keys;
pub mod liveness;
pub mod pairing;
pub mod protocol;
pub mod wire;

pub use discovery::{discover, discover_cancellable, discover_first, HostAnnouncement, SERVICE_TYPE};
pub use keys::{key_name, keycode};
pub use protocol::{
    logical_size, pointer_scale, AudioStarted, CLOSED_DISCONNECTED, CLOSED_REVOKED, NOT_PAIRED, HostCapabilities, HostCommand, HostError, HostEvent, MonitorInfo, PairAccept,
    PairRequest, SessionHello, SessionWelcome,
};

/// Default TCP port for the host service.
pub const DEFAULT_PORT: u16 = 8765;
/// Mutual-TLS session port, adjacent to the pairing port.
pub const SESSION_PORT: u16 = 8766;

pub use client::{
    host_ended_session, host_refused, open_audio_stream, open_frame_feed, open_host_session,
    open_host_session_within, open_mic_stream, pair_host, AudioStream, Frame, FrameFeed,
    HostSession, MicStream,
};
pub use liveness::{Liveness, Link};
pub use identity::{
    cert_pem_fingerprint, fingerprint, pairing_client_config, pairing_server_config, session_client_config,
    session_server_config, HostIdentity,
};
pub use pairing::{generate_code, verify_code, PairedDevice, PendingPairing};
pub use wire::{read_json, write_json};
