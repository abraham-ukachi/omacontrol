use std::collections::HashMap;
use std::net::{SocketAddr, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use crate::{Error, Result};

pub use super::protocol::HostAnnouncement;
use super::protocol::HostCapabilities;

pub const SERVICE_TYPE: &str = "_omacontrol-host._tcp.local";
const MDNS: &str = "224.0.0.251:5353";

pub fn discover(wait: Duration) -> Result<Vec<HostAnnouncement>> {
    discover_cancellable(wait, &AtomicBool::new(false))
}

pub fn discover_cancellable(wait: Duration, cancel: &AtomicBool) -> Result<Vec<HostAnnouncement>> {
    let socket = query_socket()?;

    collect_responses(&socket, wait, cancel)
}

/// Searches like [`discover_cancellable`], but stops at the first announcement `keep`
/// accepts. Announcements `keep` rejects (the app's own host, say) are skipped and the
/// search carries on until the timeout.
pub fn discover_first(
    wait: Duration,
    cancel: &AtomicBool,
    keep: impl Fn(&HostAnnouncement) -> bool,
) -> Result<Vec<HostAnnouncement>> {
    let socket = query_socket()?;
    let mut found = Vec::new();
    collect_hosts(&socket, wait, cancel, |host| {
        if keep(&host) {
            found.push(host);
            true
        } else {
            false
        }
    })?;
    Ok(found)
}

fn query_socket() -> Result<UdpSocket> {
    let socket = UdpSocket::bind("0.0.0.0:0")?;
    socket.set_read_timeout(Some(Duration::from_millis(250)))?;
    let to: SocketAddr = MDNS.parse().expect("valid mDNS address");
    socket.send_to(&crate::discovery::mdns_query(SERVICE_TYPE), to)?;
    Ok(socket)
}

fn collect_responses(
    socket: &UdpSocket,
    wait: Duration,
    cancel: &AtomicBool,
) -> Result<Vec<HostAnnouncement>> {
    let mut found: HashMap<String, HostAnnouncement> = HashMap::new();
    collect_hosts(socket, wait, cancel, |host| {
        found.insert(host.id.clone(), host);
        false
    })?;
    let mut hosts = found.into_values().collect::<Vec<_>>();
    hosts.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(hosts)
}

/// Reads announcements until `on_host` asks to stop, `wait` elapses, or `cancel` is set.
fn collect_hosts(
    socket: &UdpSocket,
    wait: Duration,
    cancel: &AtomicBool,
    mut on_host: impl FnMut(HostAnnouncement) -> bool,
) -> Result<()> {
    let started = Instant::now();
    let mut buf = [0u8; 4096];
    while started.elapsed() < wait && !cancel.load(Ordering::Relaxed) {
        match socket.recv_from(&mut buf) {
            Ok((n, from)) => {
                if let Some(mut host) = parse_response(&buf[..n]) {
                    if host.host.is_empty() {
                        host.host = from.ip().to_string();
                    }
                    if on_host(host) {
                        return Ok(());
                    }
                }
            }
            Err(error)
                if matches!(
                    error.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) => {}
            Err(error) => return Err(error.into()),
        }
    }
    Ok(())
}

pub(crate) fn parse_response(msg: &[u8]) -> Option<HostAnnouncement> {
    let instance = crate::discovery::mdns_instance(msg, SERVICE_TYPE)?;
    let txt = txt_records(msg);
    let port = txt
        .get("port")
        .and_then(|v| v.parse::<u16>().ok())
        .unwrap_or(super::DEFAULT_PORT);
    let session_port = txt
        .get("sport")
        .and_then(|v| v.parse::<u16>().ok())
        .unwrap_or(port.saturating_add(1));
    let id = txt.get("id").cloned().unwrap_or_else(|| instance.clone());
    let name = txt.get("name").cloned().unwrap_or_else(|| instance.clone());
    let version = txt.get("v").cloned().unwrap_or_default();
    let caps = txt.get("caps").map(|c| parse_caps(c)).unwrap_or_default();
    Some(HostAnnouncement {
        name,
        host: txt.get("host").cloned().unwrap_or_default(),
        port,
        session_port,
        id,
        version,
        capabilities: caps,
    })
}

fn parse_caps(raw: &str) -> HostCapabilities {
    let mut caps = HostCapabilities::default();
    for cap in raw.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        match cap {
            "keyboard" => caps.keyboard = true,
            "pointer" => caps.pointer = true,
            "desktop_view" => caps.desktop_view = true,
            "displays" => caps.displays = true,
            "audio_out" => caps.audio_out = true,
            "mic_in" => caps.mic_in = true,
            "frame_stream" => caps.frame_stream = true,
            "brightness" => caps.brightness = true,
            _ => {}
        }
    }
    caps
}

