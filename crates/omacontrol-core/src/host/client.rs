use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

use rustls::pki_types::ServerName;
use rustls::{ClientConnection, StreamOwned};
use serde::Deserialize;

use crate::host::{
    pairing_client_config, read_json, session_client_config, write_json, AudioStarted,
    HostAnnouncement, HostCommand, HostEvent, HostIdentity, MonitorInfo, PairAccept, PairRequest,
    Liveness, SessionHello, SessionWelcome, CLOSED_DISCONNECTED, CLOSED_REVOKED, NOT_PAIRED,
};
use crate::{Error, Result};

#[derive(Debug, Deserialize)]
struct PairResponse {
    ok: bool,
    #[serde(default)]
    error: String,
    #[serde(default)]
    pair: Option<PairAccept>,
}

pub fn pair_host(
    host: &HostAnnouncement,
    device_name: &str,
    identity: &HostIdentity,
) -> Result<PairAccept> {
    let stream = connect(&host.host, host.port)?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(120)));
    let config = pairing_client_config()?;
    let server_name = ServerName::try_from("omacontrol-host")
        .map_err(|e| Error::Protocol(format!("host TLS name: {e}")))?;
    let connection =
        ClientConnection::new(config, server_name).map_err(|e| Error::Protocol(e.to_string()))?;
    let mut stream = StreamOwned::new(connection, stream);
    write_json(
        &mut stream,
        &PairRequest {
            device_name: device_name.to_string(),
            device_id: identity.id.clone(),
            client_cert_pem: identity.cert_pem.clone(),
        },
    )?;
    let response: PairResponse = read_json(&mut stream)?;
    if !response.ok {
        return Err(Error::Protocol(if response.error.is_empty() {
            "host pairing denied".into()
        } else {
            response.error
        }));
    }
    response
        .pair
        .ok_or_else(|| Error::Protocol("host pairing returned no acceptance".into()))
}

pub struct HostSession {
    stream: StreamOwned<ClientConnection, TcpStream>,
    pub welcome: SessionWelcome,
}

/// One audio stream from the host, on its own connection so the control session
/// keeps its one-command-one-reply shape. `next_chunk` blocks until the next PCM
/// chunk arrives; dropping the stream tells the host to stop.
pub struct AudioStream {
    stream: StreamOwned<ClientConnection, TcpStream>,
    /// The rate and channel count the host actually captured with.
    pub started: AudioStarted,
}

/// How long the commands that run a tool on the host (`hyprctl`, `brightnessctl`) may
/// take to answer.
const TOOL_REPLY_WITHIN: Duration = Duration::from_secs(3);

impl HostSession {
    /// Sets how long a reply may take (and a write may block) before the call fails
    /// with a timeout, which the session thread treats as a lost link.
    pub fn reply_within(&mut self, timeout: Duration) {
        let _ = self.stream.sock.set_read_timeout(Some(timeout));
        let _ = self.stream.sock.set_write_timeout(Some(timeout));
    }

    /// One command whose reply may take up to `timeout` (a tool runs on the host, or a
    /// long text is typed); the usual reply time applies again afterwards.
    fn ask_within(&mut self, command: HostCommand, timeout: Duration) -> Result<HostEvent> {
        self.reply_within(timeout);
        let reply = self.ask(command);
        self.reply_within(Liveness::REPLY_WITHIN);
        reply
    }

    pub fn ping(&mut self) -> Result<()> {
        write_json(&mut self.stream, &HostCommand::Ping)?;
        match read_json(&mut self.stream)? {
            HostEvent::Pong => Ok(()),
            HostEvent::Error { message } => Err(Error::Protocol(message)),
            HostEvent::Closed { reason } => {
                Err(Error::Protocol(format!("session closed: {reason}")))
            }
            _ => Err(Error::Protocol("unexpected host reply".into())),
        }
    }

