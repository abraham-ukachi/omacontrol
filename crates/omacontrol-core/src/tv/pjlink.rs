//! PJLink Class 1 projector control over TCP port `4352`.
//!
//! Specification: JBMIA PJLink Class 1 (ASCII commands terminated with `\r`, no `\n`).
//!
//! Handshake:
//! - Unauthenticated: server greets with `PJLINK 0\r`.
//! - Authenticated: server greets with `PJLINK 1 <8-char-nonce>\r`; the first command
//!   is prefixed with the lowercase hex MD5 of `<nonce><password>`.
//!
//! Status: implemented as **Beta / untested** (verified against a local fake TCP server;
//! real-projector validation is still pending for issue #5).

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

use super::Remote;
use crate::{App, Error, Key, Result};

/// Default PJLink TCP port defined by JBMIA.
pub const DEFAULT_PORT: u16 = 4352;
const DEFAULT_TIMEOUT: Duration = Duration::from_secs(3);

/// Power state returned by `%1POWR ?`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerState {
    Standby,
    On,
    Cooling,
    WarmUp,
}

impl PowerState {
    fn parse(value: &str) -> Result<PowerState> {
        match value {
            "0" => Ok(PowerState::Standby),
            "1" => Ok(PowerState::On),
            "2" => Ok(PowerState::Cooling),
            "3" => Ok(PowerState::WarmUp),
            other => Err(Error::Protocol(format!("unexpected PJLink power state: {other}"))),
        }
    }
}

/// One lamp entry returned by `%1LAMP ?`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LampStatus {
    pub hours: u32,
    pub lit: bool,
}

/// Basic metadata and state queried from a PJLink projector.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectorInfo {
    pub name: String,
    pub manufacturer: String,
    pub model: String,
    pub power: PowerState,
    pub inputs: Vec<String>,
    pub active_input: Option<String>,
    pub error_status: String,
    pub lamps: Vec<LampStatus>,
}

/// A live PJLink Class 1 TCP session.
pub struct PjLink {
    reader: BufReader<TcpStream>,
    writer: TcpStream,
    /// Pending auth prefix (`md5(nonce + password)`) sent with the very first command.
    auth_prefix: Option<String>,
}

impl PjLink {
    /// Connects to `host` (or `host:port`, defaulting to port `4352`) with an optional password.
    pub fn connect(host: &str, password: Option<&str>) -> Result<PjLink> {
        Self::connect_timeout(host, password, DEFAULT_TIMEOUT)
    }

    /// Connects with an explicit socket connect and read/write timeout.
    pub fn connect_timeout(host: &str, password: Option<&str>, timeout: Duration) -> Result<PjLink> {
        let addr_str = format_addr(host);
        let addr = addr_str
            .to_socket_addrs()?
            .next()
            .ok_or_else(|| Error::Protocol(format!("could not resolve PJLink host: {host}")))?;
        let stream = TcpStream::connect_timeout(&addr, timeout)?;
        stream.set_read_timeout(Some(timeout))?;
        stream.set_write_timeout(Some(timeout))?;
        let writer = stream.try_clone()?;
        let mut reader = BufReader::new(stream);
        let greeting = read_cr_line(&mut reader)?;
        let auth_prefix = parse_auth_greeting(&greeting, password)?;
        Ok(PjLink {
            reader,
            writer,
            auth_prefix,
        })
    }

