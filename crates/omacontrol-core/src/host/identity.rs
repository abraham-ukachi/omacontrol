use base64::{engine::general_purpose::STANDARD as B64, Engine};
use rcgen::{CertificateParams, DnType, KeyPair, PKCS_ED25519};
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::ring::default_provider;
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::server::WebPkiClientVerifier;
use rustls::{ClientConfig, DigitallySignedStruct, SignatureScheme};
use rustls::{RootCertStore, ServerConfig};
use rustls_pemfile::{certs, private_key};
use serde::{Deserialize, Serialize};
use std::io::{BufReader, Cursor};
use std::sync::Arc;

use crate::{Error, Result};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostIdentity {
    pub id: String,
    pub cert_pem: String,
    pub key_pem: String,
}

impl HostIdentity {
    pub fn generate(name: &str) -> Result<Self> {
        let key_pair = KeyPair::generate_for(&PKCS_ED25519)
            .map_err(|e| Error::Protocol(format!("host key: {e}")))?;
        let mut params = CertificateParams::new(vec![name.to_string()])
            .map_err(|e| Error::Protocol(format!("host cert: {e}")))?;
        params
            .distinguished_name
            .push(DnType::CommonName, name.to_string());
        let cert = params
            .self_signed(&key_pair)
            .map_err(|e| Error::Protocol(format!("host cert: {e}")))?;
        let cert_pem = cert.pem();
        let key_pem = key_pair.serialize_pem();
        let id = fingerprint(cert.der().as_ref());
        Ok(Self {
            id,
            cert_pem,
            key_pem,
        })
    }
}

pub fn pairing_server_config(identity: &HostIdentity) -> crate::Result<Arc<ServerConfig>> {
    let cert = certs(&mut Cursor::new(identity.cert_pem.as_bytes()))
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(|e| crate::Error::Protocol(format!("host cert: {e}")))?;
    let key = private_key(&mut BufReader::new(identity.key_pem.as_bytes()))
        .map_err(|e| crate::Error::Protocol(format!("host key: {e}")))?
        .ok_or_else(|| crate::Error::Protocol("host key missing".into()))?;
    let provider = Arc::new(default_provider());
    let config = ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|e| crate::Error::Protocol(format!("TLS versions: {e}")))?
        .with_no_client_auth()
        .with_single_cert(cert, key)
        .map_err(|e| crate::Error::Protocol(format!("TLS identity: {e}")))?;
    Ok(Arc::new(config))
}

pub fn session_server_config(
    identity: &HostIdentity,
    client_certs_pem: &[String],
) -> crate::Result<Arc<ServerConfig>> {
    let mut roots = RootCertStore::empty();
    // With no phone paired, the host's own certificate is the only anchor: no phone holds
    // its key, so every phone's certificate is refused during the handshake with a TLS
    // alert the phone can read as "not paired", instead of a silent hang-up.
    let anchors: Vec<String> = if client_certs_pem.is_empty() {
        vec![identity.cert_pem.clone()]
    } else {
        client_certs_pem.to_vec()
    };
    for pem in &anchors {
        let parsed = certs(&mut Cursor::new(pem.as_bytes()))
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(|e| crate::Error::Protocol(format!("client cert: {e}")))?;
        for cert in parsed {
            roots
                .add(cert)
                .map_err(|e| crate::Error::Protocol(format!("client cert: {e}")))?;
        }
    }
    let verifier = WebPkiClientVerifier::builder(Arc::new(roots))
        .build()
        .map_err(|e| crate::Error::Protocol(format!("client verifier: {e}")))?;
    let cert = certs(&mut Cursor::new(identity.cert_pem.as_bytes()))
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(|e| crate::Error::Protocol(format!("host cert: {e}")))?;
    let key = private_key(&mut BufReader::new(identity.key_pem.as_bytes()))
        .map_err(|e| crate::Error::Protocol(format!("host key: {e}")))?
        .ok_or_else(|| crate::Error::Protocol("host key missing".into()))?;
    let config = ServerConfig::builder_with_provider(Arc::new(default_provider()))
        .with_safe_default_protocol_versions()
        .map_err(|e| crate::Error::Protocol(format!("TLS versions: {e}")))?
        .with_client_cert_verifier(verifier)
        .with_single_cert(cert, key)
        .map_err(|e| crate::Error::Protocol(format!("TLS identity: {e}")))?;
    Ok(Arc::new(config))
}

#[derive(Debug)]
struct PinnedHostVerifier {
    cert_der: CertificateDer<'static>,
    provider: Arc<rustls::crypto::CryptoProvider>,
}

