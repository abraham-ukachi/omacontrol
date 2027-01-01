//! Yamaha MusicCast local control over the documented HTTP API on port `80`.
//!
//! Uses the Yamaha Extended Control API (`/YamahaExtendedControl/v1/`):
//! - `GET /system/getDeviceInfo` for the model name.
//! - `GET /system/getNetworkStatus` for the friendly name (`network_name`).
//! - `GET /main/getStatus` for power, volume, max volume and mute.
//! - `GET /main/setPower`, `/main/setVolume`, `/main/setMute` to change them.
//! - `GET /netusb/setPlayback` with `play_pause` to toggle playback.
//!
//! Status: implemented as **Beta / untested** (verified against a local fake HTTP server;
//! real-soundbar validation is still pending for issue #5).

use std::time::Duration;

use serde_json::Value;

use super::Remote;
use crate::{App, Error, Key, Result};

/// Default Yamaha MusicCast HTTP port.
pub const DEFAULT_PORT: u16 = 80;
const DEFAULT_TIMEOUT: Duration = Duration::from_secs(3);
/// How much one volume key press changes the volume.
const VOLUME_STEP: i64 = 5;
const API: &str = "/YamahaExtendedControl/v1";

/// A live Yamaha MusicCast soundbar or speaker session.
pub struct MusicCast {
    base: String,
    agent: ureq::Agent,
    name: String,
    model: String,
}

impl MusicCast {
    /// Connects to a MusicCast device at `host` (port `80`) and reads its model and name.
    pub fn connect(host: &str) -> Result<MusicCast> {
        Self::at(&format!("http://{host}:{DEFAULT_PORT}"))
    }

    /// Connects to an explicit base URL (used by tests against a local fake server).
    fn at(base: &str) -> Result<MusicCast> {
        let agent = ureq::AgentBuilder::new().timeout(DEFAULT_TIMEOUT).build();
        let musiccast = MusicCast {
            base: base.trim_end_matches('/').to_string(),
            agent,
            name: String::new(),
            model: String::new(),
        };
        let info = musiccast.get("system/getDeviceInfo")?;
        let model = string_field(&info, "model_name").unwrap_or_default();
        // Some older devices do not answer getNetworkStatus: the name is then left empty.
        let name = musiccast
            .get("system/getNetworkStatus")
            .ok()
            .and_then(|status| string_field(&status, "network_name"))
            .unwrap_or_default();
        Ok(MusicCast { name, model, ..musiccast })
    }

    /// Sends one API `GET` request and returns the JSON reply, when `response_code` is `0`.
    fn get(&self, path: &str) -> Result<Value> {
        let action = path.rsplit('/').next().unwrap_or(path).split('?').next().unwrap_or(path);
        let url = format!("{}{API}/{path}", self.base);
        let text = match self.agent.get(&url).call() {
            Ok(response) => response.into_string()?,
            Err(ureq::Error::Status(code, response)) => {
                let detail = response.into_string().unwrap_or_default();
                return Err(Error::Protocol(format!(
                    "MusicCast {action} failed (HTTP {code}){}",
                    detail_suffix(&detail)
                )));
            }
            Err(error) => return Err(error.into()),
        };
        let value: Value = serde_json::from_str(&text)?;
        match value.get("response_code").and_then(Value::as_i64) {
            Some(0) => Ok(value),
            Some(code) => Err(Error::Protocol(format!(
                "MusicCast {action} failed (response code {code})"
            ))),
            None => Err(Error::Protocol(format!(
                "MusicCast {action}: no response_code in reply"
            ))),
        }
    }

    /// Sends one API command and ignores its reply body.
    fn command(&self, path: &str) -> Result<()> {
        self.get(path).map(|_| ())
    }

    /// The main zone status (`power`, `volume`, `mute`, `max_volume`, `input`…).
    fn status(&self) -> Result<Value> {
        self.get("main/getStatus")
    }

    /// The friendly name the device was given in the MusicCast app.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The device model (`YAS-209`, `RX-V479`…), when the device reports one.
    pub fn model(&self) -> &str {
        &self.model
    }

    /// Whether the main zone is powered on.
    pub fn power_on(&self) -> Result<bool> {
        match self.status()?.get("power").and_then(Value::as_str) {
            Some("on") => Ok(true),
            Some("standby") => Ok(false),
            other => Err(Error::Protocol(format!(
                "MusicCast: unexpected power state {other:?}"
            ))),
        }
    }

