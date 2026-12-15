use std::io;
use std::net::{Ipv4Addr, SocketAddrV4, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use omacontrol_core::host::{HostAnnouncement, SERVICE_TYPE};
use socket2::{Domain, Protocol, Socket, Type};

const MDNS_GROUP: Ipv4Addr = Ipv4Addr::new(224, 0, 0, 251);
const MDNS_PORT: u16 = 5353;

pub fn spawn(announcement: HostAnnouncement) -> Arc<AtomicBool> {
    let stop = Arc::new(AtomicBool::new(false));
    let flag = stop.clone();
    thread::spawn(move || {
        let socket = match bind_mdns_socket() {
            Ok(socket) => socket,
            Err(error) => {
                log::warn!("host mdns: could not listen for LAN discovery: {error}");
                return;
            }
        };
        let _ = socket.set_read_timeout(Some(Duration::from_millis(250)));
        let _ = socket.set_multicast_loop_v4(false);
        let packet = response_packet(&announcement);
        let to = (MDNS_GROUP, MDNS_PORT);
        let _ = socket.send_to(&packet, to);
        let mut buf = [0u8; 1500];
        while !flag.load(Ordering::Relaxed) {
            if let Ok((n, from)) = socket.recv_from(&mut buf) {
                if is_query_for_service(&buf[..n], SERVICE_TYPE) {
                    let _ = socket.send_to(&packet, from);
                    let _ = socket.send_to(&packet, to);
                }
            }
        }
    });
    stop
}

fn bind_mdns_socket() -> io::Result<UdpSocket> {
    let socket = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
    socket.set_reuse_address(true)?;
    socket.set_reuse_port(true)?;
    socket.bind(&SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, MDNS_PORT).into())?;
    socket.join_multicast_v4(&MDNS_GROUP, &Ipv4Addr::UNSPECIFIED)?;
    Ok(socket.into())
}

fn is_query_for_service(msg: &[u8], service: &str) -> bool {
    if msg.len() < 12 || msg[2] & 0x80 != 0 {
        return false;
    }
    let qd = u16::from_be_bytes([msg[4], msg[5]]) as usize;
    let mut pos = 12;
    for _ in 0..qd {
        let Some((labels, next)) = name_at(msg, pos) else {
            return false;
        };
        let qname = labels.join(".");
        if qname.eq_ignore_ascii_case(service) {
            return true;
        }
        pos = next + 4;
    }
    false
}

fn response_packet(a: &HostAnnouncement) -> Vec<u8> {
    let mut p = vec![0u8; 12];
    // response, authoritative
    p[2] = 0x84;
    p[3] = 0x00;
    // 1 answer
    p[6] = 0;
    p[7] = 1;

    encode_name(&mut p, SERVICE_TYPE);
    p.extend_from_slice(&12u16.to_be_bytes()); // PTR
    p.extend_from_slice(&1u16.to_be_bytes()); // IN
    p.extend_from_slice(&120u32.to_be_bytes()); // TTL
    let instance = format!("{}.{}", a.id, SERVICE_TYPE);
    let mut rdata = Vec::new();
    encode_name(&mut rdata, &instance);
    p.extend_from_slice(&(rdata.len() as u16).to_be_bytes());
    p.extend_from_slice(&rdata);

    // additional TXT record
    p[10] = 0;
    p[11] = 1;
    encode_name(&mut p, &instance);
    p.extend_from_slice(&16u16.to_be_bytes()); // TXT
    p.extend_from_slice(&1u16.to_be_bytes());
    p.extend_from_slice(&120u32.to_be_bytes());
    let caps = [
        a.capabilities.keyboard.then_some("keyboard"),
        a.capabilities.pointer.then_some("pointer"),
        a.capabilities.desktop_view.then_some("desktop_view"),
        a.capabilities.displays.then_some("displays"),
        a.capabilities.audio_out.then_some("audio_out"),
        a.capabilities.mic_in.then_some("mic_in"),
        a.capabilities.frame_stream.then_some("frame_stream"),
        a.capabilities.brightness.then_some("brightness"),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(",");
    let txt = [
        format!("id={}", a.id),
        format!("name={}", a.name),
        format!("port={}", a.port),
        format!("sport={}", a.session_port),
        format!("v={}", a.version),
        format!("caps={caps}"),
    ];
    let mut txt_data = Vec::new();
    for entry in txt {
        let bytes = entry.as_bytes();
        txt_data.push(bytes.len().min(255) as u8);
        txt_data.extend_from_slice(&bytes[..bytes.len().min(255)]);
    }
    p.extend_from_slice(&(txt_data.len() as u16).to_be_bytes());
    p.extend_from_slice(&txt_data);
    p
}

fn encode_name(out: &mut Vec<u8>, name: &str) {
    for label in name.trim_end_matches('.').split('.') {
        let b = label.as_bytes();
        out.push(b.len().min(63) as u8);
        out.extend_from_slice(&b[..b.len().min(63)]);
    }
    out.push(0);
}

fn name_at(msg: &[u8], mut pos: usize) -> Option<(Vec<String>, usize)> {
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

#[cfg(test)]
mod tests {
    use super::*;
    use omacontrol_core::host::HostCapabilities;

    #[test]
    fn recognizes_discovery_queries_for_omacontrol() {
        let mut query = vec![0u8; 12];
        query[5] = 1;
        encode_name(&mut query, SERVICE_TYPE);
        query.extend_from_slice(&[0, 12, 0x80, 1]);

        assert!(is_query_for_service(&query, SERVICE_TYPE));
        assert!(!is_query_for_service(&query, "_other._tcp.local"));
    }

    #[test]
    fn builds_response_packet() {
        let a = HostAnnouncement {
            name: "Desk".into(),
            host: "192.168.1.2".into(),
            port: 8765,
            session_port: 8766,
            id: "host1".into(),
            version: "0.1.0".into(),
            capabilities: HostCapabilities {
                keyboard: true,
                ..Default::default()
            },
        };
        let p = response_packet(&a);
        assert!(p.len() > 40);
        assert_eq!(p[2] & 0x80, 0x80);
    }
}
