use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use omacontrol_core::host::{HostIdentity, PairedDevice};
use serde::{Deserialize, Serialize};

const FILE: &str = "host.json";
const BACKUP: &str = "host.json.bak";
const TEMP: &str = "host.json.tmp";

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct HostStore {
    pub identity: Option<HostIdentity>,
    #[serde(default)]
    pub paired: Vec<PairedDevice>,
    #[serde(skip)]
    path: PathBuf,
}

impl HostStore {
    pub fn load(dir: &Path) -> Self {
        let path = dir.join(FILE);
        let backup = dir.join(BACKUP);
        let read = |p: &Path| {
            fs::read_to_string(p)
                .ok()
                .and_then(|s| serde_json::from_str::<HostStore>(&s).ok())
        };
        let mut store = read(&path).or_else(|| read(&backup)).unwrap_or_default();
        store.path = path;
        store
    }

    pub fn save(&self) -> std::io::Result<()> {
        let dir = self.path.parent().unwrap_or(Path::new(""));
        if !dir.as_os_str().is_empty() {
            fs::create_dir_all(dir)?;
        }
        let json = serde_json::to_string_pretty(self).map_err(std::io::Error::other)?;
        let temp = dir.join(TEMP);
        {
            let mut file = fs::File::create(&temp)?;
            file.write_all(json.as_bytes())?;
            file.sync_all()?;
        }
        if self.path.exists() {
            fs::rename(&self.path, dir.join(BACKUP))?;
        }
        fs::rename(&temp, &self.path)?;
        Ok(())
    }

    pub fn upsert_paired(&mut self, device: PairedDevice) {
        if let Some(old) = self.paired.iter_mut().find(|d| d.device_id == device.device_id) {
            *old = device;
        } else {
            self.paired.push(device);
        }
    }

    pub fn revoke(&mut self, device_id: &str) -> bool {
        let before = self.paired.len();
        self.paired.retain(|d| d.device_id != device_id);
        self.paired.len() != before
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn dir() -> PathBuf {
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let dir = std::env::temp_dir().join(format!("omacontrol-host-{}-{nanos}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn saves_and_loads() {
        let dir = dir();
        let mut store = HostStore::load(&dir);
        store.upsert_paired(PairedDevice {
            device_id: "d1".into(),
            device_name: "Phone".into(),
            client_cert_pem: "cert".into(),
            paired_at_unix: 1,
        });
        store.save().unwrap();
        let loaded = HostStore::load(&dir);
        assert_eq!(loaded.paired.len(), 1);
        let _ = fs::remove_dir_all(dir);
    }
}