    pub fn close(mut self) -> Result<()> {
        write_json(&mut self.stream, &HostCommand::Close)?;
        match read_json(&mut self.stream)? {
            HostEvent::Closed { .. } => Ok(()),
            HostEvent::Pong => Err(Error::Protocol("unexpected Pong while closing".into())),
            HostEvent::Error { message } => Err(Error::Protocol(message)),
            _ => Err(Error::Protocol("unexpected host reply".into())),
        }
    }

    /// One command, one reply. An `Error` or `Closed` reply becomes an `Err` here.
    fn ask(&mut self, command: HostCommand) -> Result<HostEvent> {
        write_json(&mut self.stream, &command)?;
        match read_json(&mut self.stream)? {
            HostEvent::Error { message } => Err(Error::Protocol(message)),
            HostEvent::Closed { reason } => {
                Err(Error::Protocol(format!("session closed: {reason}")))
            }
            event => Ok(event),
        }
    }

    fn unexpected() -> Error {
        Error::Protocol("unexpected host reply".into())
    }

    /// Move the pointer by a relative offset, as a trackpad does.
    pub fn pointer_move(&mut self, dx: i32, dy: i32) -> Result<()> {
        match self.ask(HostCommand::PointerMove { dx, dy })? {
            HostEvent::PointerMoved => Ok(()),
            _ => Err(Self::unexpected()),
        }
    }

    /// Move the pointer to an absolute position in the focused output's layout.
    pub fn pointer_to(&mut self, x: i32, y: i32) -> Result<()> {
        match self.ask(HostCommand::PointerTo { x, y })? {
            HostEvent::PointerMoved => Ok(()),
            _ => Err(Self::unexpected()),
        }
    }

    /// Scroll by whole wheel ticks: positive `dy` scrolls down, positive `dx` right.
    pub fn pointer_scroll(&mut self, dx: i32, dy: i32) -> Result<()> {
        match self.ask(HostCommand::PointerScroll { dx, dy })? {
            HostEvent::PointerMoved => Ok(()),
            _ => Err(Self::unexpected()),
        }
    }

    /// Press or release a mouse button: `left`, `right` or `middle`.
    pub fn pointer_button(&mut self, button: &str, down: bool) -> Result<()> {
        match self.ask(HostCommand::PointerButton {
            button: button.into(),
            down,
        })? {
            HostEvent::PointerMoved => Ok(()),
            _ => Err(Self::unexpected()),
        }
    }

    /// Press or release a key by name ("a", "F5", "page_up").
    pub fn key(&mut self, key: &str, down: bool) -> Result<()> {
        match self.ask(HostCommand::Key {
            key: key.into(),
            down,
        })? {
            HostEvent::KeySent => Ok(()),
            _ => Err(Self::unexpected()),
        }
    }

    /// Type a string as if on the host's keyboard.
    pub fn text(&mut self, text: &str) -> Result<()> {
        // ydotool types a few characters per frame: give a long text its time.
        let typing = Duration::from_millis(30).saturating_mul(text.chars().count() as u32);
        let within = (Liveness::REPLY_WITHIN + typing).min(Duration::from_secs(60));
        match self.ask_within(HostCommand::Text { text: text.into() }, within)? {
            HostEvent::TextSent => Ok(()),
            _ => Err(Self::unexpected()),
        }
    }

    /// The host's monitors and, when it has one, its backlight level.
    pub fn displays(&mut self) -> Result<(Vec<MonitorInfo>, Option<u8>)> {
        match self.ask_within(HostCommand::DisplayList, TOOL_REPLY_WITHIN)? {
            HostEvent::Displays {
                monitors,
                brightness,
            } => Ok((monitors, brightness)),
            _ => Err(Self::unexpected()),
        }
    }

    /// Set the internal backlight, 0-100. Returns the host's confirmation message.
    pub fn set_brightness(&mut self, percent: u8) -> Result<String> {
        match self.ask_within(HostCommand::DisplayBrightness { percent }, TOOL_REPLY_WITHIN)? {
            HostEvent::DisplaySet { ok, message } if ok => Ok(message),
            HostEvent::DisplaySet { message, .. } => Err(Error::Protocol(message)),
            _ => Err(Self::unexpected()),
        }
    }

