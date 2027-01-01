//! The Add drawer's smart input and its live address check.
//!
//! - [`classify`] tells what was typed in the search bar: an address (IPv4, a hostname,
//!   `host:port` or a URL), a pasted IR code, the `auto` shortcut, or plain search text.
//! - [`probe`] knocks on one address concurrently, on every port a supported device type
//!   listens on, with a short timeout, and says which types answered and which one fits best.
//!
//! | No. | Type | Ports |
//! |:----|:-----|:------|
//! | 1 | Android TV / Google TV remote, pairing service | `6466`, `6467` |
//! | 2 | Samsung Tizen | `8002`, `8001` |
//! | 3 | LG webOS | `3001`, `3000` |
//! | 4 | Roku ECP | `8060` |
//! | 5 | OmaControl host (Omarchy / Linux) | `8765` |
//! | 6 | PJLink projector (Class 1, Beta / untested) | `4352` |
//! | 7 | Sonos soundbar or speaker (Beta / untested) | `1400` |

use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpStream, ToSocketAddrs, UdpSocket};
use std::time::{Duration, Instant};

use crate::host::HostAnnouncement;
use crate::tv::Brand;
use crate::{Error, Result};

/// How long one port may take to answer before it counts as "no answer".
pub const PORT_TIMEOUT: Duration = Duration::from_millis(900);
/// How long a `.local` name may take to answer its mDNS question.
const MDNS_WAIT: Duration = Duration::from_millis(1500);

/// A device type the live check knows how to recognise.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    AndroidTv,
    Samsung,
    Lg,
    Roku,
    Host,
    PjLink,
    Sonos,
}

impl Kind {
    /// In the order the check lists them.
    pub const ALL: [Kind; 7] = [Kind::AndroidTv, Kind::Samsung, Kind::Lg, Kind::Roku, Kind::Host, Kind::PjLink, Kind::Sonos];
    /// Which answer wins when several types answer: the most specific service first.
    const PRIORITY: [Kind; 7] = [Kind::Host, Kind::Roku, Kind::Samsung, Kind::Lg, Kind::Sonos, Kind::PjLink, Kind::AndroidTv];

    /// The ports this type listens on, the one it is best known by first.
    pub fn ports(self) -> &'static [u16] {
        match self {
            Kind::AndroidTv => &[6466, 6467],
            Kind::Samsung => &[8002, 8001],
            Kind::Lg => &[3001, 3000],
            Kind::Roku => &[8060],
            Kind::Host => &[crate::host::DEFAULT_PORT],
            Kind::PjLink => &[crate::tv::pjlink::DEFAULT_PORT],
            Kind::Sonos => &[crate::tv::sonos::DEFAULT_PORT],
        }
    }

    /// The code the UI translates (`androidtv`, `samsung`, `lg`, `roku`, `host`, `pjlink`, `sonos`).
    pub fn code(self) -> &'static str {
        match self {
            Kind::AndroidTv => "androidtv",
            Kind::Samsung => "samsung",
            Kind::Lg => "lg",
            Kind::Roku => "roku",
            Kind::Host => "host",
            Kind::PjLink => "pjlink",
            Kind::Sonos => "sonos",
        }
    }

    /// The TV brand this type is driven as; `None` for the laptop host.
    pub fn brand(self) -> Option<Brand> {
        match self {
            Kind::AndroidTv => Some(Brand::AndroidTv),
            Kind::Samsung => Some(Brand::Samsung),
            Kind::Lg => Some(Brand::Lg),
            Kind::Roku => Some(Brand::Roku),
            Kind::Host => None,
            Kind::PjLink => Some(Brand::PjLink),
            Kind::Sonos => Some(Brand::Sonos),
        }
    }

    fn for_port(port: u16) -> Option<Kind> {
        Kind::ALL.into_iter().find(|k| k.ports().contains(&port))
    }
}

/// Where to knock: a host (an IPv4 address or a name) and the port the user gave, if any.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    pub host: String,
    pub port: Option<u16>,
}

impl Target {
    /// `192.168.1.20` or `192.168.1.20:8765`.
    pub fn display(&self) -> String {
        match self.port {
            Some(port) => format!("{}:{port}", self.host),
            None => self.host.clone(),
        }
    }
}

/// What the search bar holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Smart {
    /// An address to check live and add.
    Address(Target),
    /// A pasted IR code (Pronto, raw timings, a Flipper `.ir` file, LIRC).
    IrCode,
    /// `auto`: try AC codes until one beeps.
    AutoTest,
    /// Anything else: search the catalog.
    Text,
}