fn txt_records(msg: &[u8]) -> HashMap<String, String> {
    let mut out = HashMap::new();
    for rr in dns_records(msg) {
        if rr.kind != 16 {
            continue;
        }
        let mut pos = 0usize;
        while pos < rr.data.len() {
            let len = rr.data[pos] as usize;
            pos += 1;
            if pos + len > rr.data.len() {
                break;
            }
            let entry = String::from_utf8_lossy(&rr.data[pos..pos + len]);
            pos += len;
            if let Some((k, v)) = entry.split_once('=') {
                out.insert(k.to_ascii_lowercase(), v.to_string());
            }
        }
    }
    out
}

struct DnsRecord<'a> {
    kind: u16,
    data: &'a [u8],
}

fn dns_records(msg: &[u8]) -> Vec<DnsRecord<'_>> {
    if msg.len() < 12 || msg[2] & 0x80 == 0 {
        return Vec::new();
    }
    let count = |i: usize| u16::from_be_bytes([msg[i], msg[i + 1]]) as usize;
    let (questions, records) = (count(4), count(6) + count(8) + count(10));
    let mut pos = 12;
    for _ in 0..questions {
        let Some((_, next)) = dns_name(msg, pos) else {
            return Vec::new();
        };
        pos = next + 4;
    }
    let mut out = Vec::new();
    for _ in 0..records {
        let Some((_, next)) = dns_name(msg, pos) else {
            break;
        };
        let Some(kind) = msg
            .get(next..next + 2)
            .map(|b| u16::from_be_bytes([b[0], b[1]]))
        else {
            break;
        };
        let Some(len) = msg
            .get(next + 8..next + 10)
            .map(|b| u16::from_be_bytes([b[0], b[1]]) as usize)
        else {
            break;
        };
        let data_start = next + 10;
        let Some(data_end) = data_start.checked_add(len).filter(|&e| e <= msg.len()) else {
            break;
        };
        out.push(DnsRecord {
            kind,
            data: &msg[data_start..data_end],
        });
        pos = data_end;
    }
    out
}

fn dns_name(msg: &[u8], mut pos: usize) -> Option<(Vec<String>, usize)> {
    let mut labels = Vec::new();
    let mut end = None;
    for _ in 0..64 {
        let len = *msg.get(pos)? as usize;
        if len == 0 {
            return Some((labels, end.unwrap_or(pos + 1)));
        }
        if len & 0xC0 == 0xC0 {
            let ptr = ((len & 0x3F) << 8) | *msg.get(pos + 1)? as usize;
            end.get_or_insert(pos + 2);
            pos = ptr;
            continue;
        }
        labels.push(String::from_utf8_lossy(msg.get(pos + 1..pos + 1 + len)?).into_owned());
        pos += 1 + len;
    }
    None
}

pub fn mdns_query(service: &str) -> Vec<u8> {
    crate::discovery::mdns_query(service)
}

