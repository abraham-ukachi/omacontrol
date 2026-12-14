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
        for d in &store.lock().unwrap().paired {
            st.paired.insert(d.device_id.clone(), d.clone());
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

    loop {
        if !state.lock().unwrap().sessions.contains_key(&session_id) {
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
                            stream_audio(stream, capture);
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
                // The phone's microphone: this connection carries the phone's PCM
                // chunks into a virtual mic source on the host, one way, until the
                // phone asks to stop or hangs up.
                if let HostCommand::AudioInputStart { sample_rate, channels } = other {
                    match crate::audio::MicSource::start(sample_rate, channels) {
                        Ok(mut mic) => {
                            let _ = write_json(&mut stream, &HostEvent::AudioInputStarted);
                            loop {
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
    let _ = store;
    Ok(())
}

/// Streams the capture's chunks until the phone hangs up or asks to stop. The
/// read timeout makes the loop poll instead of block, so a hung-up phone ends
/// the stream on its own.
fn stream_audio(mut stream: StreamOwned<ServerConnection, TcpStream>, mut capture: crate::audio::Capture) {
    use base64::Engine;
    loop {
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
            match display::set_brightness(percent) {
                Ok(()) => HostEvent::DisplaySet {
                    ok: true,
                    message: format!("brightness {}%", percent.min(100)),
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
            Ok((image, width, height)) => HostEvent::ScreenFrame {
                image,
                width,
                height,
            },
            Err(error) => HostEvent::Error {
                message: error.to_string(),
            },
        },
        HostCommand::Ping
        | HostCommand::Close
        | HostCommand::AudioStart { .. }
        | HostCommand::AudioStop
        | HostCommand::AudioInputStart { .. }
        | HostCommand::AudioInputChunk { .. }
        | HostCommand::AudioInputStop => HostEvent::Error {
            message: "unexpected command".into(),
        },
    }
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
    fn host_config_requires_distinct_ports() {
        let result = start(HostConfig {
            port: 8765,
            session_port: 8765,
            ..HostConfig::default()
        });
        assert!(result.is_err());
    }
}