/// Tells what was typed. An address wins over search text only when it is complete
/// (`192.168.1` is still being typed, `lg` is a brand).
pub fn classify(text: &str) -> Smart {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Smart::Text;
    }
    let lower = trimmed.to_ascii_lowercase();
    if matches!(lower.as_str(), "auto" | "auto-test" | "autotest" | "auto test" | "auto scan" | "auto-scan") {
        return Smart::AutoTest;
    }
    if let Some(target) = parse_target(trimmed) {
        return Smart::Address(target);
    }
    let words = trimmed.split_whitespace().count();
    if (words >= 4 || trimmed.lines().count() > 1) && crate::ir_import::import(trimmed).is_ok() {
        return Smart::IrCode;
    }
    Smart::Text
}

/// Reads an IPv4 address, a hostname, `host:port` or a URL (`http://omarchy-x1.local:8765/`).
/// A bare word is a hostname only with a scheme or a port (`omarchy:8765`), or `localhost`.
pub fn parse_target(text: &str) -> Option<Target> {
    let text = text.trim();
    if text.is_empty() || text.chars().any(char::is_whitespace) {
        return None;
    }
    let (rest, had_scheme) = match text.find("://") {
        Some(i) => {
            let scheme = &text[..i];
            if scheme.is_empty() || !scheme.chars().all(|c| c.is_ascii_alphanumeric() || c == '+' || c == '-') {
                return None;
            }
            (&text[i + 3..], true)
        }
        None => (text, false),
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let authority = authority.rsplit('@').next().unwrap_or("");
    if authority.starts_with('[') {
        // IPv6 literals: TVs and the host are reached over IPv4.
        return None;
    }
    let (host, port) = match authority.rsplit_once(':') {
        Some((host, port)) => {
            let port: u16 = port.parse().ok().filter(|&p| p > 0)?;
            (host, Some(port))
        }
        None => (authority, None),
    };
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    if host.is_empty() {
        return None;
    }
    if host.parse::<Ipv4Addr>().is_ok() {
        return Some(Target { host, port });
    }
    let labels: Vec<&str> = host.split('.').collect();
    let label_ok = |l: &&str| {
        !l.is_empty()
            && l.len() <= 63
            && l.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
            && !l.starts_with('-')
            && !l.ends_with('-')
    };
    if host.len() > 253 || !labels.iter().all(label_ok) {
        return None;
    }
    // Digits and dots only, but not an IPv4 address: an address still being typed.
    if labels.iter().all(|l| l.chars().all(|c| c.is_ascii_digit())) {
        return None;
    }
    let dotted = labels.len() > 1 && labels.last().is_some_and(|l| l.chars().any(|c| c.is_ascii_alphabetic()));
    if dotted || host == "localhost" || had_scheme || port.is_some() {
        Some(Target { host, port })
    } else {
        None
    }
}

/// One port's answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortAnswer {
    pub kind: Kind,
    pub port: u16,
    pub open: bool,
}

/// What one address answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    pub target: Target,
    /// The address the name resolved to (the address itself for an IPv4 target).
    pub address: IpAddr,
    pub answers: Vec<PortAnswer>,
}

impl Report {
    /// The ports of `kind` that answered.
    pub fn open_ports(&self, kind: Kind) -> Vec<u16> {
        self.answers
            .iter()
            .filter(|a| a.kind == kind && a.open)
            .map(|a| a.port)
            .collect()
    }

    pub fn answered(&self, kind: Kind) -> bool {
        self.answers.iter().any(|a| a.kind == kind && a.open)
    }

    /// The type to add this address as. A port the user typed decides when it answered.
    pub fn best(&self) -> Option<Kind> {
        if let Some(port) = self.target.port {
            if let Some(answer) = self.answers.iter().find(|a| a.port == port && a.open) {
                return Some(answer.kind);
            }
        }
        Kind::PRIORITY.into_iter().find(|&k| self.answered(k))
    }

    /// The host's pairing port: the one typed, else the first open, else the default.
    pub fn host_port(&self) -> u16 {
        if let Some(port) = self.target.port {
            if self.answers.iter().any(|a| a.port == port && a.kind == Kind::Host && a.open) {
                return port;
            }
        }
        self.open_ports(Kind::Host).first().copied().unwrap_or(crate::host::DEFAULT_PORT)
    }
}