    pub fn focus_display(&mut self, name: &str) -> Result<String> {
        match self.ask_within(HostCommand::DisplayFocus { name: name.into() }, TOOL_REPLY_WITHIN)? {
            HostEvent::DisplaySet { ok, message } if ok => Ok(message),
            HostEvent::DisplaySet { message, .. } => Err(Error::Protocol(message)),
            _ => Err(Self::unexpected()),
        }
    }

    /// The backlight on its own, when the host has one. Hosts that can't answer it
    /// (`capabilities.brightness` false) get the monitor list's level instead.
    pub fn brightness(&mut self) -> Result<Option<u8>> {
        if !self.welcome.capabilities.brightness {
            return self.displays().map(|(_, level)| level);
        }
        match self.ask_within(HostCommand::BrightnessGet, TOOL_REPLY_WITHIN)? {
            HostEvent::Brightness { percent } => Ok(percent),
            _ => Err(Self::unexpected()),
        }
    }

    /// One still frame of the host's desktop, JPEG bytes as base64. The app reads
    /// frames from a [`FrameFeed`] instead, so input never waits behind a capture.
    pub fn capture(&mut self, monitor: Option<&str>) -> Result<HostEvent> {
        match self.ask_within(
            HostCommand::ScreenCapture {
                monitor: monitor.map(Into::into),
            },
            FRAME_WITHIN,
        )? {
            event @ HostEvent::ScreenFrame { .. } => Ok(event),
            _ => Err(Self::unexpected()),
        }
    }
}

/// Sends the session hello. In TLS 1.3 the host judges the phone's certificate only
/// after the phone's side of the handshake is done, so a refused phone can fail here with
/// a broken pipe while the host's alert waits unread: read it, so the refusal is not
/// mistaken for a network problem.
fn send_hello(stream: &mut StreamOwned<ClientConnection, TcpStream>, device_id: &str) -> Result<()> {
    let sent = write_json(
        &mut *stream,
        &SessionHello {
            device_id: device_id.to_string(),
            protocol: 1,
        },
    );
    if let Err(Error::Io(_)) = &sent {
        if let Err(alert) = read_json::<_, HostEvent>(&mut *stream) {
            if host_refused(&alert) {
                return Err(alert);
            }
        }
    }
    sent
}

/// The host's answer to the hello: its welcome, or the error it refused the session with
/// (a refused phone reads [`NOT_PAIRED`] here rather than a puzzling JSON error).
fn read_welcome(stream: &mut StreamOwned<ClientConnection, TcpStream>) -> Result<SessionWelcome> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Answer {
        Welcome(SessionWelcome),
        Event(HostEvent),
    }
    match read_json(stream)? {
        Answer::Welcome(welcome) => Ok(welcome),
        Answer::Event(HostEvent::Error { message }) => Err(Error::Protocol(message)),
        Answer::Event(HostEvent::Closed { reason }) => {
            Err(Error::Protocol(format!("session closed: {reason}")))
        }
        Answer::Event(_) => Err(Error::Protocol("unexpected host reply to hello".into())),
    }
}

pub fn open_host_session(
    host: &HostAnnouncement,
    identity: &HostIdentity,
    host_cert_pem: &str,
    device_id: &str,
) -> Result<HostSession> {
    open_host_session_within(host, identity, host_cert_pem, device_id, CONNECT_TIMEOUT)
}

/// [`open_host_session`] with its own connect timeout: a lost session redials with a
/// short one so the session thread never sits five seconds on a dead network. The
/// session answers within [`Liveness::REPLY_WITHIN`] (pings, input) or a little longer
/// for the commands that run a tool on the host; a slower reply counts as a lost link.
pub fn open_host_session_within(
    host: &HostAnnouncement,
    identity: &HostIdentity,
    host_cert_pem: &str,
    device_id: &str,
    connect_timeout: Duration,
) -> Result<HostSession> {
    let (stream, welcome) = dial(host, identity, host_cert_pem, device_id, connect_timeout)?;
    let mut session = HostSession { stream, welcome };
    session.reply_within(Liveness::REPLY_WITHIN);
    Ok(session)
}

