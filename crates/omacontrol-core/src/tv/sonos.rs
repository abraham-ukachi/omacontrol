//! Sonos local control over UPnP/SOAP on TCP port `1400`.
//!
//! Uses documented Sonos local interfaces:
//! - `GET /xml/device_description.xml` for the room name and model.
//! - UPnP AVTransport (`/MediaRenderer/AVTransport/Control`): play, pause, transport state.
//! - UPnP RenderingControl (`/MediaRenderer/RenderingControl/Control`): volume and mute.
//!
//! Status: implemented as **Beta / untested** (verified against a local fake HTTP server;
//! real-soundbar validation is still pending for issue #5).

use std::time::Duration;

use super::Remote;
use crate::{App, Error, Key, Result};

/// Default Sonos UPnP HTTP port.
pub const DEFAULT_PORT: u16 = 1400;
const DEFAULT_TIMEOUT: Duration = Duration::from_secs(3);
/// How much one volume key press changes the volume.
const VOLUME_STEP: i64 = 5;
const AV_TRANSPORT: &str = "urn:schemas-upnp-org:service:AVTransport:1";
const RENDERING_CONTROL: &str = "urn:schemas-upnp-org:service:RenderingControl:1";
const AV_PATH: &str = "/MediaRenderer/AVTransport/Control";
const RC_PATH: &str = "/MediaRenderer/RenderingControl/Control";

/// A live Sonos speaker (soundbar or speaker) session.
pub struct Sonos {
    base: String,
    agent: ureq::Agent,
    room: String,
    model: String,
}

impl Sonos {
    /// Connects to a Sonos speaker at `host` (port `1400`) and reads its description.
    pub fn connect(host: &str) -> Result<Sonos> {
        Self::at(&format!("http://{host}:{DEFAULT_PORT}"))
    }

    /// Connects to an explicit base URL (used by tests against a local fake server).
    fn at(base: &str) -> Result<Sonos> {
        let agent = ureq::AgentBuilder::new().timeout(DEFAULT_TIMEOUT).build();
        let description = agent
            .get(&format!("{base}/xml/device_description.xml"))
            .call()?
            .into_string()?;
        Ok(Sonos {
            base: base.to_string(),
            agent,
            room: tag(&description, "roomName").unwrap_or_default(),
            model: tag(&description, "modelName").unwrap_or_default(),
        })
    }

    /// Sends one UPnP/SOAP action and returns the reply body.
    fn soap(&self, path: &str, service: &str, action: &str, args: &str) -> Result<String> {
        let body = format!(
            "<?xml version=\"1.0\" encoding=\"utf-8\"?>\
             <s:Envelope xmlns:s=\"http://schemas.xmlsoap.org/soap/envelope/\" s:encodingStyle=\"http://schemas.xmlsoap.org/soap/encoding/\">\
             <s:Body><u:{action} xmlns:u=\"{service}\">{args}</u:{action}></s:Body></s:Envelope>"
        );
        let result = self
            .agent
            .post(&format!("{}{path}", self.base))
            .set("Content-Type", "text/xml; charset=\"utf-8\"")
            .set("SOAPACTION", &format!("\"{service}#{action}\""))
            .send_string(&body);
        match result {
            Ok(response) => Ok(response.into_string()?),
            Err(ureq::Error::Status(code, response)) => {
                let detail = response.into_string().unwrap_or_default();
                Err(Error::Protocol(format!(
                    "Sonos {action} failed (HTTP {code}){}",
                    upnp_error(&detail)
                )))
            }
            Err(error) => Err(error.into()),
        }
    }

    /// The room name the speaker was given in the Sonos app.
    pub fn room_name(&self) -> &str {
        &self.room
    }

    /// The speaker model (`Sonos Arc`, `Sonos Beam`…), when the device reports it.
    pub fn model(&self) -> &str {
        &self.model
    }

    /// The UPnP AVTransport state (`PLAYING`, `PAUSED_PLAYBACK`, `STOPPED`…).
    pub fn transport_state(&self) -> Result<String> {
        let response = self.soap(
            AV_PATH,
            AV_TRANSPORT,
            "GetTransportInfo",
            "<InstanceID>0</InstanceID>",
        )?;
        tag(&response, "CurrentTransportState")
            .ok_or_else(|| Error::Protocol("Sonos: no transport state in reply".into()))
    }

    /// The current master volume, from `0` to `100`.
    pub fn volume(&self) -> Result<i64> {
        let response = self.soap(
            RC_PATH,
            RENDERING_CONTROL,
            "GetVolume",
            "<InstanceID>0</InstanceID><Channel>Master</Channel>",
        )?;
        parse_i64_tag(&response, "CurrentVolume")
            .ok_or_else(|| Error::Protocol("Sonos: no volume in reply".into()))
    }

