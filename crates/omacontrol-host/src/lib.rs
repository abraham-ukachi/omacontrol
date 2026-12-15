//! The Omarchy/Linux host: pairing, sessions, and the controls a paired phone may use.
//!
//! Input and display control are Linux-only and tool-based (`ydotool`, `hyprctl`, `brightnessctl`,
//! `grim`). A capability is advertised only when the host can actually do it, so a phone never
//! offers a control that would silently do nothing.

use std::process::Command;

pub mod audio;
pub mod desktop;
pub mod display;
pub mod input;
pub mod wheel;
pub mod mdns;
pub mod server;
pub mod state;
pub mod store;

pub use server::{start, HostConfig, HostController, HostServer, PairedPhone};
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
        // Both answer on their own (an error naming the missing tool at worst).
        frame_stream: true,
        brightness: true,
    }
}
/// A Unix time as the local date and time, `2026-12-14 15:04`, for the paired-phones list.
pub fn local_date_time(unix: u64) -> String {
    let Ok(time) = libc::time_t::try_from(unix) else {
        return String::new();
    };
    // SAFETY: `localtime_r` only writes the `tm` we own; a zeroed `tm` is a valid start.
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    if unsafe { libc::localtime_r(&time, &mut tm) }.is_null() {
        return String::new();
    }
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}",
        tm.tm_year + 1900,
        tm.tm_mon + 1,
        tm.tm_mday,
        tm.tm_hour,
        tm.tm_min
    )
}

/// Strips the dynamic-library environment from a system tool's command. An app launched from
/// a development shell or an AppImage can otherwise pass its own libraries down, and the tool
/// fails with loader errors before it runs.
/// A `Command` for a system tool, with the dynamic-library environment stripped. An app
/// launched from a development shell or an AppImage can otherwise pass its own libraries
/// down, and the tool fails with loader errors before it runs.
pub(crate) fn tool(program: &str) -> Command {
    let mut command = Command::new(program);
    command.env_remove("LD_LIBRARY_PATH").env_remove("LD_PRELOAD");
    command
}