pub fn service_error(msg: impl Into<String>) -> Error {
    Error::Protocol(msg.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::UdpSocket;
    use std::sync::atomic::AtomicBool;
    use std::sync::Arc;
    use std::thread;

    #[test]
    fn parses_caps() {
        let caps = parse_caps("keyboard,pointer,desktop_view");
        assert!(caps.keyboard);
        assert!(caps.pointer);
        assert!(caps.desktop_view);
        assert!(!caps.audio_out);
    }

    #[test]
    fn discovery_can_be_cancelled_before_timeout() {
        let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
        socket
            .set_read_timeout(Some(Duration::from_millis(20)))
            .unwrap();
        let cancel = Arc::new(AtomicBool::new(false));
        let stop = cancel.clone();
        let canceller = thread::spawn(move || {
            thread::sleep(Duration::from_millis(60));
            stop.store(true, Ordering::Relaxed);
        });

        let started = Instant::now();
        let hosts = collect_responses(&socket, Duration::from_secs(5), &cancel).unwrap();
        canceller.join().unwrap();

        assert!(hosts.is_empty());
        assert!(started.elapsed() < Duration::from_secs(1));
    }

    #[test]
    fn stops_at_the_first_accepted_host() {
        let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
        socket
            .set_read_timeout(Some(Duration::from_millis(20)))
            .unwrap();
        let sender = UdpSocket::bind("127.0.0.1:0").unwrap();
        let to = socket.local_addr().unwrap();
        sender.send_to(&reply("one", "Desk", 8765), to).unwrap();
        sender.send_to(&reply("two", "Shelf", 8765), to).unwrap();

        let mut seen = Vec::new();
        let started = Instant::now();
        collect_hosts(
            &socket,
            Duration::from_secs(5),
            &AtomicBool::new(false),
            |host| {
                seen.push(host.name);
                true
            },
        )
        .unwrap();

        assert_eq!(seen, vec!["Desk".to_string()]);
        assert!(started.elapsed() < Duration::from_secs(1));
    }

    #[test]
    fn skips_rejected_hosts_and_keeps_looking() {
        let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
        socket
            .set_read_timeout(Some(Duration::from_millis(20)))
            .unwrap();
        let sender = UdpSocket::bind("127.0.0.1:0").unwrap();
        let to = socket.local_addr().unwrap();
        sender.send_to(&reply("self", "Here", 8765), to).unwrap();
        sender.send_to(&reply("other", "Desk", 8765), to).unwrap();

        let mut seen = Vec::new();
        collect_hosts(
            &socket,
            Duration::from_secs(5),
            &AtomicBool::new(false),
            |host| {
                seen.push(host.name.clone());
                host.name == "Desk"
            },
        )
        .unwrap();

        assert_eq!(seen, vec!["Here".to_string(), "Desk".to_string()]);
    }

    /// One mDNS reply: a PTR answer for the service and its TXT record.
    fn reply(id: &str, name: &str, port: u16) -> Vec<u8> {
        let mut packet = vec![0, 0, 0x84, 0, 0, 0, 0, 1, 0, 0, 0, 1];
        let instance = format!("{id}.{SERVICE_TYPE}");
        let mut ptr = Vec::new();
        encode_name(&mut ptr, &instance);
        encode_name(&mut packet, SERVICE_TYPE);
        packet.extend_from_slice(&[0, 12, 0, 1, 0, 0, 0, 120]);
        packet.extend_from_slice(&(ptr.len() as u16).to_be_bytes());
        packet.extend_from_slice(&ptr);

        let mut txt = Vec::new();
        for entry in [format!("id={id}"), format!("name={name}"), format!("port={port}")] {
            txt.push(entry.len() as u8);
            txt.extend_from_slice(entry.as_bytes());
        }
        encode_name(&mut packet, &instance);
        packet.extend_from_slice(&[0, 16, 0, 1, 0, 0, 0, 120]);
        packet.extend_from_slice(&(txt.len() as u16).to_be_bytes());
        packet.extend_from_slice(&txt);
        packet
    }

    fn encode_name(out: &mut Vec<u8>, name: &str) {
        for label in name.trim_end_matches('.').split('.') {
            out.push(label.len() as u8);
            out.extend_from_slice(label.as_bytes());
        }
        out.push(0);
    }
}
