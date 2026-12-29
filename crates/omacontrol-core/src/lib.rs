//! # omacontrol-core
//!
//! Everything OmaControl knows about TVs, with no UI attached:
//!
//! - [`discovery`]: finds TVs on the local network (SSDP), and tells their brand apart.
//! - [`tv`]: one module per protocol (Samsung Tizen, LG webOS, Roku ECP, Android TV),
//!   all behind the same [`tv::Remote`] trait.
//! - [`ac`]: air conditioners over IR (Midea, Coolix, Gree, TCL, LG, Electra, Samsung,
//!   Kelvinator, Haier, Daikin, or a pasted Pronto code) and their state.
//! - [`ir`]: infrared patterns (NEC, Samsung32, Sony SIRC, Pronto) for the phone's IR blaster.
//! - [`ir_import`]: pasted codes (Pronto, raw timings, Flipper Zero `.ir` files, LIRC).
//! - [`theme`]: the Omarchy themes and the Omacalc color mixing rules.
//! - [`store`]: the paired TVs (and their pairing tokens), saved as JSON.
//! - [`probe`]: the Add drawer's smart input and live address check (which device types
//!   answer on one address).
//! - [`catalog`]: what the Add drawer offers (categories, brands, platforms, what is
//!   supported, beta or soon) and its search.
//! - [`update`]: the newest release on GitHub for the chosen update channel.

pub mod ac;
pub mod discovery;
pub mod feedback;
pub mod host;
pub mod ir;
pub mod ir_database;
pub mod ir_import;
pub mod key;
pub mod probe;
pub mod catalog;
pub mod store;
pub mod theme;
mod themes_gen;
pub mod tv;
pub mod update;

pub use discovery::discover;
pub use key::{App, Key};
pub use store::Store;
pub use theme::Theme;
pub use ir::IrTransmitter;
pub use ac::{AcChange, AcFan, AcMode, AcProtocol, AcState};
pub use tv::{
    connect, connect_android_tv, Brand, Channel, Device, DeviceKind, DeviceSection, Remote, Transport,
};

/// Everything that can go wrong while talking to a TV.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("network: {0}")]
    Io(#[from] std::io::Error),
    #[error("http: {0}")]
    Http(String),
    #[error("websocket: {0}")]
    WebSocket(String),
    #[error("json: {0}")]
    Json(#[from] serde_json::Error),
    #[error("the TV refused the pairing (or nobody said yes on the TV)")]
    PairingRefused,
    #[error("this TV doesn't know OmaControl yet: pair it with the code it shows")]
    NotPaired,
    #[error("this projector needs its PJLink password")]
    PjLinkPasswordRequired,
    #[error("the projector rejected the PJLink password")]
    PjLinkPasswordRefused,
    #[error("{0} is not supported by this TV yet")]
    Unsupported(String),
    #[error("{0}")]
    Protocol(String),
}

impl From<tungstenite::Error> for Error {
    fn from(e: tungstenite::Error) -> Self {
        Error::WebSocket(e.to_string())
    }
}

impl From<ureq::Error> for Error {
    fn from(e: ureq::Error) -> Self {
        Error::Http(e.to_string())
    }
}

pub type Result<T> = std::result::Result<T, Error>;