/// A mutual-TLS session connection, hello sent and welcome read.
fn dial(
    host: &HostAnnouncement,
    identity: &HostIdentity,
    host_cert_pem: &str,
    device_id: &str,
    connect_timeout: Duration,
) -> Result<(StreamOwned<ClientConnection, TcpStream>, SessionWelcome)> {
    let stream = connect_within(&host.host, host.session_port, connect_timeout)?;
    let config = session_client_config(identity, host_cert_pem)?;
    let server_name = ServerName::try_from("omacontrol-host")
        .map_err(|e| Error::Protocol(format!("host TLS name: {e}")))?;
    let connection =
        ClientConnection::new(config, server_name).map_err(|e| Error::Protocol(e.to_string()))?;
    let mut stream = StreamOwned::new(connection, stream);
    send_hello(&mut stream, device_id)?;
    let welcome = read_welcome(&mut stream)?;
    Ok((stream, welcome))
}

/// One frame of the host's desktop as it came off the wire.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    /// JPEG bytes as base64.
    pub image: String,
    pub width: u32,
    pub height: u32,
    /// The captured monitor's pointer size (logical pixels); `0` from older hosts.
    pub source_width: u32,
    pub source_height: u32,
}

/// The desktop's frames on a connection of their own, so a capture (a `grim` run on
/// the host, a JPEG on the wire) never holds up a click or a key on the control
/// session. A host with `capabilities.frame_stream` pushes frames by itself at the pace
/// asked for and skips the ones the phone can't take yet; an older host is asked for
/// each frame on this connection instead.
pub struct FrameFeed {
    stream: StreamOwned<ClientConnection, TcpStream>,
    streaming: bool,
}

/// How long a frame may take before the feed counts as broken.
const FRAME_WITHIN: Duration = Duration::from_secs(3);

/// Opens the frame connection and, on a host that can, starts its stream at `fps`.
pub fn open_frame_feed(
    host: &HostAnnouncement,
    identity: &HostIdentity,
    host_cert_pem: &str,
    device_id: &str,
    fps: u8,
    connect_timeout: Duration,
) -> Result<FrameFeed> {
    let (mut stream, welcome) = dial(host, identity, host_cert_pem, device_id, connect_timeout)?;
    let _ = stream.sock.set_read_timeout(Some(FRAME_WITHIN));
    let _ = stream.sock.set_write_timeout(Some(FRAME_WITHIN));
    let streaming = welcome.capabilities.frame_stream;
    if streaming {
        write_json(
            &mut stream,
            &HostCommand::ScreenStream {
                monitor: None,
                fps: fps.max(1),
            },
        )?;
    }
    Ok(FrameFeed { stream, streaming })
}

impl FrameFeed {
    /// Whether the host pushes the frames (`false`: each one is asked for).
    pub fn streaming(&self) -> bool {
        self.streaming
    }

    /// The next frame: the newest one the host pushed, or one asked for now.
    pub fn next_frame(&mut self) -> Result<Frame> {
        if !self.streaming {
            write_json(&mut self.stream, &HostCommand::ScreenCapture { monitor: None })?;
        }
        match read_json(&mut self.stream)? {
            HostEvent::ScreenFrame {
                image,
                width,
                height,
                source_width,
                source_height,
            } => Ok(Frame {
                image,
                width,
                height,
                source_width,
                source_height,
            }),
            HostEvent::Error { message } => Err(Error::Protocol(message)),
            HostEvent::Closed { reason } => {
                Err(Error::Protocol(format!("session closed: {reason}")))
            }
            _ => Err(Error::Protocol("unexpected host event on the frame feed".into())),
        }
    }
}

