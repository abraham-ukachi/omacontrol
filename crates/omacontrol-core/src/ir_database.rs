use std::io::{Read, Take};
use std::time::Duration;

use serde::Deserialize;

use crate::{Error, Result};

const API_BASE: &str = "https://api.github.com/repos/UberGuidoZ/Flipper-IRDB/contents";
const RAW_BASE: &str = "https://raw.githubusercontent.com/UberGuidoZ/Flipper-IRDB/main";
const MAX_DIRECTORY_BYTES: usize = 2 * 1024 * 1024;
const MAX_SIGNAL_BYTES: usize = 256 * 1024;
const MAX_DIRECTORY_ENTRIES: usize = 2_000;

/// Top-level Flipper-IRDB folders OmaControl lets the browser open.
///
/// The list is explicit so the app never follows arbitrary paths from the online database.
/// `ACs` keeps the existing air-conditioner picker; the others are the AV categories.
pub const CATEGORIES: [&str; 9] = [
    "ACs",
    "Projectors",
    "SoundBars",
    "Audio_and_Video_Receivers",
    "Streaming_Devices",
    "Blu-Ray",
    "DVD_Players",
    "Cable_Boxes",
    "TVs",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub path: String,
    pub is_directory: bool,
}

#[derive(Deserialize)]
struct ApiEntry {
    name: String,
    #[serde(rename = "type")]
    kind: String,
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(8))
        .build()
}

fn read_limited(reader: impl Read, limit: usize) -> Result<String> {
    let mut bytes = Vec::new();
    let mut reader: Take<_> = reader.take((limit + 1) as u64);
    reader.read_to_end(&mut bytes)?;
    if bytes.len() > limit {
        return Err(Error::Protocol("the database response is too large".into()));
    }
    String::from_utf8(bytes)
        .map_err(|_| Error::Protocol("the database response is not valid UTF-8".into()))
}

fn get(url: &str, accept: &str, limit: usize) -> Result<String> {
    let response = agent()
        .get(url)
        .set("Accept", accept)
        .set(
            "User-Agent",
            concat!("OmaControl/", env!("CARGO_PKG_VERSION")),
        )
        .call()
        .map_err(|error| match error {
            ureq::Error::Status(code, _) => Error::Http(format!("database returned HTTP {code}")),
            ureq::Error::Transport(error) => Error::Http(error.to_string()),
        })?;
    read_limited(response.into_reader(), limit)
}

fn list_directory(path: &str) -> Result<Vec<ApiEntry>> {
    let url = format!("{API_BASE}/{}?ref=main", encode_path(path));
    let response = get(&url, "application/vnd.github+json", MAX_DIRECTORY_BYTES)?;
    let entries: Vec<ApiEntry> = serde_json::from_str(&response)?;
    if entries.len() > MAX_DIRECTORY_ENTRIES {
        return Err(Error::Protocol(
            "the database directory has too many entries".into(),
        ));
    }
    Ok(entries)
}

fn entries_for(path: &str, entries: Vec<ApiEntry>, files_only: bool) -> Vec<Entry> {
    let mut entries = entries
        .into_iter()
        .filter_map(|entry| {
            if entry.name.is_empty() || entry.name.len() > 255 {
                return None;
            }
            let is_directory = entry.kind == "dir";
            let is_ir_file =
                entry.kind == "file" && entry.name.to_ascii_lowercase().ends_with(".ir");
            if (!is_directory && !is_ir_file) || (files_only && !is_ir_file) {
                return None;
            }
            Some(Entry {
                path: format!("{path}/{}", entry.name),
                name: entry.name,
                is_directory,
            })
        })
        .collect::<Vec<_>>();
    entries.sort_by(|a, b| {
        b.is_directory.cmp(&a.is_directory).then_with(|| {
            a.name
                .to_ascii_lowercase()
                .cmp(&b.name.to_ascii_lowercase())
        })
    });
    entries
}

/// The categories the browser shows first (no network request).
pub fn categories() -> Vec<Entry> {
    CATEGORIES
        .into_iter()
        .map(|name| Entry {
            name: name.into(),
            path: name.into(),
            is_directory: true,
        })
        .collect()
}

/// Brand folders inside an allowed category (`Projectors` → `Acer`, `Epson`…).
pub fn brands(category: &str) -> Result<Vec<Entry>> {
    validate_category(category)?;
    Ok(entries_for(category, list_directory(category)?, false)
        .into_iter()
        .filter(|entry| entry.is_directory)
        .collect())
}

/// `.ir` files inside one brand folder of an allowed category.
pub fn files(category: &str, brand: &str) -> Result<Vec<Entry>> {
    validate_category(category)?;
    validate_segment(brand)?;
    let path = format!("{category}/{brand}");
    Ok(entries_for(&path, list_directory(&path)?, true))
}

/// Playable signals from a Flipper `.ir` file in any allowed category.
pub fn signals(path: &str) -> Result<Vec<crate::ir_import::Imported>> {
    validate_ir_path(path)?;
    read_signals(path)
}

fn read_signals(path: &str) -> Result<Vec<crate::ir_import::Imported>> {
    let url = format!("{RAW_BASE}/{}", encode_path(path));
    let text = get(&url, "text/plain", MAX_SIGNAL_BYTES)?;
    let signals = crate::ir_import::parse_flipper(&text)?;
    let signals = signals
        .into_iter()
        .filter(|signal| crate::ac::custom_frames(&signal.code).is_ok())
        .collect::<Vec<_>>();
    if signals.is_empty() {
        return Err(Error::Protocol(
            "this file has no infrared signals supported by OmaControl".into(),
        ));
    }
    Ok(signals)
}

