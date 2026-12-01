use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use omacontrol_core::host::{
    pairing_server_config, read_json, session_server_config, write_json, HostAnnouncement,
    HostCapabilities, HostCommand, HostEvent, PairAccept, PairRequest, SessionHello,
    SessionWelcome, DEFAULT_PORT, SERVICE_TYPE,
};
pub type ApproveFn = Arc<dyn Fn(&PairRequest, &str) -> bool + Send + Sync>;
use omacontrol_core::host::HostIdentity;
use rustls::StreamOwned;
use rustls::ServerConnection;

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
    session_handle: Option<thread::JoinHandle<()>>,
}

impl HostServer {
    pub fn stop(mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.mdns_stop.store(true, Ordering::Relaxed);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
        if let Some(h) = self.session_handle.take() {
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

    let state = Arc::new(Mutex::new({
        let mut state = HostState::new(config.capabilities.clone());
        state.host_name = config.name.clone();
        state
    }));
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
        session_port: config.port.saturating_add(1),
        id: identity.id.clone(),
        version: env!("CARGO_PKG_VERSION").into(),
        capabilities: config.capabilities.clone(),
    };
    let mdns_stop = mdns::spawn(announcement);

    let listener = TcpListener::bind(("0.0.0.0", config.port))?;
    listener.set_nonblocking(true)?;
    if config.port == u16::MAX {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "host pairing port cannot be 65535",
        ));
    }
    let session_port = config.port.saturating_add(1);
    let session_listener = TcpListener::bind(("0.0.0.0", session_port))?;
    session_listener.set_nonblocking(true)?;
    let stop = Arc::new(AtomicBool::new(false));
    let stop_flag = stop.clone();
    let session_stop = stop.clone();
    let approve = config.approve.clone();
    let host_name = config.name.clone();
    let pair_store = store.clone();
    let pair_state = state.clone();
    let pair_identity = identity.clone();
    let pairing_host_name = host_name;

    let handle = thread::spawn(move || {
        while !stop_flag.load(Ordering::Relaxed) {
            match listener.accept() {
                Ok((stream, _)) => {
                    let _ = stream.set_read_timeout(Some(Duration::from_secs(30)));
                    let _ = stream.set_write_timeout(Some(Duration::from_secs(30)));
                    let store = pair_store.clone();
                    let state = pair_state.clone();
                    let identity = pair_identity.clone();
                    let approve = approve.clone();
                    let pairing_config = pairing_server_config(&identity).ok();
                    let pairing_host_name = pairing_host_name.clone();
                    thread::spawn(move || {
                        if let Err(e) = handle_pairing_client(
                            stream,
                            pairing_config,
                            store,
                            state,
                            identity,
                            pairing_host_name,
                            approve,
                        ) {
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

    let session_handle = thread::spawn(move || {
        while !session_stop.load(Ordering::Relaxed) {
            match session_listener.accept() {
                Ok((stream, _)) => {
                    let store = store.clone();
                    let state = state.clone();
                    let identity = identity.clone();
                    thread::spawn(move || {
                        let certs = {
                            let s = store.lock().unwrap();
                            s.paired.iter().map(|d| d.client_cert_pem.clone()).collect::<Vec<_>>()
                        };
                        let config = match session_server_config(&identity, &certs) {
                            Ok(config) => config,
                            Err(e) => {
                                log::warn!("session TLS config: {e}");
                                return;
                            }
                        };
                        if let Err(e) = handle_session_client(stream, config, store, state) {
                            log::warn!("host session: {e}");
                        }
                    });
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(100));
                }
                Err(e) => {
                    log::warn!("session accept: {e}");
                    thread::sleep(Duration::from_millis(200));
                }
            }
        }
    });

    Ok(HostServer {
        stop,
        mdns_stop,
        handle: Some(handle),
        session_handle: Some(session_handle),
    })
}

fn handle_pairing_client(
    stream: TcpStream,
    pairing_config: Option<Arc<rustls::ServerConfig>>,
    store: Arc<Mutex<HostStore>>,
    state: Arc<Mutex<HostState>>,
    identity: HostIdentity,
    host_name: String,
    approve: ApproveFn,
) -> std::io::Result<()> {
    let config = pairing_config.ok_or_else(|| {
        std::io::Error::other("pairing TLS configuration unavailable")
    })?;
    let connection = ServerConnection::new(config)
        .map_err(std::io::Error::other)?;
    let mut stream = StreamOwned::new(connection, stream);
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
        host_name,
        host_cert_pem: identity.cert_pem,
        capabilities: caps,
    };
    write_json(&mut stream, &serde_json::json!({"ok": true, "pair": response}))
        .map_err(std::io::Error::other)?;
    Ok(())
}

fn handle_session_client(
    stream: TcpStream,
    config: Arc<rustls::ServerConfig>,
    store: Arc<Mutex<HostStore>>,
    state: Arc<Mutex<HostState>>,
) -> std::io::Result<()> {
    let connection = ServerConnection::new(config)
        .map_err(std::io::Error::other)?;
    let mut stream = StreamOwned::new(connection, stream);
    let hello: SessionHello = read_json(&mut stream).map_err(std::io::Error::other)?;
    if hello.protocol != 1 {
        write_json(
            &mut stream,
            &HostEvent::Error {
                message: "unsupported protocol".into(),
            },
        )
        .map_err(std::io::Error::other)?;
        return Ok(());
    }
    let (device_name, welcome) = {
        let st = state.lock().unwrap();
        let Some(device) = st.paired.get(&hello.device_id) else {
            write_json(
                &mut stream,
                &HostEvent::Error {
                    message: "device is not paired".into(),
                },
            )
            .map_err(std::io::Error::other)?;
            return Ok(());
        };
        (
            device.device_name.clone(),
            (st.capabilities.clone(), st.host_name.clone()),
        )
    };
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let session_id = format!("{}-{nanos}", hello.device_id);
    let mut state_guard = state.lock().unwrap();
    let opened = state_guard.open_session(
        session_id.clone(),
        hello.device_id,
        device_name,
    );
    let Some(_) = opened else {
        write_json(
            &mut stream,
            &HostEvent::Error {
                message: "pairing state rejected session".into(),
            },
        )
        .map_err(std::io::Error::other)?;
        return Ok(());
    };
    drop(state_guard);
    let (capabilities, host_name) = welcome;
    write_json(
        &mut stream,
        &SessionWelcome {
            session_id: session_id.clone(),
            host_name,
            capabilities,
        },
    )
    .map_err(std::io::Error::other)?;

    while let Ok(command) = read_json(&mut stream) {
        let command: HostCommand = command;
        match command {
            HostCommand::Ping => {
                write_json(&mut stream, &HostEvent::Pong)
                    .map_err(std::io::Error::other)?;
            }
            HostCommand::Close => {
                write_json(
                    &mut stream,
                    &HostEvent::Closed {
                        reason: "closed by device".into(),
                    },
                )
                .map_err(std::io::Error::other)?;
                break;
            }
        }
    }
    state.lock().unwrap().close_session(&session_id);
    let _ = store;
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
