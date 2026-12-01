use base64::{engine::general_purpose::STANDARD as B64, Engine};
use rcgen::{CertificateParams, DnType, KeyPair, PKCS_ED25519};
use serde::{Deserialize, Serialize};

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
}
