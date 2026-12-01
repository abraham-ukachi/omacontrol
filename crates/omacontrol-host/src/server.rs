use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use omacontrol_core::host::{
    read_json, write_json, HostAnnouncement, HostCapabilities, PairAccept, PairRequest,
    DEFAULT_PORT, SERVICE_TYPE,
};

pub type ApproveFn = Arc<dyn Fn(&PairRequest, &str) -> bool + Send + Sync>;
use omacontrol_core::host::HostIdentity;

use crate::mdns;
use crate::state::HostState;
use crate::store::HostStore;

pub struct HostConfig {
    pub name: String,
    pub port: u16,
    pub data_dir: PathBuf,
    pub capabilities: HostCapabilities,
    pub approve: ApproveFn,
}

impl Default for HostConfig {
    fn default() -> Self {
        Self {
            name: "Omarchy".into(),
            port: DEFAULT_PORT,
            data_dir: default_dir(),
            capabilities: HostCapabilities::default(),
            approve: Arc::new(|_, _| false),
        }
    }
}

pub fn default_dir() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .unwrap_or_else(std::env::temp_dir)
        .join("omacontrol-host")
}

pub struct HostServer {
    stop: Arc<AtomicBool>,
    mdns_stop: Arc<AtomicBool>,
    handle: Option<thread::JoinHandle<()>>,
}

impl HostServer {
    pub fn stop(mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.mdns_stop.store(true, Ordering::Relaxed);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

pub fn start(config: HostConfig) -> std::io::Result<HostServer> {
    let store = Arc::new(Mutex::new(HostStore::load(&config.data_dir)));
    let identity = {
        let mut s = store.lock().unwrap();
        if s.identity.is_none() {
            s.identity = Some(
                HostIdentity::generate(&config.name)
                    .map_err(std::io::Error::other)?,
            );
            s.save()?;
        }
        s.identity.clone().unwrap()
    };

    let state = Arc::new(Mutex::new(HostState::new(config.capabilities.clone())));
    {
        let mut st = state.lock().unwrap();
        for d in &store.lock().unwrap().paired {
            st.paired.insert(d.device_id.clone(), d.clone());
        }
    }

    let announcement = HostAnnouncement {
        name: config.name.clone(),
        host: String::new(),
        port: config.port,
        id: identity.id.clone(),
        version: env!("CARGO_PKG_VERSION").into(),
        capabilities: config.capabilities.clone(),
    };
    let mdns_stop = mdns::spawn(announcement);

    let listener = TcpListener::bind(("0.0.0.0", config.port))?;
    listener.set_nonblocking(true)?;
    let stop = Arc::new(AtomicBool::new(false));
    let stop_flag = stop.clone();
    let approve = config.approve.clone();

    let handle = thread::spawn(move || {
        while !stop_flag.load(Ordering::Relaxed) {
            match listener.accept() {
                Ok((stream, _)) => {
                    let _ = stream.set_read_timeout(Some(Duration::from_secs(30)));
                    let _ = stream.set_write_timeout(Some(Duration::from_secs(30)));
                    let store = store.clone();
                    let state = state.clone();
                    let identity = identity.clone();
                    let approve = approve.clone();
                    thread::spawn(move || {
                        if let Err(e) = handle_client(stream, store, state, identity, approve) {
                            log::warn!("host client: {e}");
                        }
                    });
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(100));
                }
                Err(e) => {
                    log::warn!("host accept: {e}");
                    thread::sleep(Duration::from_millis(200));
                }
            }
        }
    });

    Ok(HostServer {
        stop,
        mdns_stop,
        handle: Some(handle),
    })
}

fn handle_client(
    mut stream: TcpStream,
    store: Arc<Mutex<HostStore>>,
    state: Arc<Mutex<HostState>>,
    identity: HostIdentity,
    approve: ApproveFn,
) -> std::io::Result<()> {
    let req: PairRequest = read_json(&mut stream).map_err(std::io::Error::other)?;
    let code = {
        let mut st = state.lock().unwrap();
        st.begin_pairing(
            req.device_id.clone(),
            req.device_name.clone(),
            req.client_cert_pem.clone(),
        )
    };

    let approved = approve(&req, &code);
    if !approved {
        write_json(
            &mut stream,
            &serde_json::json!({"ok": false, "error": "approval denied"}),
        )
        .map_err(std::io::Error::other)?;
        return Ok(());
    }

    let paired = {
        let mut st = state.lock().unwrap();
        st.approve_pairing(&code)
    };

    let Some(device) = paired else {
        write_json(
            &mut stream,
            &serde_json::json!({"ok": false, "error": "approval failed"}),
        )
        .map_err(std::io::Error::other)?;
        return Ok(());
    };

    {
        let mut s = store.lock().unwrap();
        s.upsert_paired(device);
        s.save()?;
    }

    let caps = state.lock().unwrap().capabilities.clone();
    let response = PairAccept {
        host_id: identity.id,
        host_name: "Omarchy".into(),
        host_cert_pem: identity.cert_pem,
        capabilities: caps,
    };
    write_json(&mut stream, &serde_json::json!({"ok": true, "pair": response}))
        .map_err(std::io::Error::other)?;
    Ok(())
}

pub fn revoke_device(store: &Arc<Mutex<HostStore>>, state: &Arc<Mutex<HostState>>, device_id: &str) -> std::io::Result<bool> {
    let removed = {
        let mut st = state.lock().unwrap();
        st.revoke(device_id);
        let mut s = store.lock().unwrap();
        let removed = s.revoke(device_id);
        if removed {
            s.save()?;
        }
        removed
    };
    Ok(removed)
}

pub fn service_type() -> &'static str {
    SERVICE_TYPE
}
