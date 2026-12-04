use std::sync::Arc;

use omacontrol_core::host::HostCapabilities;
use omacontrol_host::{start, HostConfig};

fn main() {
    let config = HostConfig {
        name: std::env::var("OMACONTROL_HOST_NAME").unwrap_or_else(|_| "Omarchy".into()),
        port: std::env::var("OMACONTROL_HOST_PORT")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(omacontrol_core::host::DEFAULT_PORT),
        session_port: std::env::var("OMACONTROL_HOST_SESSION_PORT")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(omacontrol_core::host::SESSION_PORT),
        data_dir: omacontrol_host::server::default_dir(),
        capabilities: HostCapabilities::default(),
        approve: Arc::new(|req, code| {
            use std::io::IsTerminal;
            if !std::io::stdin().is_terminal() {
                eprintln!(
                    "Pair request: {} ({}) code={code}. Denied: started without a terminal, so there is no prompt to approve from. Run the OmaControl desktop app, or start this host from a terminal.",
                    req.device_name, req.device_id
                );
                return false;
            }
            eprintln!(
                "Pair request: {} ({}) code={code}. Approve? [y/N]",
                req.device_name, req.device_id
            );
            let mut input = String::new();
            if std::io::stdin().read_line(&mut input).is_err() {
                return false;
            }
            matches!(input.trim(), "y" | "Y" | "yes")
        }),
    };
    let _server = start(config).expect("host starts");
    eprintln!("omacontrol-host running; Ctrl+C to stop");
    loop {
        std::thread::sleep(std::time::Duration::from_secs(3600));
    }

}