    /// Sends one Class 1 command (e.g. `cmd = "POWR"`, `param = "?"`) and returns the value.
    pub fn command(&mut self, cmd: &str, param: &str) -> Result<String> {
        if cmd.len() != 4 || !cmd.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit()) {
            return Err(Error::Protocol(format!("invalid PJLink command: {cmd}")));
        }
        let body = format!("%1{cmd} {param}");
        let wire = match self.auth_prefix.take() {
            Some(prefix) => format!("{prefix}{body}\r"),
            None => format!("{body}\r"),
        };
        self.writer.write_all(wire.as_bytes())?;
        self.writer.flush()?;
        let line = read_cr_line(&mut self.reader)?;
        parse_response(&line, cmd)
    }

    pub fn set_power(&mut self, on: bool) -> Result<()> {
        let value = self.command("POWR", if on { "1" } else { "0" })?;
        expect_ok(&value, "POWR")
    }

    pub fn power_state(&mut self) -> Result<PowerState> {
        let value = self.command("POWR", "?")?;
        PowerState::parse(&value)
    }

    /// Lists available input codes (e.g. `["11", "31", "32"]`).
    pub fn inputs(&mut self) -> Result<Vec<String>> {
        let value = self.command("INST", "?")?;
        Ok(value.split_whitespace().map(str::to_string).collect())
    }

    pub fn active_input(&mut self) -> Result<String> {
        self.command("INPT", "?")
    }

    pub fn set_input(&mut self, code: &str) -> Result<()> {
        if code.len() != 2 || !code.bytes().all(|b| b.is_ascii_digit()) {
            return Err(Error::Protocol(format!("invalid PJLink input code: {code}")));
        }
        let value = self.command("INPT", code)?;
        expect_ok(&value, "INPT")
    }

    /// Queries the current AV mute state (`10`/`11` video, `20`/`21` audio, `30`/`31` both).
    pub fn av_mute_state(&mut self) -> Result<String> {
        self.command("AVMT", "?")
    }

    /// Sets AV mute state (`10`/`11` video, `20`/`21` audio, `30`/`31` both).
    pub fn set_av_mute(&mut self, code: &str) -> Result<()> {
        if !matches!(code, "10" | "11" | "20" | "21" | "30" | "31") {
            return Err(Error::Protocol(format!("invalid PJLink AVMT code: {code}")));
        }
        let value = self.command("AVMT", code)?;
        expect_ok(&value, "AVMT")
    }

    /// Six-digit error status: fan, lamp, temp, cover, filter, other (`0`=ok, `1`=warn, `2`=err).
    pub fn error_status(&mut self) -> Result<String> {
        self.command("ERST", "?")
    }

    /// Returns `(hours, lit)` for each reported lamp.
    pub fn lamp_status(&mut self) -> Result<Vec<LampStatus>> {
        let value = self.command("LAMP", "?")?;
        parse_lamps(&value)
    }

    pub fn name(&mut self) -> Result<String> {
        self.command("NAME", "?")
    }

    pub fn manufacturer(&mut self) -> Result<String> {
        self.command("INF1", "?")
    }

    pub fn model(&mut self) -> Result<String> {
        self.command("INF2", "?")
    }

    /// Fetches a snapshot of projector metadata and state.
    pub fn info(&mut self) -> Result<ProjectorInfo> {
        Ok(ProjectorInfo {
            name: self.name().unwrap_or_default(),
            manufacturer: self.manufacturer().unwrap_or_default(),
            model: self.model().unwrap_or_default(),
            power: self.power_state()?,
            inputs: self.inputs().unwrap_or_default(),
            active_input: self.active_input().ok(),
            error_status: self.error_status().unwrap_or_default(),
            lamps: self.lamp_status().unwrap_or_default(),
        })
    }
}

impl Remote for PjLink {
    fn press(&mut self, key: Key) -> Result<()> {
        match key {
            Key::Power => {
                let on = matches!(self.power_state()?, PowerState::Standby | PowerState::Cooling);
                self.set_power(on)
            }
            Key::Mute => {
                let state = self.av_mute_state()?;
                // "21" = audio muted, "31" = video + audio muted.
                let next = if matches!(state.as_str(), "21" | "31") { "20" } else { "21" };
                self.set_av_mute(next)
            }
            Key::Input => {
                let inputs = self.inputs()?;
                if inputs.is_empty() {
                    return Err(Error::Unsupported("input switching (no inputs reported)".into()));
                }
                let current = self.active_input().ok();
                let next_idx = current
                    .and_then(|c| inputs.iter().position(|x| x == &c))
                    .map(|i| (i + 1) % inputs.len())
                    .unwrap_or(0);
                self.set_input(&inputs[next_idx])
            }
            other => Err(Error::Unsupported(format!("{other:?} on PJLink projector"))),
        }
    }

