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

use crate::desktop;
use crate::display;
use crate::input::InputInjector;
use crate::mdns;
use crate::state::HostState;
use crate::store::HostStore;

pub struct HostConfig {
    pub name: String,
    pub port: u16,
    pub session_port: u16,
    pub data_dir: PathBuf,
    pub capabilities: HostCapabilities,
    pub approve: ApproveFn,
}

impl Default for HostConfig {
    fn default() -> Self {
        Self {
            name: "Omarchy".into(),
            port: DEFAULT_PORT,
            session_port: DEFAULT_PORT + 1,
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

/// A paired phone as the host's settings list it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PairedPhone {
    pub device_id: String,
    pub device_name: String,
    pub paired_at_unix: u64,
    /// A live connection right now (control, desktop feed, audio or mic).
    pub connected: bool,
    /// When it last had a session; `None` when it never connected after pairing.
    pub last_seen_unix: Option<u64>,
}

/// A handle on the running host's pairings, for the desktop app's settings: list the
/// paired phones, end a phone's session, or revoke it. Cheap to clone; usable from any
/// thread.
#[derive(Clone)]
pub struct HostController {
    store: Arc<Mutex<HostStore>>,
    state: Arc<Mutex<HostState>>,
}

impl HostController {
    /// The paired phones, oldest pairing first.
    pub fn phones(&self) -> Vec<PairedPhone> {
        let st = self.state.lock().unwrap();
        let mut phones: Vec<PairedPhone> = st
            .paired
            .values()
            .map(|d| PairedPhone {
                device_id: d.device_id.clone(),
                device_name: d.device_name.clone(),
                paired_at_unix: d.paired_at_unix,
                connected: st.connected(&d.device_id),
                last_seen_unix: st.last_seen.get(&d.device_id).copied(),
            })
            .collect();
        phones.sort_by(|a, b| {
            a.paired_at_unix
                .cmp(&b.paired_at_unix)
                .then_with(|| a.device_id.cmp(&b.device_id))
        });
        phones
    }

    /// Removes the pairing and ends the phone's live connections at once. The phone must
    /// pair again. An error means the change could not be saved to disk; the phone is
    /// still refused for as long as this host runs.
    pub fn revoke(&self, device_id: &str) -> std::io::Result<bool> {
        revoke_device(&self.store, &self.state, device_id)
    }

    /// Ends the phone's live connections and keeps the pairing.
    pub fn disconnect(&self, device_id: &str) -> usize {
        self.state.lock().unwrap().disconnect(device_id)
    }
}

pub struct HostServer {
    controller: HostController,
    stop: Arc<AtomicBool>,
    mdns_stop: Arc<AtomicBool>,
    handle: Option<thread::JoinHandle<()>>,
    session_handle: Option<thread::JoinHandle<()>>,
}

impl HostServer {
    /// A handle on the pairings of this running host.
    pub fn controller(&self) -> HostController {
        self.controller.clone()
    }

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
    if config.port == u16::MAX || config.session_port == config.port {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "host pairing and session ports must be distinct",
        ));
    }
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
        let s = store.lock().unwrap();
        for d in &s.paired {
            st.paired.insert(d.device_id.clone(), d.clone());
            if let Some(seen) = s.last_seen.get(&d.device_id) {
                st.last_seen.insert(d.device_id.clone(), *seen);
            }
        }
    }

    let announcement = HostAnnouncement {
        name: config.name.clone(),
        host: String::new(),
        port: config.port,
        session_port: config.session_port,
        id: identity.id.clone(),
        version: env!("CARGO_PKG_VERSION").into(),
        capabilities: config.capabilities.clone(),
    };
    let listener = TcpListener::bind(("0.0.0.0", config.port))?;
    listener.set_nonblocking(true)?;
    let session_port = config.session_port;
    let session_listener = TcpListener::bind(("0.0.0.0", session_port))?;
    session_listener.set_nonblocking(true)?;
    let mdns_stop = mdns::spawn(announcement);
    let stop = Arc::new(AtomicBool::new(false));
    let stop_flag = stop.clone();
    let session_stop = stop.clone();
    let controller = HostController {
        store: store.clone(),
        state: state.clone(),
    };
    let session_data_dir = config.data_dir.clone();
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
        let input = Arc::new(Mutex::new(InputInjector::new(&session_data_dir)));
        while !session_stop.load(Ordering::Relaxed) {
            match session_listener.accept() {
                Ok((stream, _)) => {
                    let store = store.clone();
                    let state = state.clone();
                    let identity = identity.clone();
                    let input = input.clone();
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
                        if let Err(e) = handle_session_client(stream, config, store, state, input) {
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
        controller,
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
    input: Arc<Mutex<InputInjector>>,
) -> std::io::Result<()> {
    let connection = ServerConnection::new(config)
        .map_err(std::io::Error::other)?;
    let mut stream = StreamOwned::new(connection, stream);
    let _ = stream.get_mut().set_read_timeout(Some(Duration::from_millis(500)));
    let hello: SessionHello = read_json(&mut stream).map_err(std::io::Error::other)?;
    // The certificate this connection proved it holds the key of. The hello's device id
    // must be the phone that certificate was paired as, so one paired phone can never
    // borrow another's pairing.
    let peer = stream
        .conn
        .peer_certificates()
        .and_then(|certs| certs.first())
        .map(|cert| omacontrol_core::host::fingerprint(cert.as_ref()));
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
        let device = st.paired.get(&hello.device_id).filter(|device| {
            peer.is_some()
                && omacontrol_core::host::cert_pem_fingerprint(&device.client_cert_pem) == peer
        });
        let Some(device) = device else {
            write_json(
                &mut stream,
                &HostEvent::Error {
                    message: omacontrol_core::host::NOT_PAIRED.into(),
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
    let hello_device_id = hello.device_id.clone();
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
    remember_seen(&store, &state, &hello_device_id);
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
    // The input daemon starts in the background, so the first click doesn't wait for it.
    if InputInjector::tools_present() {
        let warm = input.clone();
        thread::spawn(move || warm.lock().unwrap().warm_up());
    }

    loop {
        if let Err(reason) = still_live(&state, &session_id) {
            if let Some(reason) = reason {
                say_closed(&mut stream, &reason);
            }
            break;
        }
        let command: HostCommand = match read_json(&mut stream) {
            Ok(command) => command,
            Err(error) => {
                if state.lock().unwrap().sessions.contains_key(&session_id) {
                    match error {
                        omacontrol_core::Error::Io(ref io)
                            if matches!(
                                io.kind(),
                                std::io::ErrorKind::WouldBlock
                                    | std::io::ErrorKind::TimedOut
                            ) => {}
                        omacontrol_core::Error::Io(_) => break,
                        _ => log::debug!("host session frame: {error}"),
                    }
                }
                thread::sleep(Duration::from_millis(50));
                continue;
            }
        };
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
            other => {
                // An audio request turns this connection into a one-way audio
                // stream: the phone opens a dedicated connection for it, so the
                // control session's one-command-one-reply framing stays intact.
                if let HostCommand::AudioStart { .. } = other {
                    let _ = stream
                        .get_ref()
                        .set_read_timeout(Some(Duration::from_millis(100)));
                    match crate::audio::Capture::start() {
                        Ok(capture) => {
                            let _ = write_json(
                                &mut stream,
                                &HostEvent::AudioStarted {
                                    sample_rate: crate::audio::SAMPLE_RATE,
                                    channels: crate::audio::CHANNELS,
                                },
                            );
                            stream_audio(stream, capture, &state, &session_id);
                        }
                        Err(error) => {
                            let _ = write_json(
                                &mut stream,
                                &HostEvent::Error {
                                    message: error.to_string(),
                                },
                            );
                        }
                    }
                    break;
                }
                // A frame stream: this connection carries the desktop's frames, one
                // way, so a capture never holds up input on the control connection.
                if let HostCommand::ScreenStream { monitor, fps } = other {
                    stream_frames(stream, monitor, fps, &state, &session_id);
                    break;
                }
                // The phone's microphone: this connection carries the phone's PCM
                // chunks into a virtual mic source on the host, one way, until the
                // phone asks to stop or hangs up.
                if let HostCommand::AudioInputStart { sample_rate, channels } = other {
                    match crate::audio::MicSource::start(sample_rate, channels) {
                        Ok(mut mic) => {
                            let _ = write_json(&mut stream, &HostEvent::AudioInputStarted);
                            loop {
                                if let Err(reason) = still_live(&state, &session_id) {
                                    if let Some(reason) = reason {
                                        say_closed(&mut stream, &reason);
                                    }
                                    break;
                                }
                                match read_json(&mut stream) {
                                    Ok(HostCommand::AudioInputChunk { data }) => {
                                        use base64::Engine;
                                        if let Ok(pcm) = base64::engine::general_purpose::STANDARD
                                            .decode(data)
                                        {
                                            let _ = mic.write(&pcm);
                                        }
                                    }
                                    Ok(HostCommand::AudioInputStop) => {
                                        let _ = write_json(&mut stream, &HostEvent::AudioInputStopped);
                                        break;
                                    }
                                    Ok(_) => {}
                                    Err(_) => break,
                                }
                            }
                        }
                        Err(error) => {
                            let _ = write_json(
                                &mut stream,
                                &HostEvent::Error {
                                    message: error.to_string(),
                                },
                            );
                        }
                    }
                    break;
                }
                let event = run_command(other, &input);
                write_json(&mut stream, &event).map_err(std::io::Error::other)?;
            }
        }
    }
    state.lock().unwrap().close_session(&session_id);
    remember_seen(&store, &state, &hello_device_id);
    Ok(())
}

/// `Ok` while the session is live; `Err` once it ended, with the reason to tell the phone
/// when the host ended it (revoked or disconnected).
fn still_live(state: &Mutex<HostState>, session_id: &str) -> Result<(), Option<String>> {
    let mut st = state.lock().unwrap();
    if st.sessions.contains_key(session_id) {
        Ok(())
    } else {
        Err(st.take_end_reason(session_id))
    }
}

/// Tells the phone why the host ended its connection, then closes it cleanly: TLS
/// close_notify, and a short drain so the phone reads the reason instead of a reset.
fn say_closed(stream: &mut StreamOwned<ServerConnection, TcpStream>, reason: &str) {
    use std::io::{Read, Write};
    let _ = write_json(
        &mut *stream,
        &HostEvent::Closed {
            reason: reason.to_string(),
        },
    );
    stream.conn.send_close_notify();
    let _ = stream.flush();
    let _ = stream.get_ref().shutdown(std::net::Shutdown::Write);
    let _ = stream.get_ref().set_read_timeout(Some(Duration::from_millis(100)));
    let deadline = std::time::Instant::now() + Duration::from_secs(1);
    let mut sink = [0u8; 4096];
    while std::time::Instant::now() < deadline {
        match stream.sock.read(&mut sink) {
            Ok(0) => break,
            Ok(_) => {}
            Err(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {}
            Err(_) => break,
        }
    }
}

/// Persists when a still-paired phone was last seen, so the settings list keeps it across
/// restarts. A revoked phone is never written back.
fn remember_seen(store: &Mutex<HostStore>, state: &Mutex<HostState>, device_id: &str) {
    let seen = state.lock().unwrap().last_seen.get(device_id).copied();
    let Some(seen) = seen else { return };
    let mut s = store.lock().unwrap();
    if s.paired.iter().any(|d| d.device_id == device_id) {
        s.last_seen.insert(device_id.to_string(), seen);
        if let Err(error) = s.save() {
            log::warn!("could not save when the phone was last seen: {error}");
        }
    }
}

/// Streams the capture's chunks until the phone hangs up or asks to stop. The
/// read timeout makes the loop poll instead of block, so a hung-up phone ends
/// the stream on its own.
fn stream_audio(
    mut stream: StreamOwned<ServerConnection, TcpStream>,
    mut capture: crate::audio::Capture,
    state: &Mutex<HostState>,
    session_id: &str,
) {
    use base64::Engine;
    loop {
        if let Err(reason) = still_live(state, session_id) {
            if let Some(reason) = reason {
                say_closed(&mut stream, &reason);
            }
            break;
        }
        match read_json(&mut stream) {
            Ok(HostCommand::AudioStop | HostCommand::Close) => {
                let _ = write_json(&mut stream, &HostEvent::AudioStopped);
                break;
            }
            Ok(_) => {}
            Err(omacontrol_core::Error::Io(error))
                if matches!(
                    error.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) => {}
            Err(_) => break,
        }
        if let Some(chunk) = capture.chunk() {
            let encoded = base64::engine::general_purpose::STANDARD.encode(chunk);
            if write_json(&mut stream, &HostEvent::AudioChunk { data: encoded }).is_err() {
                break;
            }
        } else {
            thread::sleep(Duration::from_millis(5));
        }
    }
    capture.stop();
}

/// How often a frame stream re-reads the monitor list (focus changes, plugs).
const STREAM_MONITORS_EVERY: Duration = Duration::from_millis(500);
/// A phone that takes no frame for this long has gone; the stream ends.
const STREAM_WRITE_WITHIN: Duration = Duration::from_secs(3);

/// Pushes frames of `monitor` (or the focused one) at most `fps` times a second until
/// the phone hangs up or the session ends. The next capture starts only once the last
/// frame went out, so a phone that reads slowly gets fewer, fresh frames instead of a
/// queue of stale ones. A failed capture is sent as an `Error` (the phone shows it)
/// and retried a second later.
fn stream_frames(
    mut stream: StreamOwned<ServerConnection, TcpStream>,
    monitor: Option<String>,
    fps: u8,
    state: &Mutex<HostState>,
    session_id: &str,
) {
    let interval = Duration::from_millis(1000 / u64::from(fps.clamp(1, 30)));
    let _ = stream.sock.set_write_timeout(Some(STREAM_WRITE_WITHIN));
    let mut monitors = Vec::new();
    let mut listed: Option<std::time::Instant> = None;
    loop {
        if let Err(reason) = still_live(state, session_id) {
            if let Some(reason) = reason {
                say_closed(&mut stream, &reason);
            }
            break;
        }
        let started = std::time::Instant::now();
        if listed.is_none_or(|t| t.elapsed() >= STREAM_MONITORS_EVERY) {
            // A busy hyprctl keeps the last list rather than dropping a frame.
            if let Ok(fresh) = display::monitors() {
                monitors = fresh;
            }
            listed = Some(started);
        }
        let event = match desktop::capture_from(&monitors, monitor.as_deref()) {
            Ok(frame) => frame_event(frame),
            Err(error) => HostEvent::Error {
                message: error.to_string(),
            },
        };
        let failed = matches!(event, HostEvent::Error { .. });
        if write_json(&mut stream, &event).is_err() {
            break;
        }
        thread::sleep(if failed {
            Duration::from_secs(1)
        } else {
            interval.saturating_sub(started.elapsed())
        });
    }
}

fn frame_event(frame: desktop::Captured) -> HostEvent {
    HostEvent::ScreenFrame {
        image: frame.image,
        width: frame.width,
        height: frame.height,
        source_width: frame.source_width,
        source_height: frame.source_height,
    }
}

/// One command from the phone, answered with the event that says what happened.
fn run_command(command: HostCommand, input: &Arc<Mutex<InputInjector>>) -> HostEvent {
    match command {
        HostCommand::PointerMove { dx, dy } => match input.lock().unwrap().move_relative(dx, dy) {
            Ok(()) => HostEvent::PointerMoved,
            Err(error) => HostEvent::Error {
                message: error.to_string(),
            },
        },
        HostCommand::PointerScroll { dx, dy } => match input.lock().unwrap().scroll(dx, dy) {
            Ok(()) => HostEvent::PointerMoved,
            Err(error) => HostEvent::Error {
                message: error.to_string(),
            },
        },
        HostCommand::PointerTo { x, y } => match input.lock().unwrap().move_to(x, y) {
            Ok(()) => HostEvent::PointerMoved,
            Err(error) => HostEvent::Error {
                message: error.to_string(),
            },
        },
        HostCommand::PointerButton { button, down } => {
            match input.lock().unwrap().button(&button, down) {
                Ok(()) => HostEvent::PointerMoved,
                Err(error) => HostEvent::Error {
                    message: error.to_string(),
                },
            }
        }
        HostCommand::Key { key, down } => match input.lock().unwrap().key(&key, down) {
            Ok(()) => HostEvent::KeySent,
            Err(error) => HostEvent::Error {
                message: error.to_string(),
            },
        },
        HostCommand::Text { text } => match input.lock().unwrap().text(&text) {
            Ok(()) => HostEvent::TextSent,
            Err(error) => HostEvent::Error {
                message: error.to_string(),
            },
        },
        HostCommand::DisplayList => match display::monitors() {
            Ok(monitors) => HostEvent::Displays {
                monitors,
                brightness: display::brightness(),
            },
            Err(error) => HostEvent::Error {
                message: error.to_string(),
            },
        },
        HostCommand::DisplayBrightness { percent } => {
            // The reply carries the level the panel reads afterwards, so the phone's slider
            // settles on the host's real value.
            match display::set_brightness(percent) {
                Ok(now) => HostEvent::DisplaySet {
                    ok: true,
                    message: format!("brightness {now}%"),
                },
                Err(error) => HostEvent::DisplaySet {
                    ok: false,
                    message: error.to_string(),
                },
            }
        }
        HostCommand::DisplayFocus { name } => match display::focus(&name) {
            Ok(()) => HostEvent::DisplaySet {
                ok: true,
                message: format!("showing {name}"),
            },
            Err(error) => HostEvent::DisplaySet {
                ok: false,
                message: error.to_string(),
            },
        },
        HostCommand::ScreenCapture { monitor } => match desktop::capture(monitor.as_deref()) {
            Ok(frame) => frame_event(frame),
            Err(error) => HostEvent::Error {
                message: error.to_string(),
            },
        },
        // The backlight on its own: it reaches the phone even when `hyprctl monitors`
        // fails (the monitor list's error used to take the level with it).
        HostCommand::BrightnessGet => HostEvent::Brightness {
            percent: display::brightness(),
        },
        HostCommand::Ping
        | HostCommand::Close
        | HostCommand::AudioStart { .. }
        | HostCommand::ScreenStream { .. }
        | HostCommand::AudioStop
        | HostCommand::AudioInputStart { .. }
        | HostCommand::AudioInputChunk { .. }
        | HostCommand::AudioInputStop => HostEvent::Error {
            message: "unexpected command".into(),
        },
    }
}

/// Revokes a paired phone: it leaves the in-memory pairings first (so its live
/// connections end and the next handshake refuses its certificate at once), then the
/// saved store and its backup, so a restart cannot bring it back.
pub fn revoke_device(
    store: &Arc<Mutex<HostStore>>,
    state: &Arc<Mutex<HostState>>,
    device_id: &str,
) -> std::io::Result<bool> {
    let in_memory = state.lock().unwrap().revoke(device_id);
    let mut s = store.lock().unwrap();
    let saved = s.revoke(device_id);
    if saved {
        s.save_revocation()?;
    }
    Ok(in_memory || saved)
}

pub fn service_type() -> &'static str {
    SERVICE_TYPE
}

#[cfg(test)]
mod tests {
    use super::*;
    use omacontrol_core::host::{open_host_session, open_mic_stream, pair_host, HostIdentity};
    use std::fs;
    use std::net::TcpListener;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn free_pair_port() -> u16 {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        listener.local_addr().unwrap().port()
    }

    fn temp_dir() -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("omacontrol-host-test-{nanos}-{}", std::process::id()))
    }

    #[test]
    fn the_phone_mic_feeds_a_virtual_source() {
        // The virtual source needs PulseAudio's `pactl` (PipeWire's pulse layer);
        // CI runners have no sound server, so there is nothing to prove there.
        let sound_server = std::process::Command::new("pactl")
            .arg("info")
            .output()
            .is_ok_and(|o| o.status.success());
        if !sound_server {
            eprintln!("skipped: no running PulseAudio/PipeWire server (pactl info failed)");
            return;
        }
        let pairing_port = free_pair_port();
        let session_port = pairing_port.checked_add(1).unwrap();
        let data_dir = temp_dir();
        fs::create_dir_all(&data_dir).unwrap();
        let server = start(HostConfig {
            name: "Test Host".into(),
            port: pairing_port,
            session_port,
            data_dir: data_dir.clone(),
            capabilities: HostCapabilities::default(),
            approve: Arc::new(|_, _| true),
        })
        .unwrap();
        thread::sleep(Duration::from_millis(150));

        let host = HostAnnouncement {
            name: "Test Host".into(),
            host: "127.0.0.1".into(),
            port: pairing_port,
            session_port,
            id: "test-host".into(),
            version: "test".into(),
            capabilities: HostCapabilities::default(),
        };
        let identity = HostIdentity::generate("OmaControl Test Phone").unwrap();
        let accepted = pair_host(&host, "Test Phone", &identity).unwrap();

        // A reader for the pipe: it waits for the pipe, then blocks until the
        // host's virtual source opens the write end, which proves the source was
        // created.
        let reader = thread::spawn(|| {
            use std::io::Read;
            let path = std::env::temp_dir().join("omacontrol-mic.pcm");
            let mut pipe = None;
            for _ in 0..100 {
                if let Ok(opened) = std::fs::File::open(&path) {
                    pipe = Some(opened);
                    break;
                }
                thread::sleep(Duration::from_millis(50));
            }
            let mut pipe = pipe.expect("the virtual mic pipe to appear");
            let mut pcm = vec![0u8; 16];
            pipe.read_exact(&mut pcm).expect("the sent chunk to arrive");
            pcm
        });
        thread::sleep(Duration::from_millis(50));

        let mut mic = open_mic_stream(&host, &identity, &accepted.host_cert_pem, &identity.id, 48_000, 1)
            .expect("the mic stream to open");
        mic.send_chunk(&[7u8; 16]).unwrap();
        assert_eq!(reader.join().unwrap(), [7u8; 16], "the host pipe got the phone's bytes");
        mic.stop();

        // The source and its pipe are gone once the stream ends.
        thread::sleep(Duration::from_millis(100));
        assert!(!std::env::temp_dir().join("omacontrol-mic.pcm").exists());
        server.stop();
        let _ = fs::remove_dir_all(data_dir);
    }

    #[test]
    fn pairs_pings_and_closes_over_loopback() {
        let pairing_port = free_pair_port();
        let session_port = pairing_port.checked_add(1).unwrap();
        let data_dir = temp_dir();
        fs::create_dir_all(&data_dir).unwrap();
        let server = start(HostConfig {
            name: "Test Host".into(),
            port: pairing_port,
            session_port,
            data_dir: data_dir.clone(),
            capabilities: HostCapabilities {
                keyboard: true,
                pointer: true,
                ..HostCapabilities::default()
            },
            approve: Arc::new(|_, _| true),
        })
        .unwrap();

        thread::sleep(Duration::from_millis(150));
        let host = HostAnnouncement {
            name: "Test Host".into(),
            host: "127.0.0.1".into(),
            port: pairing_port,
            session_port,
            id: "test-host".into(),
            version: "test".into(),
            capabilities: HostCapabilities::default(),
        };
        let identity = HostIdentity::generate("OmaControl Test Phone").unwrap();
        let accepted = pair_host(&host, "Test Phone", &identity).unwrap();
        let mut session =
            open_host_session(&host, &identity, &accepted.host_cert_pem, &identity.id).unwrap();
        assert_eq!(session.welcome.host_name, "Test Host");
        session.ping().unwrap();
        session.close().unwrap();
        server.stop();
        let _ = fs::remove_dir_all(data_dir);
    }

    #[test]
    fn desktop_commands_answer_over_loopback() {
        let pairing_port = free_pair_port();
        let session_port = pairing_port.checked_add(1).unwrap();
        let data_dir = temp_dir();
        fs::create_dir_all(&data_dir).unwrap();
        let server = start(HostConfig {
            name: "Test Host".into(),
            port: pairing_port,
            session_port,
            data_dir: data_dir.clone(),
            capabilities: HostCapabilities {
                keyboard: true,
                pointer: true,
                desktop_view: true,
                displays: true,
                ..HostCapabilities::default()
            },
            approve: Arc::new(|_, _| true),
        })
        .unwrap();

        thread::sleep(Duration::from_millis(150));
        let host = HostAnnouncement {
            name: "Test Host".into(),
            host: "127.0.0.1".into(),
            port: pairing_port,
            session_port,
            id: "test-host".into(),
            version: "test".into(),
            capabilities: HostCapabilities::default(),
        };
        let identity = HostIdentity::generate("OmaControl Test Phone").unwrap();
        let accepted = pair_host(&host, "Test Phone", &identity).unwrap();
        let mut session =
            open_host_session(&host, &identity, &accepted.host_cert_pem, &identity.id).unwrap();

        // Every desktop command must get its answer back, not hang or drop the session.
        // A no-op pointer move and the read-only display and screen queries are safe to run
        // for real; a machine without the tools answers with an error naming the tool.
        match session.pointer_move(0, 0) {
            Ok(()) => {}
            Err(error) => assert!(error.to_string().contains("ydotool"), "{error}"),
        }
        match session.displays() {
            Ok((monitors, _)) => assert!(!monitors.is_empty()),
            Err(error) => assert!(error.to_string().contains("hyprctl"), "{error}"),
        }
        match session.capture(None) {
            Ok(event) => {
                if let HostEvent::ScreenFrame {
                    image,
                    width,
                    height,
                    ..
                } = event
                {
                    assert!(!image.is_empty());
                    assert!(width > 0 && height > 0);
                }
            }
            Err(error) => {
                let message = error.to_string();
                assert!(message.contains("grim") || message.contains("hyprctl"), "{error}")
            }
        }
        session.ping().unwrap();
        session.close().unwrap();
        server.stop();
        let _ = fs::remove_dir_all(data_dir);
    }

    #[test]
    fn frames_stream_on_their_own_connection_while_input_answers() {
        let pairing_port = free_pair_port();
        let session_port = pairing_port.checked_add(1).unwrap();
        let data_dir = temp_dir();
        fs::create_dir_all(&data_dir).unwrap();
        let server = start(HostConfig {
            name: "Test Host".into(),
            port: pairing_port,
            session_port,
            data_dir: data_dir.clone(),
            capabilities: HostCapabilities {
                displays: true,
                frame_stream: true,
                brightness: true,
                ..HostCapabilities::default()
            },
            approve: Arc::new(|_, _| true),
        })
        .unwrap();
        thread::sleep(Duration::from_millis(150));
        let host = HostAnnouncement {
            name: "Test Host".into(),
            host: "127.0.0.1".into(),
            port: pairing_port,
            session_port,
            id: "test-host".into(),
            version: "test".into(),
            capabilities: HostCapabilities::default(),
        };
        let identity = HostIdentity::generate("OmaControl Test Phone").unwrap();
        let accepted = pair_host(&host, "Test Phone", &identity).unwrap();
        let mut session =
            open_host_session(&host, &identity, &accepted.host_cert_pem, &identity.id).unwrap();
        assert!(session.welcome.capabilities.frame_stream);
        let mut feed = omacontrol_core::host::open_frame_feed(
            &host,
            &identity,
            &accepted.host_cert_pem,
            &identity.id,
            10,
            Duration::from_secs(2),
        )
        .unwrap();
        assert!(feed.streaming());
        // The stream pushes frames (or, without grim/Hyprland here, the error naming
        // what is missing) without being asked again.
        for _ in 0..2 {
            match feed.next_frame() {
                Ok(frame) => {
                    assert!(!frame.image.is_empty());
                    assert!(frame.width > 0 && frame.source_width >= frame.width);
                }
                Err(error) => {
                    let message = error.to_string();
                    assert!(
                        message.contains("grim") || message.contains("monitor"),
                        "{error}"
                    );
                }
            }
        }
        // Meanwhile the control session answers at once: pings and the backlight on
        // its own (no backlight on a CI runner is `None`, not an error).
        let started = std::time::Instant::now();
        for _ in 0..5 {
            session.ping().unwrap();
        }
        assert!(started.elapsed() < Duration::from_secs(1));
        let _ = session.brightness().unwrap();
        drop(feed);
        session.close().unwrap();
        server.stop();
        let _ = fs::remove_dir_all(data_dir);
    }

    #[test]
    fn an_older_host_is_asked_for_each_frame() {
        let (server, host, data_dir) = loopback_host();
        let identity = HostIdentity::generate("OmaControl Test Phone").unwrap();
        let accepted = pair_host(&host, "Test Phone", &identity).unwrap();
        let mut feed = omacontrol_core::host::open_frame_feed(
            &host,
            &identity,
            &accepted.host_cert_pem,
            &identity.id,
            10,
            Duration::from_secs(2),
        )
        .unwrap();
        // The loopback host doesn't advertise the stream: the feed asks per frame.
        assert!(!feed.streaming());
        match feed.next_frame() {
            Ok(frame) => assert!(!frame.image.is_empty()),
            Err(error) => {
                let message = error.to_string();
                assert!(
                    message.contains("grim") || message.contains("hyprctl") || message.contains("monitor"),
                    "{error}"
                );
            }
        }
        drop(feed);
        server.stop();
        let _ = fs::remove_dir_all(data_dir);
    }

    /// A loopback host that approves every pairing, and the announcement phones dial.
    fn loopback_host() -> (HostServer, HostAnnouncement, PathBuf) {
        let pairing_port = free_pair_port();
        let session_port = pairing_port.checked_add(1).unwrap();
        let data_dir = temp_dir();
        fs::create_dir_all(&data_dir).unwrap();
        let server = start(HostConfig {
            name: "Test Host".into(),
            port: pairing_port,
            session_port,
            data_dir: data_dir.clone(),
            capabilities: HostCapabilities::default(),
            approve: Arc::new(|_, _| true),
        })
        .unwrap();
        thread::sleep(Duration::from_millis(150));
        let host = HostAnnouncement {
            name: "Test Host".into(),
            host: "127.0.0.1".into(),
            port: pairing_port,
            session_port,
            id: "test-host".into(),
            version: "test".into(),
            capabilities: HostCapabilities::default(),
        };
        (server, host, data_dir)
    }

    #[test]
    fn revoke_closes_the_live_session_and_refuses_the_cert() {
        use omacontrol_core::host::host_refused;
        let (server, host, data_dir) = loopback_host();
        let controller = server.controller();
        let phone = HostIdentity::generate("OmaControl Test Phone").unwrap();
        let other = HostIdentity::generate("OmaControl Other Phone").unwrap();
        let accepted = pair_host(&host, "Test Phone", &phone).unwrap();
        pair_host(&host, "Other Phone", &other).unwrap();

        let mut session = open_host_session(&host, &phone, &accepted.host_cert_pem, &phone.id).unwrap();
        session.ping().unwrap();
        let phones = controller.phones();
        assert_eq!(phones.len(), 2);
        assert!(phones.iter().any(|p| p.device_id == phone.id && p.connected));

        assert!(controller.revoke(&phone.id).unwrap());
        assert_eq!(controller.phones().len(), 1);
        // The live session ends with the reason, so the phone knows it was removed.
        thread::sleep(Duration::from_millis(700));
        let error = session.ping().unwrap_err();
        assert!(host_refused(&error), "{error}");

        // The revoked certificate is refused on the next connect, and keeps being refused.
        for _ in 0..2 {
            let error = open_host_session(&host, &phone, &accepted.host_cert_pem, &phone.id)
                .err()
                .expect("a revoked phone must not get a session");
            assert!(host_refused(&error), "{error}");
        }
        // A restart does not bring the pairing back.
        server.stop();
        let restarted = start(HostConfig {
            name: "Test Host".into(),
            port: host.port,
            session_port: host.session_port,
            data_dir: data_dir.clone(),
            capabilities: HostCapabilities::default(),
            approve: Arc::new(|_, _| false),
        })
        .unwrap();
        thread::sleep(Duration::from_millis(150));
        let error = open_host_session(&host, &phone, &accepted.host_cert_pem, &phone.id)
            .err()
            .expect("a revoked phone must stay revoked after a restart");
        assert!(host_refused(&error), "{error}");
        // The other phone still connects.
        let mut kept = open_host_session(&host, &other, &accepted.host_cert_pem, &other.id).unwrap();
        kept.ping().unwrap();
        kept.close().unwrap();
        restarted.stop();
        let _ = fs::remove_dir_all(data_dir);
    }

    #[test]
    fn revoking_the_last_phone_still_refuses_it_with_an_alert() {
        use omacontrol_core::host::host_refused;
        let (server, host, data_dir) = loopback_host();
        let phone = HostIdentity::generate("OmaControl Test Phone").unwrap();
        let accepted = pair_host(&host, "Test Phone", &phone).unwrap();
        assert!(server.controller().revoke(&phone.id).unwrap());
        let error = open_host_session(&host, &phone, &accepted.host_cert_pem, &phone.id)
            .err()
            .expect("no phone is paired");
        assert!(host_refused(&error), "{error}");
        server.stop();
        let _ = fs::remove_dir_all(data_dir);
    }

    #[test]
    fn a_paired_phone_cannot_borrow_another_phones_pairing() {
        use omacontrol_core::host::host_refused;
        let (server, host, data_dir) = loopback_host();
        let phone = HostIdentity::generate("OmaControl Test Phone").unwrap();
        let other = HostIdentity::generate("OmaControl Other Phone").unwrap();
        let accepted = pair_host(&host, "Test Phone", &phone).unwrap();
        pair_host(&host, "Other Phone", &other).unwrap();
        // `other` holds a trusted certificate but claims `phone`'s device id.
        let error = open_host_session(&host, &other, &accepted.host_cert_pem, &phone.id)
            .err()
            .expect("the hello must match the certificate");
        assert!(host_refused(&error), "{error}");
        server.stop();
        let _ = fs::remove_dir_all(data_dir);
    }

    #[test]
    fn disconnect_ends_the_session_and_keeps_the_pairing() {
        use omacontrol_core::host::{host_ended_session, host_refused};
        let (server, host, data_dir) = loopback_host();
        let controller = server.controller();
        let phone = HostIdentity::generate("OmaControl Test Phone").unwrap();
        let accepted = pair_host(&host, "Test Phone", &phone).unwrap();
        let mut session = open_host_session(&host, &phone, &accepted.host_cert_pem, &phone.id).unwrap();
        session.ping().unwrap();
        assert_eq!(controller.disconnect(&phone.id), 1);
        thread::sleep(Duration::from_millis(700));
        let error = session.ping().unwrap_err();
        assert!(host_ended_session(&error), "{error}");
        assert!(!host_refused(&error));
        let listed = controller.phones();
        assert_eq!(listed.len(), 1);
        assert!(!listed[0].connected);
        assert!(listed[0].last_seen_unix.is_some());
        // Still paired: it can connect again.
        let mut again = open_host_session(&host, &phone, &accepted.host_cert_pem, &phone.id).unwrap();
        again.ping().unwrap();
        again.close().unwrap();
        server.stop();
        let _ = fs::remove_dir_all(data_dir);
    }

    #[test]
    fn host_config_requires_distinct_ports() {
        let result = start(HostConfig {
            port: 8765,
            session_port: 8765,
            ..HostConfig::default()
        });
        assert!(result.is_err());
    }
}