/// The ports to knock on for `target`: every supported type, plus a typed port no type
/// claims, which can only be a host started on its own port (`OMACONTROL_HOST_PORT`).
pub fn plan(target: &Target) -> Vec<(Kind, u16)> {
    let mut ports: Vec<(Kind, u16)> = Kind::ALL
        .into_iter()
        .flat_map(|k| k.ports().iter().map(move |&p| (k, p)))
        .collect();
    if let Some(port) = target.port {
        if Kind::for_port(port).is_none() {
            ports.push((Kind::Host, port));
        }
    }
    ports
}

/// Resolves `target` and knocks on every port of [`plan`] at once.
pub fn probe(target: &Target, timeout: Duration) -> Result<Report> {
    let address = resolve(&target.host)?;
    let answers = probe_address(address, &plan(target), timeout);
    Ok(Report { target: target.clone(), address, answers })
}

/// Knocks on `ports` of `address` concurrently; each gets `timeout`.
pub fn probe_address(address: IpAddr, ports: &[(Kind, u16)], timeout: Duration) -> Vec<PortAnswer> {
    let handles: Vec<_> = ports
        .iter()
        .map(|&(kind, port)| {
            std::thread::spawn(move || {
                let open = TcpStream::connect_timeout(&SocketAddr::new(address, port), timeout).is_ok();
                PortAnswer { kind, port, open }
            })
        })
        .collect();
    handles
        .into_iter()
        .zip(ports)
        .map(|(h, &(kind, port))| h.join().unwrap_or(PortAnswer { kind, port, open: false }))
        .collect()
}

/// An IPv4 address as it is, a `.local` name over mDNS first, then the system resolver.
pub fn resolve(host: &str) -> Result<IpAddr> {
    if let Ok(v4) = host.parse::<Ipv4Addr>() {
        return Ok(IpAddr::V4(v4));
    }
    if host.ends_with(".local") {
        if let Some(v4) = mdns_resolve(host, MDNS_WAIT) {
            return Ok(IpAddr::V4(v4));
        }
    }
    let addresses: Vec<IpAddr> = (host, 0)
        .to_socket_addrs()
        .map_err(|e| Error::Protocol(format!("{host}: {e}")))?
        .map(|a| a.ip())
        .collect();
    addresses
        .iter()
        .find(|a| a.is_ipv4())
        .or(addresses.first())
        .copied()
        .ok_or_else(|| Error::Protocol(format!("{host}: no address")))
}

/// Asks the network for `name`'s IPv4 address (an mDNS `A` question, unicast answer asked).
pub fn mdns_resolve(name: &str, wait: Duration) -> Option<Ipv4Addr> {
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.set_read_timeout(Some(Duration::from_millis(200))).ok()?;
    let to: SocketAddr = "224.0.0.251:5353".parse().ok()?;
    socket.send_to(&a_query(name), to).ok()?;
    let started = Instant::now();
    let mut buf = [0u8; 1500];
    let mut asked_again = false;
    while started.elapsed() < wait {
        if !asked_again && started.elapsed() > wait / 2 {
            // One more question, for a responder that missed the first.
            let _ = socket.send_to(&a_query(name), to);
            asked_again = true;
        }
        let Ok((n, _)) = socket.recv_from(&mut buf) else { continue };
        if let Some(address) = a_answer(&buf[..n], name) {
            return Some(address);
        }
    }
    None
}

/// A one-question mDNS query: `A` for `name`, asking for a unicast answer.
pub(crate) fn a_query(name: &str) -> Vec<u8> {
    let mut q = vec![0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0];
    for label in name.trim_end_matches('.').split('.') {
        q.push(label.len() as u8);
        q.extend_from_slice(label.as_bytes());
    }
    q.extend_from_slice(&[0, 0, 1, 0x80, 1]);
    q
}

/// The IPv4 address of the first `A` record for `name` in an mDNS reply.
pub(crate) fn a_answer(msg: &[u8], name: &str) -> Option<Ipv4Addr> {
    if msg.len() < 12 || msg[2] & 0x80 == 0 {
        return None;
    }
    let count = |i: usize| u16::from_be_bytes([msg[i], msg[i + 1]]) as usize;
    let (questions, records) = (count(4), count(6) + count(8) + count(10));
    let mut pos = 12;
    for _ in 0..questions {
        pos = crate::discovery::dns_name(msg, pos)?.1 + 4;
    }
    let wanted = name.trim_end_matches('.');
    for _ in 0..records {
        let (owner, next) = crate::discovery::dns_name(msg, pos)?;
        let kind = u16::from_be_bytes([*msg.get(next)?, *msg.get(next + 1)?]);
        let len = u16::from_be_bytes([*msg.get(next + 8)?, *msg.get(next + 9)?]) as usize;
        let data = next + 10;
        if kind == 1 && len == 4 && owner.join(".").eq_ignore_ascii_case(wanted) {
            let b = msg.get(data..data + 4)?;
            return Some(Ipv4Addr::new(b[0], b[1], b[2], b[3]));
        }
        pos = data + len;
    }
    None
}