    fn type_text(&mut self, _text: &str) -> Result<()> {
        Err(Error::Unsupported("text input on PJLink projector".into()))
    }

    fn launch(&mut self, app: App) -> Result<()> {
        Err(Error::Unsupported(format!("{} on PJLink projector", app.label())))
    }
}

fn format_addr(host: &str) -> String {
    let trimmed = host.trim();
    if (trimmed.contains(':') && !trimmed.starts_with('['))
        || (trimmed.starts_with('[') && trimmed.contains("]:"))
    {
        // Already `host:port` or `[ipv6]:port`.
        trimmed.to_string()
    } else {
        format!("{trimmed}:{DEFAULT_PORT}")
    }
}

fn read_cr_line(reader: &mut impl BufRead) -> Result<String> {
    let mut buf = Vec::new();
    let n = reader.read_until(b'\r', &mut buf)?;
    if n == 0 {
        return Err(Error::Protocol("PJLink connection closed".into()));
    }
    while buf.last().is_some_and(|&b| b == b'\r' || b == b'\n') {
        buf.pop();
    }
    String::from_utf8(buf).map_err(|_| Error::Protocol("non-UTF-8 PJLink response".into()))
}

fn parse_auth_greeting(greeting: &str, password: Option<&str>) -> Result<Option<String>> {
    let rest = greeting
        .strip_prefix("PJLINK ")
        .ok_or_else(|| Error::Protocol(format!("unexpected PJLink greeting: {greeting}")))?;
    if rest == "0" {
        return Ok(None);
    }
    if let Some(nonce) = rest.strip_prefix("1 ") {
        let nonce = nonce.trim();
        if nonce.is_empty() {
            return Err(Error::Protocol("empty PJLink authentication nonce".into()));
        }
        let pw = password.ok_or(Error::PjLinkPasswordRequired)?;
        let digest = md5_hex(format!("{nonce}{pw}").as_bytes());
        return Ok(Some(digest));
    }
    Err(Error::Protocol(format!("unexpected PJLink greeting: {greeting}")))
}

fn parse_response(line: &str, expected_cmd: &str) -> Result<String> {
    if line == "PJLINK ERRA" {
        return Err(Error::PjLinkPasswordRefused);
    }
    let prefix = format!("%1{expected_cmd}=");
    let value = line
        .strip_prefix(&prefix)
        .ok_or_else(|| Error::Protocol(format!("unexpected PJLink response: {line}")))?;
    match value {
        "ERR1" => Err(Error::Unsupported(format!("PJLink command {expected_cmd}"))),
        "ERR2" => Err(Error::Protocol(format!("PJLink {expected_cmd}: parameter out of range"))),
        "ERR3" => Err(Error::Protocol(format!("PJLink {expected_cmd}: projector busy/unavailable"))),
        "ERR4" => Err(Error::Protocol(format!("PJLink {expected_cmd}: projector failure"))),
        other => Ok(other.to_string()),
    }
}

fn expect_ok(value: &str, cmd: &str) -> Result<()> {
    if value == "OK" {
        Ok(())
    } else {
        Err(Error::Protocol(format!("PJLink {cmd} returned {value}")))
    }
}

