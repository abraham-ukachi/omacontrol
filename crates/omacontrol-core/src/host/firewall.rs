//! Linux firewall access for the host service.
//!
//! A phone can only pair when it can open a TCP connection to the pairing port, and a
//! default-deny firewall blocks that. Instead of asking the user to add a rule per IP, the
//! helper opens the two host ports to the private LAN ranges only (RFC 1918). The ranges
//! never name a device or a subnet, so they keep working when DHCP hands out new addresses.
//!
//! The app can read the grant marker without privileges; only [`grant`] needs root.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde::{Deserialize, Serialize};

use super::{DEFAULT_PORT, SESSION_PORT};

/// The two TCP ports the host listens on, in the order the helper opens them.
pub const PORTS: [u16; 2] = [DEFAULT_PORT, SESSION_PORT];

/// Private IPv4 ranges. A home or office LAN is always inside one of them, and public
/// addresses stay closed even when the laptop is on a café network.
pub const PRIVATE_RANGES: [&str; 3] = ["10.0.0.0/8", "172.16.0.0/12", "192.168.0.0/16"];

/// Where the helper records that it opened the ports, world-readable on purpose.
pub const MARKER_PATH: &str = "/var/lib/omacontrol/netgrant.json";
const UFW_PATHS: &[&str] = &["/usr/bin/ufw", "/usr/sbin/ufw", "/sbin/ufw"];
const FIREWALL_CMD_PATHS: &[&str] = &["/usr/bin/firewall-cmd", "/usr/sbin/firewall-cmd"];
const SYSTEMCTL_PATHS: &[&str] = &["/usr/bin/systemctl", "/bin/systemctl"];

fn system_binary(candidates: &[&'static str]) -> &'static str {
    candidates
        .iter()
        .copied()
        .find(|path| Path::new(path).is_file())
        .unwrap_or(candidates[0])
}

/// The firewall front end found on the machine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Backend {
    /// No firewall front end is installed or it is inactive: nothing to open.
    None,
    Ufw,
    Firewalld,
}

impl Backend {
    pub fn label(self) -> &'static str {
        match self {
            Backend::None => "none",
            Backend::Ufw => "ufw",
            Backend::Firewalld => "firewalld",
        }
    }
}

/// What the host needs from the user, if anything.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    /// No active firewall: the ports are already reachable.
    NotNeeded,
    /// The ports are open to the private ranges.
    Allowed,
    /// An active firewall has not been opened yet.
    NeedsGrant,
}

#[derive(Serialize, Deserialize)]
struct Grant {
    backend: String,
    ports: Vec<u16>,
    ranges: Vec<String>,
}

/// Detects the active firewall without privileges.
pub fn backend() -> Backend {
    if command_ok(
        system_binary(SYSTEMCTL_PATHS),
        &["is-active", "--quiet", "ufw"],
    ) {
        return Backend::Ufw;
    }
    if command_ok(system_binary(FIREWALL_CMD_PATHS), &["--state"]) {
        return Backend::Firewalld;
    }
    Backend::None
}

/// The state the app shows in Host settings.
pub fn access() -> Access {
    access_at(Path::new(MARKER_PATH))
}

fn access_at(marker: &Path) -> Access {
    match backend() {
        Backend::None => Access::NotNeeded,
        Backend::Ufw | Backend::Firewalld if granted(marker) => Access::Allowed,
        _ => Access::NeedsGrant,
    }
}

/// True when the marker says both host ports were opened to the private ranges.
pub fn granted(marker: &Path) -> bool {
    let Ok(text) = std::fs::read_to_string(marker) else {
        return false;
    };
    let Ok(grant) = serde_json::from_str::<Grant>(&text) else {
        return false;
    };
    PORTS.iter().all(|port| grant.ports.contains(port))
        && PRIVATE_RANGES
            .iter()
            .all(|range| grant.ranges.iter().any(|saved| saved == range))
}

/// Opens both host ports to the private ranges. Needs root.
pub fn grant() -> Result<Backend, String> {
    grant_at(Path::new(MARKER_PATH))
}

fn grant_at(marker: &Path) -> Result<Backend, String> {
    let backend = backend();
    match backend {
        Backend::None => return Ok(backend),
        Backend::Ufw => {
            let ufw = system_binary(UFW_PATHS);
            for range in PRIVATE_RANGES {
                for port in PORTS {
                    run(ufw, &ufw_rule(range, port))?;
                }
            }
        }
        Backend::Firewalld => {
            let firewall_cmd = system_binary(FIREWALL_CMD_PATHS);
            for range in PRIVATE_RANGES {
                for port in PORTS {
                    run(firewall_cmd, &firewalld_rule(range, port))?;
                }
            }
            run(firewall_cmd, &["--reload".to_string()])?;
        }
    }
    save_marker(marker, backend)?;
    Ok(backend)
}