/// What pairing a host typed in by address starts from: its address and pairing port
/// (the session port sits next to it, as the host announces by default). The id and the
/// name come from the host's acceptance.
pub fn host_announcement(address: &str, port: u16) -> HostAnnouncement {
    HostAnnouncement {
        name: address.to_string(),
        host: address.to_string(),
        port,
        session_port: port.saturating_add(1),
        id: String::new(),
        version: String::new(),
        capabilities: Default::default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    fn target(host: &str, port: Option<u16>) -> Target {
        Target { host: host.into(), port }
    }

    #[test]
    fn reads_addresses_hostnames_ports_and_urls() {
        assert_eq!(parse_target("192.168.1.20"), Some(target("192.168.1.20", None)));
        assert_eq!(parse_target(" 192.168.1.20:8765 "), Some(target("192.168.1.20", Some(8765))));
        assert_eq!(parse_target("omarchy-x1.local"), Some(target("omarchy-x1.local", None)));
        assert_eq!(parse_target("Omarchy-X1.local."), Some(target("omarchy-x1.local", None)));
        assert_eq!(parse_target("http://omarchy-x1.local:8765/pair"), Some(target("omarchy-x1.local", Some(8765))));
        assert_eq!(parse_target("https://192.168.1.57"), Some(target("192.168.1.57", None)));
        assert_eq!(parse_target("omarchy:8765"), Some(target("omarchy", Some(8765))));
        assert_eq!(parse_target("http://omarchy"), Some(target("omarchy", None)));
        assert_eq!(parse_target("localhost"), Some(target("localhost", None)));
    }

    #[test]
    fn leaves_search_text_and_half_typed_addresses_alone() {
        for text in ["lg", "lg webos", "192.168.1", "192.168.1.", "1.2.3.4.5", "999.1.1.1", "tv:0", "tv:99999", "-bad.local", "[::1]:80", ""] {
            assert_eq!(parse_target(text), None, "{text}");
        }
    }

    #[test]
    fn classifies_the_search_bar() {
        assert_eq!(classify("192.168.1.57"), Smart::Address(target("192.168.1.57", None)));
        assert_eq!(classify("AUTO"), Smart::AutoTest);
        assert_eq!(classify("auto test"), Smart::AutoTest);
        assert_eq!(classify("samsung"), Smart::Text);
        assert_eq!(classify("192.168.1"), Smart::Text);
        assert_eq!(
            classify("0000 006D 0002 0000 0157 00AC 0015 0016"),
            Smart::IrCode
        );
        assert_eq!(classify("NEC 00FF 40BF on"), Smart::Text);
        let flipper = "Filetype: IR signals file\nVersion: 1\n#\nname: Power\ntype: parsed\nprotocol: NEC\naddress: 04 00 00 00\ncommand: 08 00 00 00\n";
        assert_eq!(classify(flipper), Smart::IrCode);
    }

    #[test]
    fn plans_every_supported_port_and_a_custom_host_port() {
        let ports = plan(&target("10.0.0.2", None));
        for (kind, port) in [(Kind::AndroidTv, 6466), (Kind::AndroidTv, 6467), (Kind::Samsung, 8001), (Kind::Samsung, 8002), (Kind::Lg, 3000), (Kind::Lg, 3001), (Kind::Roku, 8060), (Kind::Host, 8765), (Kind::PjLink, 4352), (Kind::Sonos, 1400)] {
            assert!(ports.contains(&(kind, port)), "{kind:?} {port}");
        }
        assert_eq!(ports.len(), 10);
        assert!(plan(&target("10.0.0.2", Some(9000))).contains(&(Kind::Host, 9000)));
        assert_eq!(plan(&target("10.0.0.2", Some(8060))).len(), 10);
    }

    fn report(port: Option<u16>, open: &[(Kind, u16)]) -> Report {
        let t = target("10.0.0.2", port);
        Report {
            answers: plan(&t)
                .into_iter()
                .map(|(kind, port)| PortAnswer { kind, port, open: open.contains(&(kind, port)) })
                .collect(),
            target: t,
            address: "10.0.0.2".parse().unwrap(),
        }
    }

    #[test]
    fn picks_the_best_match() {
        assert_eq!(report(None, &[]).best(), None);
        assert_eq!(report(None, &[(Kind::AndroidTv, 6466), (Kind::AndroidTv, 6467)]).best(), Some(Kind::AndroidTv));
        assert_eq!(report(None, &[(Kind::Samsung, 8001)]).best(), Some(Kind::Samsung));
        // A Roku also answering DIAL-style ports is still a Roku; a host wins outright.
        assert_eq!(report(None, &[(Kind::AndroidTv, 6466), (Kind::Roku, 8060)]).best(), Some(Kind::Roku));
        assert_eq!(report(None, &[(Kind::Lg, 3000), (Kind::Host, 8765)]).best(), Some(Kind::Host));
        assert_eq!(report(None, &[(Kind::PjLink, 4352)]).best(), Some(Kind::PjLink));
        assert_eq!(report(None, &[(Kind::Sonos, 1400)]).best(), Some(Kind::Sonos));
        assert_eq!(report(None, &[(Kind::Sonos, 1400), (Kind::AndroidTv, 6466)]).best(), Some(Kind::Sonos));
        assert_eq!(report(Some(4352), &[(Kind::PjLink, 4352), (Kind::Roku, 8060)]).best(), Some(Kind::PjLink));
        // The port the user typed decides when it answered.
        assert_eq!(report(Some(3001), &[(Kind::Lg, 3001), (Kind::Roku, 8060)]).best(), Some(Kind::Lg));
        let custom = report(Some(9000), &[(Kind::Host, 9000)]);
        assert_eq!(custom.best(), Some(Kind::Host));
        assert_eq!(custom.host_port(), 9000);
        assert_eq!(report(None, &[]).host_port(), 8765);
    }

    #[test]
    fn knocks_on_ports_concurrently() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let open = listener.local_addr().unwrap().port();
        let closed = {
            let l = TcpListener::bind("127.0.0.1:0").unwrap();
            l.local_addr().unwrap().port()
        };
        let started = Instant::now();
        let answers = probe_address(
            "127.0.0.1".parse().unwrap(),
            &[(Kind::Host, open), (Kind::Roku, closed)],
            Duration::from_millis(500),
        );
        assert!(started.elapsed() < Duration::from_secs(2));
        assert_eq!(answers, vec![
            PortAnswer { kind: Kind::Host, port: open, open: true },
            PortAnswer { kind: Kind::Roku, port: closed, open: false },
        ]);
        let report = probe(&target("127.0.0.1", Some(open)), Duration::from_millis(500)).unwrap();
        assert_eq!(report.best(), Some(Kind::Host));
        assert_eq!(report.host_port(), open);
    }

    #[test]
    fn mdns_a_query_and_answer() {
        let q = a_query("omarchy-x1.local");
        assert_eq!(&q[..12], &[0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0]);
        assert_eq!(q[12], 10); // "omarchy-x1"
        assert_eq!(&q[q.len() - 4..], &[0, 1, 0x80, 1]);
        // A reply: no questions, one A answer for the name at offset 12.
        let mut r = vec![0, 0, 0x84, 0, 0, 0, 0, 1, 0, 0, 0, 0];
        r.extend_from_slice(&q[12..q.len() - 4]);
        r.extend_from_slice(&[0, 1, 0x80, 1, 0, 0, 0, 120, 0, 4, 192, 168, 1, 20]);
        assert_eq!(a_answer(&r, "Omarchy-X1.local"), Some(Ipv4Addr::new(192, 168, 1, 20)));
        assert_eq!(a_answer(&r, "other.local"), None);
        assert_eq!(a_answer(&q, "omarchy-x1.local"), None);
    }

    #[test]
    fn resolves_ipv4_and_localhost() {
        assert_eq!(resolve("10.1.2.3").unwrap(), IpAddr::V4(Ipv4Addr::new(10, 1, 2, 3)));
        assert!(resolve("localhost").unwrap().is_loopback());
    }

    #[test]
    fn host_announcements_sit_next_to_their_session_port() {
        let a = host_announcement("192.168.1.20", 8765);
        assert_eq!((a.host.as_str(), a.port, a.session_port), ("192.168.1.20", 8765, 8766));
        assert!(a.id.is_empty());
    }
}