pub fn ac_brands() -> Result<Vec<Entry>> {
    brands("ACs")
}

pub fn ac_files(brand: &str) -> Result<Vec<Entry>> {
    files("ACs", brand)
}

pub fn ac_signals(path: &str) -> Result<Vec<crate::ir_import::Imported>> {
    validate_ir_path(path)?;
    if !path.starts_with("ACs/") {
        return Err(Error::Protocol("invalid AC database file path".into()));
    }
    read_signals(path)
}

fn validate_category(category: &str) -> Result<()> {
    if CATEGORIES.contains(&category) {
        Ok(())
    } else {
        Err(Error::Protocol("unknown IR database category".into()))
    }
}

fn validate_segment(segment: &str) -> Result<()> {
    if segment.is_empty()
        || segment.len() > 128
        || segment == "."
        || segment == ".."
        || segment.contains(['/', '\\'])
        || segment.chars().any(char::is_control)
    {
        return Err(Error::Protocol("invalid database path".into()));
    }
    Ok(())
}

fn validate_ir_path(path: &str) -> Result<()> {
    let mut parts = path.split('/');
    let (Some(category), Some(brand), Some(filename), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err(Error::Protocol("invalid IR database file path".into()));
    };
    validate_category(category)?;
    validate_segment(brand)?;
    validate_segment(filename)?;
    if !filename.to_ascii_lowercase().ends_with(".ir") {
        return Err(Error::Protocol(
            "only Flipper .ir files can be imported".into(),
        ));
    }
    Ok(())
}

fn encode_path(path: &str) -> String {
    path.split('/')
        .map(|part| {
            let mut encoded = String::new();
            for byte in part.bytes() {
                if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) {
                    encoded.push(byte as char);
                } else {
                    encoded.push_str(&format!("%{byte:02X}"));
                }
            }
            encoded
        })
        .collect::<Vec<_>>()
        .join("/")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn api_entry(name: &str, kind: &str) -> ApiEntry {
        ApiEntry {
            name: name.into(),
            kind: kind.into(),
        }
    }

    #[test]
    fn directory_entries_include_brands_and_supported_ir_files_only() {
        let entries = entries_for(
            "ACs",
            vec![
                api_entry("README.md", "file"),
                api_entry("Zeta", "dir"),
                api_entry("ac.ir", "file"),
                api_entry("alpha", "dir"),
                api_entry("other.bin", "file"),
            ],
            false,
        );
        assert_eq!(
            entries
                .iter()
                .map(|entry| entry.name.as_str())
                .collect::<Vec<_>>(),
            ["alpha", "Zeta", "ac.ir"]
        );
        assert_eq!(entries[0].path, "ACs/alpha");
        assert!(entries[0].is_directory);
        assert!(!entries[2].is_directory);
    }

    #[test]
    fn categories_cover_ac_and_av_folders() {
        let names: Vec<_> = categories().into_iter().map(|entry| entry.name).collect();
        assert_eq!(
            names,
            [
                "ACs",
                "Projectors",
                "SoundBars",
                "Audio_and_Video_Receivers",
                "Streaming_Devices",
                "Blu-Ray",
                "DVD_Players",
                "Cable_Boxes",
                "TVs",
            ]
        );
        assert!(categories().iter().all(|entry| entry.is_directory && entry.path == entry.name));
    }

    #[test]
    fn encodes_path_segments_without_changing_separators() {
        assert_eq!(
            encode_path("ACs/Lifetime Air/A model (1).ir"),
            "ACs/Lifetime%20Air/A%20model%20%281%29.ir"
        );
        assert_eq!(
            encode_path("Blu-Ray/Sony/Blu-ray #1.ir"),
            "Blu-Ray/Sony/Blu-ray%20%231.ir"
        );
    }

    #[test]
    fn accepts_allowed_categories_and_rejects_other_paths() {
        for path in [
            "ACs/Lifetime Air/model.ir",
            "Projectors/Acer/x.ir",
            "SoundBars/Sonos/beam.ir",
            "Audio_and_Video_Receivers/Denon/avr.ir",
            "Streaming_Devices/AppleTV/gen3.ir",
            "Blu-Ray/Sony/player.ir",
            "DVD_Players/Pioneer/dvd.ir",
            "Cable_Boxes/Comcast/xfinity.ir",
            "TVs/Samsung/32.ir",
        ] {
            assert!(validate_ir_path(path).is_ok(), "{path}");
        }
        for path in [
            "../README.md",
            "ACs/../README.ir",
            "ACs/GREE/file.txt",
            "Toasters/GREE/file.ir",
            "ACs/GREE/subdir/file.ir",
            "Projectors/Acer/subdir/file.ir",
            "TVs//file.ir",
        ] {
            assert!(validate_ir_path(path).is_err(), "{path}");
        }
        assert!(validate_segment("..").is_err());
        assert!(validate_category("Toasters").is_err());
        assert!(brands("Toasters").is_err());
        assert!(files("Toasters", "Acer").is_err());
        assert!(files("Projectors", "../Acer").is_err());
        assert!(ac_signals("Projectors/Acer/x.ir").is_err());
    }
}