/// The ufw arguments that allow one port from one range.
pub fn ufw_rule(range: &str, port: u16) -> Vec<String> {
    [
        "allow".to_string(),
        "from".to_string(),
        range.to_string(),
        "to".to_string(),
        "any".to_string(),
        "port".to_string(),
        port.to_string(),
        "proto".to_string(),
        "tcp".to_string(),
        "comment".to_string(),
        "OmaControl host".to_string(),
    ]
    .to_vec()
}

/// The firewalld arguments that allow one port from one range, permanently.
pub fn firewalld_rule(range: &str, port: u16) -> Vec<String> {
    ["--permanent".to_string(), format!(
        "--add-rich-rule=rule family=\"ipv4\" source address=\"{range}\" port port=\"{port}\" protocol=\"tcp\" accept"
    )]
    .to_vec()
}

fn save_marker(marker: &Path, backend: Backend) -> Result<(), String> {
    let grant = Grant {
        backend: backend.label().to_string(),
        ports: PORTS.to_vec(),
        ranges: PRIVATE_RANGES
            .iter()
            .map(|range| range.to_string())
            .collect(),
    };
    let text = serde_json::to_string_pretty(&grant).map_err(|error| error.to_string())?;
    let path = PathBuf::from(marker);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("{}: {error}", parent.display()))?;
    }
    std::fs::write(&path, text).map_err(|error| format!("{}: {error}", path.display()))
}

fn command_ok(program: &str, args: &[&str]) -> bool {
    Command::new(program)
        .args(args)
        .output()
        .is_ok_and(|output| output.status.success())
}

fn run(program: &str, args: &[String]) -> Result<(), String> {
    let output = Command::new(program)
        .args(args)
        .output()
        .map_err(|error| format!("{program}: {error}"))?;
    if output.status.success() {
        Ok(())
    } else {
        Err(failure(program, &output))
    }
}

fn failure(program: &str, output: &Output) -> String {
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let detail = if stderr.is_empty() { stdout } else { stderr };
    format!("{program} failed: {detail}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ports_cover_pairing_and_session() {
        assert_eq!(PORTS, [8765, 8766]);
    }

    #[test]
    fn ranges_stay_private() {
        assert!(PRIVATE_RANGES.contains(&"192.168.0.0/16"));
        assert!(PRIVATE_RANGES.contains(&"10.0.0.0/8"));
        assert!(PRIVATE_RANGES.contains(&"172.16.0.0/12"));
        assert!(!PRIVATE_RANGES.iter().any(|range| range.starts_with("0.")));
    }

    #[test]
    fn ufw_rule_names_the_range_not_a_device() {
        let rule = ufw_rule("192.168.0.0/16", 8765).join(" ");
        assert_eq!(
            rule,
            "allow from 192.168.0.0/16 to any port 8765 proto tcp comment OmaControl host"
        );
        assert!(!rule.contains("192.168.1.110"));
    }

    #[test]
    fn firewalld_rule_is_permanent_and_scoped() {
        let rule = firewalld_rule("10.0.0.0/8", 8766).join(" ");
        assert!(rule.starts_with("--permanent --add-rich-rule="));
        assert!(rule.contains("source address=\"10.0.0.0/8\""));
        assert!(rule.contains("port=\"8766\""));
    }

    #[test]
    fn marker_round_trip() {
        let dir = std::env::temp_dir().join(format!("omacontrol-netgrant-{}", std::process::id()));
        let marker = dir.join("grant.json");
        let _ = std::fs::remove_dir_all(&dir);
        assert!(!granted(&marker));
        save_marker(&marker, Backend::Ufw).unwrap();
        assert!(granted(&marker));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn marker_with_only_one_port_is_not_enough() {
        let dir =
            std::env::temp_dir().join(format!("omacontrol-netgrant-one-{}", std::process::id()));
        let marker = dir.join("grant.json");
        std::fs::create_dir_all(&dir).unwrap();
        let partial = Grant {
            backend: "ufw".into(),
            ports: vec![8765],
            ranges: PRIVATE_RANGES
                .iter()
                .map(|range| range.to_string())
                .collect(),
        };
        std::fs::write(&marker, serde_json::to_string(&partial).unwrap()).unwrap();
        assert!(!granted(&marker));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn no_marker_means_no_grant() {
        assert!(!granted(Path::new("/nonexistent/omacontrol/grant.json")));
    }
}
