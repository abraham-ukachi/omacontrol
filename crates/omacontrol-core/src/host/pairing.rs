use rand::Rng;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairedDevice {
    pub device_id: String,
    pub device_name: String,
    pub client_cert_pem: String,
    pub paired_at_unix: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingPairing {
    pub code: String,
    pub device_id: String,
    pub device_name: String,
    pub client_cert_pem: String,
}

pub fn generate_code() -> String {
    let n: u32 = rand::thread_rng().gen_range(0..1_000_000);
    format!("{n:06}")
}

pub fn verify_code(expected: &str, got: &str) -> bool {
    let a = expected.trim();
    let b = got.trim();
    a.len() == b.len() && !a.is_empty() && constant_time_eq(a.as_bytes(), b.as_bytes())
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b) {
        diff |= x ^ y;
    }
    diff == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_six_digit_code() {
        let code = generate_code();
        assert_eq!(code.len(), 6);
        assert!(code.chars().all(|c| c.is_ascii_digit()));
    }

    #[test]
    fn verifies_code() {
        assert!(verify_code("012345", "012345"));
        assert!(!verify_code("012345", "012346"));
    }
}
