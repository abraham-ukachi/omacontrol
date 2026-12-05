//! Opens the OmaControl host ports to private LAN ranges, with root privileges.
//!
//! The desktop app runs this through the system's authentication dialog (pkexec), so the
//! user approves network access once instead of adding an IP-specific firewall rule. It is
//! safe to run again: both ufw and firewalld recognise a rule that already exists.
//!
//! ```text
//! omacontrol-netgrant status   # 0 allowed, 2 needs a grant, 1 error
//! omacontrol-netgrant allow    # needs root
//! ```

use std::process::ExitCode;

#[cfg(target_os = "linux")]
use omacontrol_core::host::firewall::{self, Access};

fn main() -> ExitCode {
    let command = std::env::args().nth(1).unwrap_or_default();
    match command.as_str() {
        "status" => status(),
        "allow" => allow(),
        _ => {
            eprintln!("usage: omacontrol-netgrant status|allow");
            ExitCode::FAILURE
        }
    }
}

#[cfg(target_os = "linux")]
fn status() -> ExitCode {
    match firewall::access() {
        Access::NotNeeded => {
            println!("no active firewall: the host ports are already reachable");
            ExitCode::SUCCESS
        }
        Access::Allowed => {
            println!(
                "the host ports are open to {}",
                firewall::PRIVATE_RANGES.join(", ")
            );
            ExitCode::SUCCESS
        }
        Access::NeedsGrant => {
            println!("the active firewall blocks the host ports");
            ExitCode::from(2)
        }
    }
}

#[cfg(target_os = "linux")]
fn allow() -> ExitCode {
    match firewall::grant() {
        Ok(backend) => {
            if backend == firewall::Backend::None {
                println!("no active firewall: nothing to open");
            } else {
                println!(
                    "{} now allows TCP {} from {}",
                    backend.label(),
                    firewall::PORTS
                        .iter()
                        .map(u16::to_string)
                        .collect::<Vec<_>>()
                        .join(" and "),
                    firewall::PRIVATE_RANGES.join(", ")
                );
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("could not open the host ports: {error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(not(target_os = "linux"))]
fn status() -> ExitCode {
    eprintln!("omacontrol-netgrant only runs on Linux");
    ExitCode::FAILURE
}

#[cfg(not(target_os = "linux"))]
fn allow() -> ExitCode {
    eprintln!("omacontrol-netgrant only runs on Linux");
    ExitCode::FAILURE
}