    /// Sets the master volume; values outside `0..=100` are clamped.
    pub fn set_volume(&self, volume: i64) -> Result<()> {
        let volume = volume.clamp(0, 100);
        self.soap(
            RC_PATH,
            RENDERING_CONTROL,
            "SetVolume",
            &format!(
                "<InstanceID>0</InstanceID><Channel>Master</Channel><DesiredVolume>{volume}</DesiredVolume>"
            ),
        )?;
        Ok(())
    }

    /// Whether the master channel is muted.
    pub fn muted(&self) -> Result<bool> {
        let response = self.soap(
            RC_PATH,
            RENDERING_CONTROL,
            "GetMute",
            "<InstanceID>0</InstanceID><Channel>Master</Channel>",
        )?;
        match tag(&response, "CurrentMute").as_deref() {
            Some("1") => Ok(true),
            Some("0") => Ok(false),
            other => Err(Error::Protocol(format!(
                "Sonos: unexpected mute state {other:?}"
            ))),
        }
    }

    /// Mutes or unmutes the master channel.
    pub fn set_muted(&self, mute: bool) -> Result<()> {
        self.soap(
            RC_PATH,
            RENDERING_CONTROL,
            "SetMute",
            &format!(
                "<InstanceID>0</InstanceID><Channel>Master</Channel><DesiredMute>{}</DesiredMute>",
                u8::from(mute)
            ),
        )?;
        Ok(())
    }

    fn play(&self) -> Result<()> {
        self.soap(
            AV_PATH,
            AV_TRANSPORT,
            "Play",
            "<InstanceID>0</InstanceID><Speed>1</Speed>",
        )?;
        Ok(())
    }

    fn pause(&self) -> Result<()> {
        self.soap(AV_PATH, AV_TRANSPORT, "Pause", "<InstanceID>0</InstanceID>")?;
        Ok(())
    }
}

impl Remote for Sonos {
    fn press(&mut self, key: Key) -> Result<()> {
        match key {
            Key::PlayPause => {
                if self.transport_state()? == "PLAYING" {
                    self.pause()
                } else {
                    self.play()
                }
            }
            Key::Mute => self.set_muted(!self.muted()?),
            Key::VolumeUp => self.set_volume(self.volume()? + VOLUME_STEP),
            Key::VolumeDown => self.set_volume(self.volume()? - VOLUME_STEP),
            other => Err(Error::Unsupported(format!("{other:?} on Sonos speaker"))),
        }
    }

    fn type_text(&mut self, _text: &str) -> Result<()> {
        Err(Error::Unsupported("text input on Sonos speaker".into()))
    }

    fn launch(&mut self, app: App) -> Result<()> {
        Err(Error::Unsupported(format!(
            "{} on Sonos speaker",
            app.label()
        )))
    }

    fn device_name(&self) -> Option<String> {
        (!self.room.is_empty()).then(|| self.room.clone())
    }

    fn device_model(&self) -> Option<String> {
        (!self.model.is_empty()).then(|| self.model.clone())
    }
}

/// The trimmed text of the first `<name>…</name>` element, with XML entities decoded.
fn tag(text: &str, name: &str) -> Option<String> {
    let open = format!("<{name}>");
    let close = format!("</{name}>");
    let start = text.find(&open)? + open.len();
    let end = start + text[start..].find(&close)?;
    Some(decode_entities(text[start..end].trim()))
}

fn parse_i64_tag(text: &str, name: &str) -> Option<i64> {
    tag(text, name)?.parse().ok()
}