impl Drop for FrameFeed {
    fn drop(&mut self) {
        let _ = self.stream.sock.shutdown(std::net::Shutdown::Both);
    }
}

/// Opens a dedicated audio connection and starts the host's audio stream. The
/// host answers with the rate and channel count it captured at; the chunks then
/// flow through [`AudioStream::next_chunk`].
pub fn open_audio_stream(
    host: &HostAnnouncement,
    identity: &HostIdentity,
    host_cert_pem: &str,
    device_id: &str,
) -> Result<AudioStream> {
    let (mut stream, _welcome) = dial(host, identity, host_cert_pem, device_id, CONNECT_TIMEOUT)?;
    write_json(
        &mut stream,
        &HostCommand::AudioStart {
            sample_rate: 48_000,
            channels: 2,
        },
    )?;
    let started = match read_json(&mut stream)? {
        HostEvent::AudioStarted {
            sample_rate,
            channels,
        } => AudioStarted {
            sample_rate,
            channels,
        },
        HostEvent::Error { message } => return Err(Error::Protocol(message)),
        HostEvent::Closed { reason } => {
            return Err(Error::Protocol(format!("session closed: {reason}")))
        }
        _ => return Err(Error::Protocol("unexpected host reply to audio start".into())),
    };
    Ok(AudioStream { stream, started })
}

impl AudioStream {
    /// The next PCM chunk (little-endian s16, interleaved), blocking until it arrives.
    pub fn next_chunk(&mut self) -> Result<Vec<u8>> {
        use base64::Engine;
        match read_json(&mut self.stream)? {
            HostEvent::AudioChunk { data } => base64::engine::general_purpose::STANDARD
                .decode(data)
                .map_err(|e| Error::Protocol(format!("audio chunk: {e}"))),
            HostEvent::Error { message } => Err(Error::Protocol(message)),
            HostEvent::Closed { reason } => {
                Err(Error::Protocol(format!("session closed: {reason}")))
            }
            _ => Err(Error::Protocol("unexpected host event on audio stream".into())),
        }
    }
}

impl Drop for AudioStream {
    fn drop(&mut self) {
        use std::net::Shutdown;
        let _ = self
            .stream
            .get_ref()
            .shutdown(Shutdown::Both);
    }
}

/// The phone's microphone on the host, on its own connection: `send_chunk` feeds
/// the host's virtual mic source; `stop` ends the stream and removes the source.
pub struct MicStream {
    stream: StreamOwned<ClientConnection, TcpStream>,
}

/// Opens a dedicated microphone connection: the host creates its virtual mic
/// source (named `omacontrol_mic`) and answers `AudioInputStarted`.
pub fn open_mic_stream(
    host: &HostAnnouncement,
    identity: &HostIdentity,
    host_cert_pem: &str,
    device_id: &str,
    sample_rate: u32,
    channels: u16,
) -> Result<MicStream> {
    let (mut stream, _welcome) = dial(host, identity, host_cert_pem, device_id, CONNECT_TIMEOUT)?;
    write_json(
        &mut stream,
        &HostCommand::AudioInputStart {
            sample_rate,
            channels,
        },
    )?;
    match read_json(&mut stream)? {
        HostEvent::AudioInputStarted => Ok(MicStream { stream }),
        HostEvent::Error { message } => Err(Error::Protocol(message)),
        HostEvent::Closed { reason } => {
            Err(Error::Protocol(format!("session closed: {reason}")))
        }
        _ => Err(Error::Protocol("unexpected host reply to mic start".into())),
    }
}

impl MicStream {
    /// Sends one PCM chunk (little-endian s16, interleaved) to the host's source.
    /// No reply comes per chunk; the host writes them straight into the source.
    pub fn send_chunk(&mut self, pcm: &[u8]) -> Result<()> {
        use base64::Engine;
        let data = base64::engine::general_purpose::STANDARD.encode(pcm);
        write_json(&mut self.stream, &HostCommand::AudioInputChunk { data })
    }

