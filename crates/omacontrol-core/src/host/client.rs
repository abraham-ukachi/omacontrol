use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

use rustls::pki_types::ServerName;
use rustls::{ClientConnection, StreamOwned};
use serde::Deserialize;

use crate::host::{
    pairing_client_config, read_json, session_client_config, write_json, HostAnnouncement,
    HostCommand, HostEvent, HostIdentity, PairAccept, PairRequest, SessionHello, SessionWelcome,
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

impl HostSession {
    pub fn ping(&mut self) -> Result<()> {
        write_json(&mut self.stream, &HostCommand::Ping)?;
        match read_json(&mut self.stream)? {
            HostEvent::Pong => Ok(()),
            HostEvent::Error { message } => Err(Error::Protocol(message)),
            HostEvent::Closed { reason } => {
                Err(Error::Protocol(format!("session closed: {reason}")))
            }
        }
    }

    pub fn close(mut self) -> Result<()> {
        write_json(&mut self.stream, &HostCommand::Close)?;
        match read_json(&mut self.stream)? {
            HostEvent::Closed { .. } => Ok(()),
            HostEvent::Pong => Err(Error::Protocol("unexpected Pong while closing".into())),
            HostEvent::Error { message } => Err(Error::Protocol(message)),
        }
    }
}

pub fn open_host_session(
    host: &HostAnnouncement,
    identity: &HostIdentity,
    host_cert_pem: &str,
    device_id: &str,
) -> Result<HostSession> {
    let stream = connect(&host.host, host.session_port)?;
    let config = session_client_config(identity, host_cert_pem)?;
    let server_name = ServerName::try_from("omacontrol-host")
        .map_err(|e| Error::Protocol(format!("host TLS name: {e}")))?;
    let connection =
        ClientConnection::new(config, server_name).map_err(|e| Error::Protocol(e.to_string()))?;
    let mut stream = StreamOwned::new(connection, stream);
    write_json(
        &mut stream,
        &SessionHello {
            device_id: device_id.to_string(),
            protocol: 1,
        },
    )?;
    let welcome: SessionWelcome = read_json(&mut stream)?;
    Ok(HostSession { stream, welcome })
}

fn connect(host: &str, port: u16) -> Result<TcpStream> {
    let addresses = (host, port)
        .to_socket_addrs()
        .map_err(|e| Error::Protocol(format!("host address: {e}")))?;
    let mut last = None;
    for address in addresses {
        match TcpStream::connect_timeout(&address, Duration::from_secs(5)) {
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