fn parse_lamps(value: &str) -> Result<Vec<LampStatus>> {
    let tokens: Vec<&str> = value.split_whitespace().collect();
    let (pairs, rest) = tokens.as_chunks::<2>();
    if pairs.is_empty() || !rest.is_empty() {
        return Err(Error::Protocol(format!("unexpected PJLink LAMP response: {value}")));
    }
    let mut lamps = Vec::with_capacity(pairs.len());
    for pair in pairs {
        let hours = pair[0]
            .parse::<u32>()
            .map_err(|_| Error::Protocol(format!("invalid lamp hours: {}", pair[0])))?;
        let lit = match pair[1] {
            "1" => true,
            "0" => false,
            other => return Err(Error::Protocol(format!("invalid lamp status: {other}"))),
        };
        lamps.push(LampStatus { hours, lit });
    }
    Ok(lamps)
}

/// Pure-Rust RFC 1321 MD5 digest (lowercase hex), used only for the PJLink Class 1
/// password handshake without adding an external crate dependency.
pub(crate) fn md5_hex(input: &[u8]) -> String {
    const SHIFTS: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22,
        5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20,
        4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23,
        6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
    ];
    const K: [u32; 64] = [
        0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee, 0xf57c0faf, 0x4787c62a, 0xa8304613, 0xfd469501,
        0x698098d8, 0x8b44f7af, 0xffff5bb1, 0x895cd7be, 0x6b901122, 0xfd987193, 0xa679438e, 0x49b40821,
        0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa, 0xd62f105d, 0x02441453, 0xd8a1e681, 0xe7d3fbc8,
        0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed, 0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a,
        0xfffa3942, 0x8771f681, 0x6d9d6122, 0xfde5380c, 0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70,
        0x289b7ec6, 0xeaa127fa, 0xd4ef3085, 0x04881d05, 0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665,
        0xf4292244, 0x432aff97, 0xab9423a7, 0xfc93a039, 0x655b59c3, 0x8f0ccc92, 0xffeff47d, 0x85845dd1,
        0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1, 0xf7537e82, 0xbd3af235, 0x2ad7d2bb, 0xeb86d391,
    ];

    let mut msg = input.to_vec();
    let bit_len = (input.len() as u64).wrapping_mul(8);
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_le_bytes());

    let mut a0: u32 = 0x67452301;
    let mut b0: u32 = 0xefcdab89;
    let mut c0: u32 = 0x98badcfe;
    let mut d0: u32 = 0x10325476;

    for chunk in msg.as_chunks::<64>().0 {
        let mut m = [0u32; 16];
        for (slot, word) in m.iter_mut().zip(chunk.as_chunks::<4>().0) {
            *slot = u32::from_le_bytes(*word);
        }
        let (mut a, mut b, mut c, mut d) = (a0, b0, c0, d0);
        for i in 0..64 {
            let (f, g) = match i {
                0..=15 => ((b & c) | (!b & d), i),
                16..=31 => ((d & b) | (!d & c), (5 * i + 1) % 16),
                32..=47 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | !d), (7 * i) % 16),
            };
            let temp = d;
            d = c;
            c = b;
            let sum = a.wrapping_add(f).wrapping_add(K[i]).wrapping_add(m[g]);
            b = b.wrapping_add(sum.rotate_left(SHIFTS[i]));
            a = temp;
        }
        a0 = a0.wrapping_add(a);
        b0 = b0.wrapping_add(b);
        c0 = c0.wrapping_add(c);
        d0 = d0.wrapping_add(d);
    }

    let mut out = String::with_capacity(32);
    for word in [a0, b0, c0, d0] {
        for byte in word.to_le_bytes() {
            out.push_str(&format!("{byte:02x}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::sync::{Arc, Mutex};
    use std::thread;

    struct FakeProjector {
        addr: String,
        received: Arc<Mutex<Vec<String>>>,
        handle: Option<thread::JoinHandle<()>>,
    }

    impl FakeProjector {
        fn spawn(expected_password: Option<&'static str>) -> FakeProjector {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let addr = listener.local_addr().unwrap().to_string();
            let received = Arc::new(Mutex::new(Vec::new()));
            let log = received.clone();
            let handle = thread::spawn(move || {
                let Ok((stream, _)) = listener.accept() else { return };
                let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
                let mut writer = stream.try_clone().unwrap();
                let mut reader = BufReader::new(stream);
                let nonce = "498e4a67";
                let greeting = if expected_password.is_some() {
                    format!("PJLINK 1 {nonce}\r")
                } else {
                    "PJLINK 0\r".to_string()
                };
                writer.write_all(greeting.as_bytes()).unwrap();
                writer.flush().unwrap();

                let mut authed = expected_password.is_none();
                let mut power = "0".to_string();
                let mut input = "31".to_string();
                let mut avmt = "30".to_string();

                loop {
                    let mut buf = Vec::new();
                    let Ok(n) = reader.read_until(b'\r', &mut buf) else { break };
                    if n == 0 {
                        break;
                    }
                    // Protocol requirement: CR only, never LF.
                    assert!(!buf.contains(&b'\n'), "command must not contain LF: {buf:?}");
                    buf.pop(); // trailing CR
                    let raw = String::from_utf8(buf).unwrap();
                    log.lock().unwrap().push(raw.clone());

                    let cmd_line = if !authed {
                        let pw = expected_password.unwrap();
                        let expected = md5_hex(format!("{nonce}{pw}").as_bytes());
                        if let Some(rest) = raw.strip_prefix(&expected) {
                            authed = true;
                            rest.to_string()
                        } else {
                            let _ = writer.write_all(b"PJLINK ERRA\r");
                            let _ = writer.flush();
                            break;
                        }
                    } else {
                        raw
                    };

                    let reply = match cmd_line.as_str() {
                        "%1POWR ?" => format!("%1POWR={power}\r"),
                        "%1POWR 1" => {
                            power = "1".into();
                            "%1POWR=OK\r".into()
                        }
                        "%1POWR 0" => {
                            power = "0".into();
                            "%1POWR=OK\r".into()
                        }
                        "%1INST ?" => "%1INST=11 31 32\r".into(),
                        "%1INPT ?" => format!("%1INPT={input}\r"),
                        "%1INPT 32" => {
                            input = "32".into();
                            "%1INPT=OK\r".into()
                        }
                        "%1INPT 11" => {
                            input = "11".into();
                            "%1INPT=OK\r".into()
                        }
                        "%1INPT 99" => "%1INPT=ERR2\r".into(),
                        "%1AVMT ?" => format!("%1AVMT={avmt}\r"),
                        "%1AVMT 21" => {
                            avmt = "21".into();
                            "%1AVMT=OK\r".into()
                        }
                        "%1AVMT 20" => {
                            avmt = "20".into();
                            "%1AVMT=OK\r".into()
                        }
                        "%1ERST ?" => "%1ERST=000000\r".into(),
                        "%1LAMP ?" => "%1LAMP=1234 1 567 0\r".into(),
                        "%1NAME ?" => "%1NAME=Living Room\r".into(),
                        "%1INF1 ?" => "%1INF1=EPSON\r".into(),
                        "%1INF2 ?" => "%1INF2=EH-TW7100\r".into(),
                        "%1XXXX ?" => "%1XXXX=ERR1\r".into(),
                        "%1BUSY ?" => "%1BUSY=ERR3\r".into(),
                        "%1FAIL ?" => "%1FAIL=ERR4\r".into(),
                        other => panic!("unexpected command: {other}"),
                    };
                    writer.write_all(reply.as_bytes()).unwrap();
                    writer.flush().unwrap();
                }
            });
            FakeProjector {
                addr,
                received,
                handle: Some(handle),
            }
        }
    }

    impl Drop for FakeProjector {
        fn drop(&mut self) {
            if let Some(h) = self.handle.take() {
                let _ = h.join();
            }
        }
    }

    #[test]
    fn md5_matches_rfc1321_and_pjlink_spec_vectors() {
        assert_eq!(md5_hex(b""), "d41d8cd98f00b204e9800998ecf8427e");
        assert_eq!(md5_hex(b"abc"), "900150983cd24fb0d6963f7d28e17f72");
        assert_eq!(md5_hex(b"message digest"), "f96b697d7cb7938d525a2f31aaf161d0");
        // From JBMIA PJLink spec: nonce "498e4a67" + password "JBMIAProjectorLink".
        assert_eq!(md5_hex(b"498e4a67JBMIAProjectorLink"), "5d8409bc1c3fa39749434aa3a5c38682");
    }

    #[test]
    fn unauthenticated_session_queries_and_remote_trait() {
        let server = FakeProjector::spawn(None);
        let mut pj = PjLink::connect(&server.addr, None).unwrap();

        let info = pj.info().unwrap();
        assert_eq!(info.name, "Living Room");
        assert_eq!(info.manufacturer, "EPSON");
        assert_eq!(info.model, "EH-TW7100");
        assert_eq!(info.power, PowerState::Standby);
        assert_eq!(info.inputs, vec!["11", "31", "32"]);
        assert_eq!(info.active_input.as_deref(), Some("31"));
        assert_eq!(info.error_status, "000000");
        assert_eq!(
            info.lamps,
            vec![
                LampStatus { hours: 1234, lit: true },
                LampStatus { hours: 567, lit: false },
            ]
        );

        // Remote trait: Power turns on, Input cycles 31 -> 32, Mute toggles 30 -> 21 -> 20.
        pj.press(Key::Power).unwrap();
        assert_eq!(pj.power_state().unwrap(), PowerState::On);
        pj.press(Key::Input).unwrap();
        assert_eq!(pj.active_input().unwrap(), "32");
        pj.press(Key::Mute).unwrap();
        assert_eq!(pj.av_mute_state().unwrap(), "21");
        pj.press(Key::Mute).unwrap();
        assert_eq!(pj.av_mute_state().unwrap(), "20");

        assert!(matches!(pj.press(Key::Menu), Err(Error::Unsupported(_))));
        assert!(matches!(pj.type_text("hi"), Err(Error::Unsupported(_))));
        assert!(matches!(pj.launch(App::Netflix), Err(Error::Unsupported(_))));

        // Standard error codes.
        assert!(matches!(pj.command("XXXX", "?"), Err(Error::Unsupported(_))));
        assert!(matches!(pj.command("INPT", "99"), Err(Error::Protocol(_))));
        assert!(matches!(pj.command("BUSY", "?"), Err(Error::Protocol(_))));
        assert!(matches!(pj.command("FAIL", "?"), Err(Error::Protocol(_))));

        let log = server.received.lock().unwrap();
        assert!(log.contains(&"%1POWR 1".to_string()));
        assert!(log.contains(&"%1INPT 32".to_string()));
    }

    #[test]
    fn authenticated_session_accepts_valid_password_and_rejects_wrong_one() {
        let ok_server = FakeProjector::spawn(Some("JBMIAProjectorLink"));
        let mut pj = PjLink::connect(&ok_server.addr, Some("JBMIAProjectorLink")).unwrap();
        assert_eq!(pj.power_state().unwrap(), PowerState::Standby);
        assert_eq!(pj.name().unwrap(), "Living Room");
        drop(pj);

        let bad_server = FakeProjector::spawn(Some("JBMIAProjectorLink"));
        let mut bad_pj = PjLink::connect(&bad_server.addr, Some("wrong")).unwrap();
        assert!(matches!(bad_pj.power_state(), Err(Error::PjLinkPasswordRefused)));
        drop(bad_pj);

        let missing_pw_server = FakeProjector::spawn(Some("secret"));
        assert!(matches!(
            PjLink::connect(&missing_pw_server.addr, None),
            Err(Error::PjLinkPasswordRequired)
        ));
    }
}