    /// Ends the stream properly: the host removes the virtual source and answers
    /// `AudioInputStopped`.
    pub fn stop(mut self) {
        if write_json(&mut self.stream, &HostCommand::AudioInputStop).is_ok() {
            let _: std::result::Result<HostEvent, _> = read_json(&mut self.stream);
        }
    }
}

impl Drop for MicStream {
    fn drop(&mut self) {
        use std::net::Shutdown;
        let _ = self
            .stream
            .get_ref()
            .shutdown(Shutdown::Both);
    }
}

/// Whether the host refused this phone: it revoked the pairing (a `Closed` "revoked" on a
/// live connection), answered "not paired", or turned the phone's certificate down in the
/// TLS handshake. Only then may the phone forget the pairing; a timeout, a reset or an
/// unreachable host is a network problem and keeps it.
pub fn host_refused(error: &Error) -> bool {
    match error {
        Error::Protocol(message) => {
            message == NOT_PAIRED || message == &format!("session closed: {CLOSED_REVOKED}")
        }
        Error::Io(io) => io
            .get_ref()
            .and_then(|inner| inner.downcast_ref::<rustls::Error>())
            .is_some_and(|tls| {
                use rustls::AlertDescription as A;
                matches!(
                    tls,
                    rustls::Error::AlertReceived(
                        A::BadCertificate
                            | A::UnknownCA
                            | A::CertificateUnknown
                            | A::CertificateRevoked
                            | A::CertificateRequired
                            | A::AccessDenied
                    )
                )
            }),
        _ => false,
    }
}

/// Whether the host ended this session on purpose while keeping the pairing.
pub fn host_ended_session(error: &Error) -> bool {
    matches!(error, Error::Protocol(message) if message == &format!("session closed: {CLOSED_DISCONNECTED}"))
}

/// The connect timeout for a fresh session and the audio and mic connections.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);

fn connect(host: &str, port: u16) -> Result<TcpStream> {
    connect_within(host, port, CONNECT_TIMEOUT)
}

fn connect_within(host: &str, port: u16, timeout: Duration) -> Result<TcpStream> {
    let addresses = (host, port)
        .to_socket_addrs()
        .map_err(|e| Error::Protocol(format!("host address: {e}")))?;
    let mut last = None;
    for address in addresses {
        match TcpStream::connect_timeout(&address, timeout) {
            Ok(stream) => {
                stream.set_read_timeout(Some(Duration::from_secs(30))).ok();
                stream.set_write_timeout(Some(Duration::from_secs(30))).ok();
                return Ok(stream);
            }
            Err(error) => last = Some(error),
        }
    }
    Err(Error::Protocol(format!(
        "host connection failed: {}. Allow TCP {port} through the host firewall, and keep both devices on the same LAN.",
        last.map(|error| error.to_string())
            .unwrap_or_else(|| "no address resolved".into())
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_refusal_counts_as_refused() {
        assert!(host_refused(&Error::Protocol(NOT_PAIRED.into())));
        assert!(host_refused(&Error::Protocol(format!("session closed: {CLOSED_REVOKED}"))));
        let alert = std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            rustls::Error::AlertReceived(rustls::AlertDescription::UnknownCA),
        );
        assert!(host_refused(&Error::Io(alert)));
        // Network trouble never makes the phone forget its pairing.
        for kind in [
            std::io::ErrorKind::TimedOut,
            std::io::ErrorKind::ConnectionReset,
            std::io::ErrorKind::UnexpectedEof,
        ] {
            assert!(!host_refused(&Error::Io(std::io::Error::from(kind))));
        }
        assert!(!host_refused(&Error::Protocol("host connection failed: refused".into())));
        assert!(!host_refused(&Error::Protocol(format!("session closed: {CLOSED_DISCONNECTED}"))));
        assert!(host_ended_session(&Error::Protocol(format!("session closed: {CLOSED_DISCONNECTED}"))));
    }
}