impl ServerCertVerifier for PinnedHostVerifier {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> std::result::Result<ServerCertVerified, rustls::Error> {
        if end_entity.as_ref() != self.cert_der.as_ref() {
            return Err(rustls::Error::General(
                "host certificate fingerprint mismatch".into(),
            ));
        }
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> std::result::Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls12_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> std::result::Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.provider
            .signature_verification_algorithms
            .supported_schemes()
    }
}

#[derive(Debug)]
struct AnyHostVerifier(Arc<rustls::crypto::CryptoProvider>);

impl ServerCertVerifier for AnyHostVerifier {
    fn verify_server_cert(
        &self,
        _end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> std::result::Result<ServerCertVerified, rustls::Error> {
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> std::result::Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls12_signature(
            message,
            cert,
            dss,
            &self.0.signature_verification_algorithms,
        )
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> std::result::Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(
            message,
            cert,
            dss,
            &self.0.signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.0.signature_verification_algorithms.supported_schemes()
    }
}

pub fn pairing_client_config() -> crate::Result<Arc<ClientConfig>> {
    let provider = Arc::new(default_provider());
    let verifier = AnyHostVerifier(provider.clone());
    let config = ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|e| crate::Error::Protocol(format!("TLS versions: {e}")))?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(verifier))
        .with_no_client_auth();
    Ok(Arc::new(config))
}

pub fn session_client_config(
    client_identity: &HostIdentity,
    host_cert_pem: &str,
) -> crate::Result<Arc<ClientConfig>> {
    let mut host_certs = certs(&mut Cursor::new(host_cert_pem.as_bytes()))
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(|e| crate::Error::Protocol(format!("host cert: {e}")))?;
    let host_cert = host_certs
        .pop()
        .ok_or_else(|| crate::Error::Protocol("host cert missing".into()))?;
    let client_certs = certs(&mut Cursor::new(client_identity.cert_pem.as_bytes()))
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(|e| crate::Error::Protocol(format!("client cert: {e}")))?;
    let client_key = private_key(&mut BufReader::new(client_identity.key_pem.as_bytes()))
        .map_err(|e| crate::Error::Protocol(format!("client key: {e}")))?
        .ok_or_else(|| crate::Error::Protocol("client key missing".into()))?;
    let provider = Arc::new(default_provider());
    let verifier = PinnedHostVerifier {
        cert_der: host_cert,
        provider: provider.clone(),
    };
    let config = ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|e| crate::Error::Protocol(format!("TLS versions: {e}")))?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(verifier))
        .with_client_auth_cert(client_certs, client_key)
        .map_err(|e| crate::Error::Protocol(format!("TLS client identity: {e}")))?;
    Ok(Arc::new(config))
}

/// The fingerprint of the first certificate in a PEM block, as [`fingerprint`] gives it for
/// the DER bytes. `None` when the PEM holds no certificate.
pub fn cert_pem_fingerprint(pem: &str) -> Option<String> {
    certs(&mut Cursor::new(pem.as_bytes()))
        .next()
        .and_then(|cert| cert.ok())
        .map(|cert| fingerprint(cert.as_ref()))
}

pub fn fingerprint(der: &[u8]) -> String {
    let digest = ring::digest::digest(&ring::digest::SHA256, der);
    B64.encode(digest.as_ref())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_identity() {
        let id = HostIdentity::generate("OmaControl Host").unwrap();
        assert!(!id.id.is_empty());
        assert!(id.cert_pem.contains("BEGIN CERTIFICATE"));
        assert!(id.key_pem.contains("BEGIN PRIVATE KEY"));
    }

    #[test]
    fn builds_pairing_and_mutual_tls_configs() {
        let host = HostIdentity::generate("OmaControl Host").unwrap();
        let client = HostIdentity::generate("OmaControl Phone").unwrap();
        assert!(pairing_server_config(&host).is_ok());
        assert!(pairing_client_config().is_ok());
        assert!(session_server_config(&host, std::slice::from_ref(&client.cert_pem)).is_ok());
        assert!(session_client_config(&client, &host.cert_pem).is_ok());
        // No phone paired yet still gives a config (one that refuses every phone).
        assert!(session_server_config(&host, &[]).is_ok());
    }

    #[test]
    fn pem_fingerprint_matches_the_identity_id() {
        let phone = HostIdentity::generate("OmaControl Phone").unwrap();
        assert_eq!(cert_pem_fingerprint(&phone.cert_pem).as_deref(), Some(phone.id.as_str()));
        assert_eq!(cert_pem_fingerprint("not a cert"), None);
    }
}