fn decode_entities(text: &str) -> String {
    text.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

/// The UPnP error code and description of a SOAP fault body, as a suffix for an error message.
fn upnp_error(body: &str) -> String {
    let code = tag(body, "errorCode");
    let description = tag(body, "errorDescription");
    match (code, description) {
        (Some(code), Some(description)) => format!(": UPnP error {code} ({description})"),
        (Some(code), None) => format!(": UPnP error {code}"),
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};
    use std::thread;

    #[derive(Default)]
    struct FakeState {
        transport: String,
        volume: i64,
        mute: bool,
    }

    struct FakeSonos {
        addr: String,
        requests: Arc<Mutex<Vec<(String, String)>>>,
        stop: Arc<AtomicBool>,
        handle: Option<thread::JoinHandle<()>>,
    }

    impl FakeSonos {
        fn spawn() -> FakeSonos {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            listener.set_nonblocking(true).unwrap();
            let addr = listener.local_addr().unwrap().to_string();
            let requests = Arc::new(Mutex::new(Vec::new()));
            let log = requests.clone();
            let stop = Arc::new(AtomicBool::new(false));
            let stop_flag = stop.clone();
            let handle = thread::spawn(move || {
                let mut state = FakeState {
                    transport: "PAUSED_PLAYBACK".into(),
                    volume: 20,
                    mute: false,
                };
                while !stop_flag.load(Ordering::SeqCst) {
                    match listener.accept() {
                        Ok((stream, _)) => {
                            let _ = handle_request(stream, &mut state, &log);
                        }
                        Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                            thread::sleep(Duration::from_millis(2));
                        }
                        Err(_) => break,
                    }
                }
            });
            FakeSonos {
                addr,
                requests,
                stop,
                handle: Some(handle),
            }
        }
    }

    impl Drop for FakeSonos {
        fn drop(&mut self) {
            self.stop.store(true, Ordering::SeqCst);
            if let Some(handle) = self.handle.take() {
                let _ = handle.join();
            }
        }
    }

    struct Request {
        path: String,
        action: String,
        body: String,
    }

    fn read_request(stream: &mut TcpStream) -> Option<Request> {
        stream.set_read_timeout(Some(Duration::from_secs(2))).ok()?;
        let mut reader = BufReader::new(stream.try_clone().ok()?);
        let mut request_line = String::new();
        reader.read_line(&mut request_line).ok()?;
        let path = request_line.split_whitespace().nth(1)?.to_string();
        let mut content_length = 0usize;
        let mut action = String::new();
        loop {
            let mut line = String::new();
            if reader.read_line(&mut line).ok()? == 0 {
                break;
            }
            let trimmed = line.trim_end_matches(['\r', '\n']);
            if trimmed.is_empty() {
                break;
            }
            if let Some((name, value)) = trimmed.split_once(':') {
                if name.eq_ignore_ascii_case("content-length") {
                    content_length = value.trim().parse().unwrap_or(0);
                } else if name.eq_ignore_ascii_case("soapaction") {
                    let value = value.trim().trim_matches('"');
                    action = value.rsplit('#').next().unwrap_or("").to_string();
                }
            }
        }
        let mut body = vec![0u8; content_length];
        if content_length > 0 {
            reader.read_exact(&mut body).ok()?;
        }
        Some(Request {
            path,
            action,
            body: String::from_utf8(body).ok()?,
        })
    }

    fn envelope(action: &str, service: &str, inner: &str) -> String {
        format!(
            "<?xml version=\"1.0\"?><s:Envelope xmlns:s=\"http://schemas.xmlsoap.org/soap/envelope/\">\
             <s:Body><u:{action}Response xmlns:u=\"{service}\">{inner}</u:{action}Response></s:Body></s:Envelope>"
        )
    }

    fn handle_request(
        mut stream: TcpStream,
        state: &mut FakeState,
        log: &Arc<Mutex<Vec<(String, String)>>>,
    ) -> std::io::Result<()> {
        let Some(request) = read_request(&mut stream) else {
            return Ok(());
        };
        log.lock()
            .unwrap()
            .push((format!("{} {}", request.path, request.action), request.body.clone()));
        let (status, reply) = if request.path == "/xml/device_description.xml" {
            (
                200,
                "<?xml version=\"1.0\"?><root><device><roomName>Kitchen &amp; Bar</roomName>\
                 <modelName>Sonos Arc</modelName></device></root>"
                    .to_string(),
            )
        } else if request.path == AV_PATH {
            match request.action.as_str() {
                "Play" => {
                    state.transport = "PLAYING".into();
                    (200, envelope("Play", AV_TRANSPORT, ""))
                }
                "Pause" => {
                    state.transport = "PAUSED_PLAYBACK".into();
                    (200, envelope("Pause", AV_TRANSPORT, ""))
                }
                "GetTransportInfo" => (
                    200,
                    envelope(
                        "GetTransportInfo",
                        AV_TRANSPORT,
                        &format!(
                            "<CurrentTransportState>{}</CurrentTransportState>",
                            state.transport
                        ),
                    ),
                ),
                _ => soap_fault(),
            }
        } else if request.path == RC_PATH {
            match request.action.as_str() {
                "GetVolume" => (
                    200,
                    envelope(
                        "GetVolume",
                        RENDERING_CONTROL,
                        &format!("<CurrentVolume>{}</CurrentVolume>", state.volume),
                    ),
                ),
                "SetVolume" => {
                    state.volume = tag(&request.body, "DesiredVolume")
                        .and_then(|value| value.parse().ok())
                        .unwrap_or(state.volume);
                    (200, envelope("SetVolume", RENDERING_CONTROL, ""))
                }
                "GetMute" => (
                    200,
                    envelope(
                        "GetMute",
                        RENDERING_CONTROL,
                        &format!("<CurrentMute>{}</CurrentMute>", u8::from(state.mute)),
                    ),
                ),
                "SetMute" => {
                    state.mute = tag(&request.body, "DesiredMute").as_deref() == Some("1");
                    (200, envelope("SetMute", RENDERING_CONTROL, ""))
                }
                _ => soap_fault(),
            }
        } else {
            soap_fault()
        };
        let head = if status == 200 {
            "HTTP/1.1 200 OK".to_string()
        } else {
            "HTTP/1.1 500 Internal Server Error".to_string()
        };
        let response = format!(
            "{head}\r\nContent-Type: text/xml; charset=\"utf-8\"\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}",
            reply.len()
        );
        stream.write_all(response.as_bytes())?;
        stream.flush()
    }

    fn soap_fault() -> (u16, String) {
        (
            500,
            "<?xml version=\"1.0\"?><s:Envelope xmlns:s=\"http://schemas.xmlsoap.org/soap/envelope/\">\
             <s:Body><s:Fault><detail><UPnPError><errorCode>401</errorCode>\
             <errorDescription>Invalid Action</errorDescription></UPnPError></detail></s:Fault></s:Body></s:Envelope>"
                .to_string(),
        )
    }

    fn connect_to(server: &FakeSonos) -> Sonos {
        Sonos::at(&format!("http://{}", server.addr)).unwrap()
    }

    #[test]
    fn reads_room_name_and_model_from_the_device_description() {
        let server = FakeSonos::spawn();
        let sonos = connect_to(&server);
        assert_eq!(sonos.room_name(), "Kitchen & Bar");
        assert_eq!(sonos.model(), "Sonos Arc");
        assert_eq!(sonos.device_name().as_deref(), Some("Kitchen & Bar"));
        assert_eq!(sonos.device_model().as_deref(), Some("Sonos Arc"));
    }

    #[test]
    fn remote_controls_play_pause_volume_and_mute() {
        let server = FakeSonos::spawn();
        let mut sonos = connect_to(&server);
        assert_eq!(sonos.transport_state().unwrap(), "PAUSED_PLAYBACK");

        sonos.press(Key::PlayPause).unwrap();
        assert_eq!(sonos.transport_state().unwrap(), "PLAYING");
        sonos.press(Key::PlayPause).unwrap();
        assert_eq!(sonos.transport_state().unwrap(), "PAUSED_PLAYBACK");

        assert_eq!(sonos.volume().unwrap(), 20);
        sonos.press(Key::VolumeUp).unwrap();
        assert_eq!(sonos.volume().unwrap(), 25);
        sonos.press(Key::VolumeDown).unwrap();
        assert_eq!(sonos.volume().unwrap(), 20);

        assert!(!sonos.muted().unwrap());
        sonos.press(Key::Mute).unwrap();
        assert!(sonos.muted().unwrap());
        sonos.press(Key::Mute).unwrap();
        assert!(!sonos.muted().unwrap());

        assert!(matches!(sonos.press(Key::Up), Err(Error::Unsupported(_))));
        assert!(matches!(sonos.type_text("hi"), Err(Error::Unsupported(_))));
        assert!(matches!(sonos.launch(App::Spotify), Err(Error::Unsupported(_))));

        let log = server.requests.lock().unwrap();
        assert!(log.iter().any(|(first, _)| first == &format!("{AV_PATH} Play")));
        assert!(log.iter().any(|(first, _)| first == &format!("{RC_PATH} SetVolume")));
        assert!(log
            .iter()
            .any(|(_, body)| body.contains("<DesiredVolume>25</DesiredVolume>")));
    }

    #[test]
    fn volume_is_clamped_and_soap_faults_are_reported() {
        let server = FakeSonos::spawn();
        let mut sonos = connect_to(&server);

        sonos.set_volume(98).unwrap();
        sonos.press(Key::VolumeUp).unwrap();
        assert_eq!(sonos.volume().unwrap(), 100);
        sonos.set_volume(-4).unwrap();
        assert_eq!(sonos.volume().unwrap(), 0);
        sonos.press(Key::VolumeDown).unwrap();
        assert_eq!(sonos.volume().unwrap(), 0);

        let error = sonos
            .soap(AV_PATH, AV_TRANSPORT, "Bogus", "<InstanceID>0</InstanceID>")
            .unwrap_err();
        let message = error.to_string();
        assert!(message.contains("HTTP 500"), "{message}");
        assert!(message.contains("UPnP error 401"), "{message}");
        assert!(message.contains("Invalid Action"), "{message}");
    }

    #[test]
    fn decodes_entities_and_rejects_bad_replies() {
        assert_eq!(tag("<roomName>A &amp; B</roomName>", "roomName").as_deref(), Some("A & B"));
        assert_eq!(tag("<CurrentVolume>12</CurrentVolume>", "CurrentVolume").as_deref(), Some("12"));
        assert_eq!(tag("<other>x</other>", "roomName"), None);
        assert_eq!(upnp_error("<errorCode>501</errorCode>"), ": UPnP error 501");
        assert_eq!(upnp_error("no fault here"), "");
    }
}