    /// Switches the main zone on or to standby.
    pub fn set_power(&self, on: bool) -> Result<()> {
        self.command(&format!("main/setPower?power={}", if on { "on" } else { "standby" }))
    }

    /// The current main zone volume.
    pub fn volume(&self) -> Result<i64> {
        int_field(&self.status()?, "volume", "MusicCast: no volume in reply")
    }

    /// The highest volume the device accepts.
    pub fn max_volume(&self) -> Result<i64> {
        int_field(&self.status()?, "max_volume", "MusicCast: no max_volume in reply")
    }

    /// Sets the main zone volume; values outside `0..=max_volume` are clamped.
    pub fn set_volume(&self, volume: i64) -> Result<()> {
        let volume = volume.clamp(0, self.max_volume()?);
        self.command(&format!("main/setVolume?volume={volume}"))
    }

    /// Whether the main zone is muted.
    pub fn muted(&self) -> Result<bool> {
        match self.status()?.get("mute").and_then(Value::as_bool) {
            Some(mute) => Ok(mute),
            None => Err(Error::Protocol("MusicCast: no mute in reply".into())),
        }
    }

    /// Mutes or unmutes the main zone.
    pub fn set_muted(&self, mute: bool) -> Result<()> {
        self.command(&format!("main/setMute?enable={mute}"))
    }

    /// The Net/USB playback state (`play`, `pause`, `stop`…).
    pub fn playback_state(&self) -> Result<String> {
        let info = self.get("netusb/getPlayInfo")?;
        string_field(&info, "playback")
            .ok_or_else(|| Error::Protocol("MusicCast: no playback state in reply".into()))
    }
}

impl Remote for MusicCast {
    fn press(&mut self, key: Key) -> Result<()> {
        match key {
            Key::Power => self.set_power(!self.power_on()?),
            Key::PlayPause => self.command("netusb/setPlayback?playback=play_pause"),
            Key::Mute => self.set_muted(!self.muted()?),
            Key::VolumeUp => self.set_volume(self.volume()? + VOLUME_STEP),
            Key::VolumeDown => self.set_volume(self.volume()? - VOLUME_STEP),
            other => Err(Error::Unsupported(format!("{other:?} on MusicCast speaker"))),
        }
    }

    fn type_text(&mut self, _text: &str) -> Result<()> {
        Err(Error::Unsupported("text input on MusicCast speaker".into()))
    }

    fn launch(&mut self, app: App) -> Result<()> {
        Err(Error::Unsupported(format!(
            "{} on MusicCast speaker",
            app.label()
        )))
    }

    fn device_name(&self) -> Option<String> {
        (!self.name.is_empty()).then(|| self.name.clone())
    }

    fn device_model(&self) -> Option<String> {
        (!self.model.is_empty() && !self.model.eq_ignore_ascii_case("unknown"))
            .then(|| self.model.clone())
    }
}

fn string_field(value: &Value, key: &str) -> Option<String> {
    value.get(key).and_then(Value::as_str).map(str::to_string)
}

fn int_field(value: &Value, key: &str, missing: &str) -> Result<i64> {
    value
        .get(key)
        .and_then(Value::as_i64)
        .ok_or_else(|| Error::Protocol(missing.into()))
}

