use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

use omacontrol_core::host::{HostCapabilities, PairedDevice, PendingPairing};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionInfo {
    pub id: String,
    pub device_id: String,
    pub device_name: String,
    pub started_at_unix: u64,
}

#[derive(Debug, Default)]
pub struct HostState {
    pub host_name: String,
    pub capabilities: HostCapabilities,
    pub paired: HashMap<String, PairedDevice>,
    pub pending: Option<PendingPairing>,
    pub sessions: HashMap<String, SessionInfo>,
}

impl HostState {
    pub fn new(capabilities: HostCapabilities) -> Self {
        Self {
            host_name: "Omarchy".into(),
            capabilities,
            ..Self::default()
        }
    }

    pub fn begin_pairing(&mut self, device_id: String, device_name: String, client_cert_pem: String) -> String {
        let code = omacontrol_core::host::generate_code();
        self.pending = Some(PendingPairing {
            code: code.clone(),
            device_id,
            device_name,
            client_cert_pem,
        });
        code
    }

    pub fn approve_pairing(&mut self, code: &str) -> Option<PairedDevice> {
        let pending = self.pending.as_ref()?;
        if !omacontrol_core::host::verify_code(&pending.code, code) {
            return None;
        }
        let pending = self.pending.take()?;
        let device = PairedDevice {
            device_id: pending.device_id.clone(),
            device_name: pending.device_name,
            client_cert_pem: pending.client_cert_pem,
            paired_at_unix: now_unix(),
        };
        self.paired.insert(device.device_id.clone(), device.clone());
        Some(device)
    }

    pub fn revoke(&mut self, device_id: &str) -> bool {
        self.sessions.retain(|_, s| s.device_id != device_id);
        self.paired.remove(device_id).is_some()
    }

    pub fn open_session(&mut self, id: String, device_id: String, device_name: String) -> Option<&SessionInfo> {
        if !self.paired.contains_key(&device_id) {
            return None;
        }
        let session = SessionInfo {
            id: id.clone(),
            device_id,
            device_name,
            started_at_unix: now_unix(),
        };
        self.sessions.insert(id.clone(), session);
        self.sessions.get(&id)
    }

    pub fn close_session(&mut self, id: &str) -> bool {
        self.sessions.remove(id).is_some()
    }
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use omacontrol_core::host::HostCapabilities;

    #[test]
    fn pairing_requires_matching_code() {
        let mut state = HostState::new(HostCapabilities::default());
        let code = state.begin_pairing("dev1".into(), "Phone".into(), "cert".into());
        assert!(state.approve_pairing("000000").is_none() || code == "000000");
        let paired = state.approve_pairing(&code).unwrap();
        assert_eq!(paired.device_id, "dev1");
        assert!(state.paired.contains_key("dev1"));
    }

    #[test]
    fn revoke_closes_sessions() {
        let mut state = HostState::new(HostCapabilities::default());
        let code = state.begin_pairing("dev1".into(), "Phone".into(), "cert".into());
        state.approve_pairing(&code).unwrap();
        state.open_session("s1".into(), "dev1".into(), "Phone".into()).unwrap();
        assert!(state.revoke("dev1"));
        assert!(state.sessions.is_empty());
        assert!(state.paired.is_empty());
    }
}
