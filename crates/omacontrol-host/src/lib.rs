//! The Omarchy/Linux host: pairing, sessions, and the controls a paired phone may use.
//!
//! Input and display control are Linux-only and tool-based (`ydotool`, `hyprctl`, `brightnessctl`,
//! `grim`). A capability is advertised only when the host can actually do it, so a phone never
//! offers a control that would silently do nothing.

pub mod desktop;
pub mod display;
pub mod input;
pub mod mdns;
pub mod server;
pub mod state;
pub mod store;

pub use server::{start, HostConfig, HostServer};
pub use state::{HostState, SessionInfo};
pub use store::HostStore;

/// What this host can do, decided once at startup from the tools that are installed.
pub fn capabilities() -> omacontrol_core::host::HostCapabilities {
    let tools = input::InputInjector::tools_present();
    let displays = display::monitors().is_ok();
    omacontrol_core::host::HostCapabilities {
        keyboard: tools,
        pointer: tools,
        desktop_view: tools,
        displays,
        audio_out: false,
        mic_in: false,
    }
}