/// The trimmed HTTP error body, as a suffix for an error message.
fn detail_suffix(body: &str) -> String {
    let detail = body.trim();
    if detail.is_empty() {
        String::new()
    } else {
        format!(": {detail}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Write};
    use std::net::{TcpListener, TcpStream};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};
    use std::thread;

    struct FakeState {
        power: String,
        volume: i64,
        max_volume: i64,
        mute: bool,
        playback: String,
    }

    struct FakeMusicCast {
        addr: String,
        requests: Arc<Mutex<Vec<String>>>,
        stop: Arc<AtomicBool>,
        handle: Option<thread::JoinHandle<()>>,
    }

    impl FakeMusicCast {
        fn spawn() -> FakeMusicCast {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            listener.set_nonblocking(true).unwrap();
            let addr = listener.local_addr().unwrap().to_string();
            let requests = Arc::new(Mutex::new(Vec::new()));
            let log = requests.clone();
            let stop = Arc::new(AtomicBool::new(false));
            let stop_flag = stop.clone();
            let handle = thread::spawn(move || {
                let mut state = FakeState {
                    power: "on".into(),
                    volume: 20,
                    max_volume: 60,
                    mute: false,
                    playback: "pause".into(),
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
            FakeMusicCast {
                addr,
                requests,
                stop,
                handle: Some(handle),
            }
        }
    }

    impl Drop for FakeMusicCast {
        fn drop(&mut self) {
            self.stop.store(true, Ordering::SeqCst);
            if let Some(handle) = self.handle.take() {
                let _ = handle.join();
            }
        }
    }

    fn read_path(stream: &mut TcpStream) -> Option<String> {
        stream.set_read_timeout(Some(Duration::from_secs(2))).ok()?;
        let mut reader = BufReader::new(stream.try_clone().ok()?);
        let mut request_line = String::new();
        reader.read_line(&mut request_line).ok()?;
        let path = request_line.split_whitespace().nth(1)?.to_string();
        loop {
            let mut line = String::new();
            if reader.read_line(&mut line).ok()? == 0 {
                break;
            }
            if line.trim_end_matches(['\r', '\n']).is_empty() {
                break;
            }
        }
        Some(path)
    }

    fn query_value<'a>(query: &'a str, name: &str) -> Option<&'a str> {
        query
            .split('&')
            .filter_map(|pair| pair.split_once('='))
            .find(|(key, _)| *key == name)
            .map(|(_, value)| value)
    }

    fn handle_request(
        mut stream: TcpStream,
        state: &mut FakeState,
        log: &Arc<Mutex<Vec<String>>>,
    ) -> std::io::Result<()> {
        let Some(request) = read_path(&mut stream) else {
            return Ok(());
        };
        log.lock().unwrap().push(request.clone());
        let (path, query) = request.split_once('?').unwrap_or((&request, ""));
        let route = path.strip_prefix("/YamahaExtendedControl/v1/").unwrap_or(path);
        let (status, reply) = if route.ends_with("httpfail") {
            (404, "not found".to_string())
        } else {
            let reply = match route {
                "system/getDeviceInfo" => {
                    r#"{"response_code":0,"model_name":"YAS-209","device_id":"0123456789AB"}"#.to_string()
                }
                "system/getNetworkStatus" => {
                    r#"{"response_code":0,"network_name":"Living Room","connection":"wired_lan"}"#.to_string()
                }
                "main/getStatus" => format!(
                    r#"{{"response_code":0,"power":"{}","volume":{},"mute":{},"max_volume":{},"input":"tv"}}"#,
                    state.power, state.volume, state.mute, state.max_volume
                ),
                "main/setPower" => {
                    match query_value(query, "power") {
                        Some("toggle") => {
                            state.power = if state.power == "on" { "standby" } else { "on" }.into();
                        }
                        Some(power) => state.power = power.into(),
                        None => {}
                    }
                    r#"{"response_code":0}"#.to_string()
                }
                "main/setVolume" => {
                    if let Some(volume) = query_value(query, "volume").and_then(|v| v.parse::<i64>().ok()) {
                        state.volume = volume.clamp(0, state.max_volume);
                    }
                    r#"{"response_code":0}"#.to_string()
                }
                "main/setMute" => {
                    state.mute = query_value(query, "enable") == Some("true");
                    r#"{"response_code":0}"#.to_string()
                }
                "netusb/setPlayback" => {
                    match query_value(query, "playback") {
                        Some("play_pause") => {
                            state.playback = if state.playback == "play" { "pause" } else { "play" }.into();
                        }
                        Some(playback) => state.playback = playback.into(),
                        None => {}
                    }
                    r#"{"response_code":0}"#.to_string()
                }
                "netusb/getPlayInfo" => {
                    format!(r#"{{"response_code":0,"playback":"{}"}}"#, state.playback)
                }
                _ => r#"{"response_code":6}"#.to_string(),
            };
            (200, reply)
        };
        let head = match status {
            200 => "HTTP/1.1 200 OK".to_string(),
            404 => "HTTP/1.1 404 Not Found".to_string(),
            _ => format!("HTTP/1.1 {status} Error"),
        };
        let response = format!(
            "{head}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}",
            reply.len()
        );
        stream.write_all(response.as_bytes())?;
        stream.flush()
    }

    fn connect_to(server: &FakeMusicCast) -> MusicCast {
        MusicCast::at(&format!("http://{}", server.addr)).unwrap()
    }

    #[test]
    fn reads_name_and_model_from_the_device() {
        let server = FakeMusicCast::spawn();
        let musiccast = connect_to(&server);
        assert_eq!(musiccast.name(), "Living Room");
        assert_eq!(musiccast.model(), "YAS-209");
        assert_eq!(musiccast.device_name().as_deref(), Some("Living Room"));
        assert_eq!(musiccast.device_model().as_deref(), Some("YAS-209"));
    }

    #[test]
    fn remote_controls_power_play_pause_volume_and_mute() {
        let server = FakeMusicCast::spawn();
        let mut musiccast = connect_to(&server);
        assert!(musiccast.power_on().unwrap());
        assert_eq!(musiccast.playback_state().unwrap(), "pause");

        musiccast.press(Key::Power).unwrap();
        assert!(!musiccast.power_on().unwrap());
        musiccast.press(Key::Power).unwrap();
        assert!(musiccast.power_on().unwrap());

        musiccast.press(Key::PlayPause).unwrap();
        assert_eq!(musiccast.playback_state().unwrap(), "play");
        musiccast.press(Key::PlayPause).unwrap();
        assert_eq!(musiccast.playback_state().unwrap(), "pause");

        assert_eq!(musiccast.volume().unwrap(), 20);
        musiccast.press(Key::VolumeUp).unwrap();
        assert_eq!(musiccast.volume().unwrap(), 25);
        musiccast.press(Key::VolumeDown).unwrap();
        assert_eq!(musiccast.volume().unwrap(), 20);

        assert!(!musiccast.muted().unwrap());
        musiccast.press(Key::Mute).unwrap();
        assert!(musiccast.muted().unwrap());
        musiccast.press(Key::Mute).unwrap();
        assert!(!musiccast.muted().unwrap());

        assert!(matches!(musiccast.press(Key::Up), Err(Error::Unsupported(_))));
        assert!(matches!(musiccast.type_text("hi"), Err(Error::Unsupported(_))));
        assert!(matches!(musiccast.launch(App::Spotify), Err(Error::Unsupported(_))));

        let log = server.requests.lock().unwrap();
        assert!(log.iter().any(|r| r == "/YamahaExtendedControl/v1/main/setPower?power=standby"));
        assert!(log.iter().any(|r| r == "/YamahaExtendedControl/v1/main/setVolume?volume=25"));
        assert!(log.iter().any(|r| r == "/YamahaExtendedControl/v1/netusb/setPlayback?playback=play_pause"));
    }

    #[test]
    fn volume_is_clamped_and_errors_are_reported() {
        let server = FakeMusicCast::spawn();
        let mut musiccast = connect_to(&server);

        assert_eq!(musiccast.max_volume().unwrap(), 60);
        musiccast.set_volume(58).unwrap();
        musiccast.press(Key::VolumeUp).unwrap();
        assert_eq!(musiccast.volume().unwrap(), 60);
        musiccast.set_volume(-4).unwrap();
        assert_eq!(musiccast.volume().unwrap(), 0);
        musiccast.press(Key::VolumeDown).unwrap();
        assert_eq!(musiccast.volume().unwrap(), 0);

        let error = musiccast.get("main/bogus").unwrap_err();
        let message = error.to_string();
        assert!(message.contains("bogus"), "{message}");
        assert!(message.contains("response code 6"), "{message}");

        let error = musiccast.get("main/httpfail").unwrap_err();
        let message = error.to_string();
        assert!(message.contains("HTTP 404"), "{message}");
        assert!(message.contains("not found"), "{message}");
    }

    #[test]
    fn rejects_unknown_model_and_bad_json() {
        assert_eq!(detail_suffix(" not found \n"), ": not found");
        assert_eq!(detail_suffix("  "), "");
        let value: Value = serde_json::from_str(r#"{"power":"on","volume":12}"#).unwrap();
        assert_eq!(int_field(&value, "volume", "missing").unwrap(), 12);
        assert!(int_field(&value, "max_volume", "MusicCast: no max_volume in reply")
            .unwrap_err()
            .to_string()
            .contains("no max_volume"));
        assert_eq!(string_field(&value, "power").as_deref(), Some("on"));
    }
}
