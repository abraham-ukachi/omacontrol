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
    /// Sessions the host ended (revoked or disconnected), by session id, with the reason
    /// their connection tells the phone before it closes.
    pub ended: HashMap<String, String>,
    /// When each paired phone last had a session, by device id.
    pub last_seen: HashMap<String, u64>,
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

    /// Forgets the phone and ends every live connection it has. Its certificate is gone
    /// from `paired`, so the next connection fails the TLS handshake.
    pub fn revoke(&mut self, device_id: &str) -> bool {
        self.end_sessions(device_id, omacontrol_core::host::CLOSED_REVOKED);
        self.last_seen.remove(device_id);
        if self.pending.as_ref().is_some_and(|p| p.device_id == device_id) {
            self.pending = None;
        }
        self.paired.remove(device_id).is_some()
    }

    /// Ends every live connection of the phone (control, desktop feed, audio, mic) and
    /// keeps the pairing. Returns how many connections were ended.
    pub fn disconnect(&mut self, device_id: &str) -> usize {
        self.end_sessions(device_id, omacontrol_core::host::CLOSED_DISCONNECTED)
    }

    fn end_sessions(&mut self, device_id: &str, reason: &str) -> usize {
        let ids: Vec<String> = self
            .sessions
            .values()
            .filter(|s| s.device_id == device_id)
            .map(|s| s.id.clone())
            .collect();
        for id in &ids {
            self.sessions.remove(id);
            self.ended.insert(id.clone(), reason.to_string());
        }
        if !ids.is_empty() {
            self.last_seen.insert(device_id.to_string(), now_unix());
        }
        ids.len()
    }

    /// Whether the phone has a live connection right now.
    pub fn connected(&self, device_id: &str) -> bool {
        self.sessions.values().any(|s| s.device_id == device_id)
    }

    /// Why the host ended this session, once; `None` while it is live or when the phone
    /// itself hung up.
    pub fn take_end_reason(&mut self, session_id: &str) -> Option<String> {
        self.ended.remove(session_id)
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
        self.last_seen.insert(session.device_id.clone(), session.started_at_unix);
        self.sessions.insert(id.clone(), session);
        self.sessions.get(&id)
    }

    pub fn close_session(&mut self, id: &str) -> bool {
        self.ended.remove(id);
        match self.sessions.remove(id) {
            Some(session) => {
                self.last_seen.insert(session.device_id, now_unix());
                true
            }
            None => false,
        }
    }
}

pub(crate) fn now_unix() -> u64 {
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
        assert_eq!(state.take_end_reason("s1").as_deref(), Some(omacontrol_core::host::CLOSED_REVOKED));
        // A revoked phone cannot open a session until it pairs again.
        assert!(state.open_session("s2".into(), "dev1".into(), "Phone".into()).is_none());
    }

    #[test]
    fn disconnect_keeps_the_pairing() {
        let mut state = HostState::new(HostCapabilities::default());
        let code = state.begin_pairing("dev1".into(), "Phone".into(), "cert".into());
        state.approve_pairing(&code).unwrap();
        state.open_session("s1".into(), "dev1".into(), "Phone".into()).unwrap();
        state.open_session("s2".into(), "dev1".into(), "Phone".into()).unwrap();
        assert!(state.connected("dev1"));
        assert_eq!(state.disconnect("dev1"), 2);
        assert!(!state.connected("dev1"));
        assert!(state.paired.contains_key("dev1"));
        assert!(state.last_seen.contains_key("dev1"));
        assert_eq!(
            state.take_end_reason("s2").as_deref(),
            Some(omacontrol_core::host::CLOSED_DISCONNECTED)
        );
    }
}
