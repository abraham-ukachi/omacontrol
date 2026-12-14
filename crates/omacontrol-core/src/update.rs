//! Update checks: the newest OmaControl release on GitHub for the chosen channel.
//!
//! - [`Version`] parses `X.Y.Z` and `X.Y.Z-beta` and orders them the SemVer way, so a stable
//!   `1.0.0` beats `1.0.0-beta` and `0.10.0-beta` beats `0.9.16-beta`.
//! - [`Channel::Stable`] only takes releases without a pre-release suffix that GitHub doesn't
//!   mark as a prerelease; [`Channel::Beta`] takes the newest of all (stable or beta).
//! - [`fetch_releases`] reads the release list (newest first, prereleases included: GitHub's
//!   `releases/latest` skips them), and [`download_verified`] fetches an asset and checks it
//!   against the release's `SHA256SUMS`.
//!
//! The parsing and selection are pure and unit-tested; the app keeps network failures silent.

use std::cmp::Ordering;
use std::fmt;
use std::io::Read;

use serde::Deserialize;

/// The repository whose releases OmaControl updates from.
pub const REPO: &str = "abraham-ukachi/omacontrol";
/// The release list, newest first, prereleases included.
pub const RELEASES_URL: &str = "https://api.github.com/repos/abraham-ukachi/omacontrol/releases";
/// The checksum list every release ships next to its builds.
pub const SUMS_ASSET: &str = "SHA256SUMS";
/// The Linux tarball's asset name.
pub const LINUX_ASSET: &str = "omacontrol-linux-x86_64.tar.gz";

/// A release version: `major.minor.patch` and an optional pre-release suffix (`beta`).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Version {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
    /// The pre-release part after `-` (`"beta"`, `"rc.1"`), empty for a stable release.
    pub pre: String,
}

impl Version {
    /// Parses `0.11.0-beta`, `v0.11.0-beta` or `1.2.3` (build metadata after `+` is ignored).
    pub fn parse(text: &str) -> Option<Version> {
        let text = text.trim();
        let text = text.strip_prefix('v').unwrap_or(text);
        let text = text.split('+').next().unwrap_or(text);
        let (core, pre) = match text.split_once('-') {
            Some((core, pre)) if !pre.is_empty() => (core, pre),
            Some(_) => return None,
            None => (text, ""),
        };
        let mut parts = core.split('.');
        let mut number = || -> Option<u64> {
            let part = parts.next()?;
            if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            part.parse().ok()
        };
        let (major, minor, patch) = (number()?, number()?, number()?);
        if parts.next().is_some() {
            return None;
        }
        Some(Version { major, minor, patch, pre: pre.to_string() })
    }

    /// Whether this is a pre-release (`-beta`, `-rc.1`, …).
    pub fn is_prerelease(&self) -> bool {
        !self.pre.is_empty()
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)?;
        if self.is_prerelease() {
            write!(f, "-{}", self.pre)?;
        }
        Ok(())
    }
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> Ordering {
        (self.major, self.minor, self.patch)
            .cmp(&(other.major, other.minor, other.patch))
            .then_with(|| compare_pre(&self.pre, &other.pre))
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// SemVer pre-release precedence: no suffix beats any suffix; otherwise dot-separated
/// identifiers compare numerically when both are numbers, else as text, and numbers sort
/// before text.
fn compare_pre(a: &str, b: &str) -> Ordering {
    match (a.is_empty(), b.is_empty()) {
        (true, true) => return Ordering::Equal,
        (true, false) => return Ordering::Greater,
        (false, true) => return Ordering::Less,
        _ => {}
    }
    let mut left = a.split('.');
    let mut right = b.split('.');
    loop {
        match (left.next(), right.next()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(x), Some(y)) => {
                let order = match (x.parse::<u64>(), y.parse::<u64>()) {
                    (Ok(x), Ok(y)) => x.cmp(&y),
                    (Ok(_), Err(_)) => Ordering::Less,
                    (Err(_), Ok(_)) => Ordering::Greater,
                    (Err(_), Err(_)) => x.cmp(y),
                };
                if order != Ordering::Equal {
                    return order;
                }
            }
        }
    }
}

/// Which releases a build updates to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Channel {
    /// Finished releases only.
    Stable,
    /// The newest release, stable or beta.
    Beta,
}

impl Channel {
    /// Beta for a pre-release build (`0.11.0-beta`), Stable otherwise.
    pub fn default_for(version: &str) -> Channel {
        match Version::parse(version) {
            Some(v) if !v.is_prerelease() => Channel::Stable,
            _ => Channel::Beta,
        }
    }

    /// `"stable"` or `"beta"`, as the store and `~/.config/omacontrol/update-channel` keep it.
    pub fn as_str(self) -> &'static str {
        match self {
            Channel::Stable => "stable",
            Channel::Beta => "beta",
        }
    }

    pub fn parse(text: &str) -> Option<Channel> {
        match text.trim().to_ascii_lowercase().as_str() {
            "stable" => Some(Channel::Stable),
            "beta" => Some(Channel::Beta),
            _ => None,
        }
    }
}

/// One downloadable file of a release.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Asset {
    pub name: String,
    #[serde(rename = "browser_download_url")]
    pub url: String,
}

/// One GitHub release, as the API lists it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Release {
    #[serde(rename = "tag_name")]
    pub tag: String,
    #[serde(default)]
    pub draft: bool,
    #[serde(default)]
    pub prerelease: bool,
    #[serde(default)]
    pub html_url: String,
    #[serde(default)]
    pub assets: Vec<Asset>,
}

impl Release {
    /// The release's version, from its tag (`None` for a tag that isn't a version).
    pub fn version(&self) -> Option<Version> {
        Version::parse(&self.tag)
    }

    /// Whether the channel may offer this release.
    pub fn on_channel(&self, channel: Channel) -> bool {
        let Some(version) = self.version() else { return false };
        if self.draft {
            return false;
        }
        match channel {
            Channel::Beta => true,
            Channel::Stable => !self.prerelease && !version.is_prerelease(),
        }
    }

    /// The asset with this exact name.
    pub fn asset(&self, name: &str) -> Option<&Asset> {
        self.assets.iter().find(|a| a.name == name)
    }

    /// The Android build (the only `.apk` a release ships).
    pub fn apk(&self) -> Option<&Asset> {
        self.assets.iter().find(|a| a.name.ends_with(".apk"))
    }

    /// The release page, for platforms that can't install by themselves (iOS).
    pub fn page(&self) -> String {
        if self.html_url.is_empty() {
            format!("https://github.com/{REPO}/releases/tag/{}", self.tag)
        } else {
            self.html_url.clone()
        }
    }
}

/// Parses the API's release list.
pub fn parse_releases(json: &str) -> crate::Result<Vec<Release>> {
    Ok(serde_json::from_str(json)?)
}

/// The newest release the channel offers, by version (not by list order).
pub fn newest(releases: &[Release], channel: Channel) -> Option<&Release> {
    releases
        .iter()
        .filter(|r| r.on_channel(channel))
        .max_by(|a, b| a.version().cmp(&b.version()))
}

/// The release to offer a build running `current`, when one is newer.
pub fn available<'a>(current: &str, releases: &'a [Release], channel: Channel) -> Option<&'a Release> {
    let current = Version::parse(current)?;
    newest(releases, channel).filter(|r| r.version().is_some_and(|v| v > current))
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(std::time::Duration::from_secs(10))
        .timeout(std::time::Duration::from_secs(300))
        .user_agent(concat!("OmaControl/", env!("CARGO_PKG_VERSION")))
        .build()
}

/// Reads the release list from GitHub (one request; unauthenticated, so it is rate-limited
/// to 60 an hour per address, plenty for a check every few hours).
pub fn fetch_releases() -> crate::Result<Vec<Release>> {
    let body = agent()
        .get(RELEASES_URL)
        .set("Accept", "application/vnd.github+json")
        .timeout(std::time::Duration::from_secs(20))
        .call()?
        .into_string()?;
    parse_releases(&body)
}

/// Checks GitHub for a release newer than `current` on `channel`.
pub fn check(current: &str, channel: Channel) -> crate::Result<Option<Release>> {
    let releases = fetch_releases()?;
    Ok(available(current, &releases, channel).cloned())
}

/// The digest `SHA256SUMS` lists for `name` (`sha256sum`'s format: `<hex>  <name>`, with
/// an optional `*` before binary-mode names).
pub fn expected_digest(sums: &str, name: &str) -> Option<String> {
    sums.lines().find_map(|line| {
        let (digest, file) = line.trim().split_once(char::is_whitespace)?;
        let file = file.trim_start();
        let file = file.strip_prefix('*').unwrap_or(file);
        (file == name && digest.len() == 64 && digest.bytes().all(|b| b.is_ascii_hexdigit()))
            .then(|| digest.to_ascii_lowercase())
    })
}

/// The SHA-256 of `bytes`, as lowercase hex.
pub fn sha256_hex(bytes: &[u8]) -> String {
    ring::digest::digest(&ring::digest::SHA256, bytes)
        .as_ref()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Checks downloaded bytes against the release's checksum list.
pub fn verify(sums: &str, name: &str, bytes: &[u8]) -> crate::Result<()> {
    let expected = expected_digest(sums, name)
        .ok_or_else(|| crate::Error::Protocol(format!("{SUMS_ASSET} has no entry for {name}")))?;
    let actual = sha256_hex(bytes);
    if actual != expected {
        return Err(crate::Error::Protocol(format!(
            "{name} doesn't match {SUMS_ASSET} (got {actual}, expected {expected})"
        )));
    }
    Ok(())
}

fn download(url: &str, limit: u64) -> crate::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    agent()
        .get(url)
        .call()?
        .into_reader()
        .take(limit)
        .read_to_end(&mut bytes)?;
    Ok(bytes)
}

/// Downloads `asset` from `release` and verifies it against the release's `SHA256SUMS`;
/// a missing list, a missing entry or a wrong digest is an error.
pub fn download_verified(release: &Release, asset: &Asset) -> crate::Result<Vec<u8>> {
    let sums = release
        .asset(SUMS_ASSET)
        .ok_or_else(|| crate::Error::Protocol(format!("{} has no {SUMS_ASSET}", release.tag)))?;
    let sums = String::from_utf8_lossy(&download(&sums.url, 1 << 20)?).into_owned();
    let bytes = download(&asset.url, 512 << 20)?;
    verify(&sums, &asset.name, &bytes)?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(text: &str) -> Version {
        Version::parse(text).unwrap()
    }

    fn release(tag: &str, prerelease: bool, draft: bool) -> Release {
        Release {
            tag: tag.into(),
            draft,
            prerelease,
            html_url: format!("https://github.com/{REPO}/releases/tag/{tag}"),
            assets: vec![],
        }
    }

    #[test]
    fn parses_versions_and_tags() {
        assert_eq!(v("0.10.0-beta"), Version { major: 0, minor: 10, patch: 0, pre: "beta".into() });
        assert_eq!(v("v1.2.3"), Version { major: 1, minor: 2, patch: 3, pre: String::new() });
        assert_eq!(v("1.2.3+build.7"), v("1.2.3"));
        assert_eq!(v("0.11.0-beta").to_string(), "0.11.0-beta");
        for bad in ["", "1.2", "1.2.3.4", "1.x.3", "1.2.3-", "latest", "v"] {
            assert_eq!(Version::parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn orders_versions_the_semver_way() {
        assert!(v("0.10.0-beta") < v("0.11.0-beta"));
        assert!(v("0.9.16-beta") < v("0.10.0-beta"));
        assert!(v("1.0.0-beta") < v("1.0.0"));
        assert!(v("0.11.0") > v("0.11.0-beta"));
        assert!(v("0.11.0-beta") > v("0.10.9"));
        assert!(v("1.0.0-alpha") < v("1.0.0-beta"));
        assert!(v("1.0.0-rc.2") < v("1.0.0-rc.10"));
        assert!(v("1.0.0-rc") < v("1.0.0-rc.1"));
        assert_eq!(v("v0.10.0-beta").cmp(&v("0.10.0-beta")), Ordering::Equal);
    }

    #[test]
    fn default_channel_follows_the_build() {
        assert_eq!(Channel::default_for("0.11.0-beta"), Channel::Beta);
        assert_eq!(Channel::default_for("1.0.0"), Channel::Stable);
        assert_eq!(Channel::parse(" Stable\n"), Some(Channel::Stable));
        assert_eq!(Channel::parse("beta"), Some(Channel::Beta));
        assert_eq!(Channel::parse("nightly"), None);
    }

    #[test]
    fn picks_the_newest_release_per_channel() {
        let releases = vec![
            release("v0.9.16-beta", true, false),
            release("v1.0.0", false, false),
            release("v1.1.0-beta", true, false),
            release("v1.2.0-beta", true, true), // a draft never counts
            release("nightly", true, false),    // not a version
            release("v0.10.0-beta", true, false),
            release("v1.0.1-beta", false, false), // suffix but not marked: still a beta
        ];
        assert_eq!(newest(&releases, Channel::Beta).unwrap().tag, "v1.1.0-beta");
        assert_eq!(newest(&releases, Channel::Stable).unwrap().tag, "v1.0.0");

        // A stable release marked prerelease on GitHub stays off the stable channel.
        let marked = vec![release("v2.0.0", true, false), release("v1.0.0", false, false)];
        assert_eq!(newest(&marked, Channel::Stable).unwrap().tag, "v1.0.0");
        assert_eq!(newest(&marked, Channel::Beta).unwrap().tag, "v2.0.0");

        // Stable beats the beta of the same version on the beta channel too.
        let same = vec![release("v1.0.0-beta", true, false), release("v1.0.0", false, false)];
        assert_eq!(newest(&same, Channel::Beta).unwrap().tag, "v1.0.0");
        assert_eq!(newest(&[], Channel::Beta), None);
    }

    #[test]
    fn offers_only_newer_releases() {
        let releases = vec![release("v0.11.0-beta", true, false), release("v0.10.0-beta", true, false)];
        assert_eq!(available("0.10.0-beta", &releases, Channel::Beta).unwrap().tag, "v0.11.0-beta");
        assert_eq!(available("0.11.0-beta", &releases, Channel::Beta), None);
        assert_eq!(available("0.12.0-beta", &releases, Channel::Beta), None);
        assert_eq!(available("0.10.0-beta", &releases, Channel::Stable), None);
        assert_eq!(available("not a version", &releases, Channel::Beta), None);
    }

    #[test]
    fn parses_the_api_list() {
        let json = r#"[
          {"tag_name": "v0.11.0-beta", "draft": false, "prerelease": true,
           "html_url": "https://github.com/abraham-ukachi/omacontrol/releases/tag/v0.11.0-beta",
           "assets": [
             {"name": "omacontrol-v0.11.0-beta.apk", "browser_download_url": "https://example.invalid/a.apk"},
             {"name": "SHA256SUMS", "browser_download_url": "https://example.invalid/SHA256SUMS"}
           ], "body": "x"},
          {"tag_name": "v0.10.0-beta", "prerelease": true}
        ]"#;
        let releases = parse_releases(json).unwrap();
        assert_eq!(releases.len(), 2);
        assert_eq!(releases[0].apk().unwrap().name, "omacontrol-v0.11.0-beta.apk");
        assert!(releases[0].asset(SUMS_ASSET).is_some());
        assert_eq!(releases[1].page(), "https://github.com/abraham-ukachi/omacontrol/releases/tag/v0.10.0-beta");
        assert!(parse_releases("{\"message\": \"rate limited\"}").is_err());
    }

    #[test]
    fn verifies_against_the_checksum_list() {
        let bytes = b"hello";
        let digest = sha256_hex(bytes);
        assert_eq!(digest, "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824");
        let sums = format!("{}  other.tar.gz\n{digest} *omacontrol.apk\n", "0".repeat(64));
        assert_eq!(expected_digest(&sums, "omacontrol.apk"), Some(digest.clone()));
        assert!(verify(&sums, "omacontrol.apk", bytes).is_ok());
        assert!(verify(&sums, "omacontrol.apk", b"tampered").is_err());
        assert!(verify(&sums, "missing.apk", bytes).is_err());
        assert_eq!(expected_digest("nothex  a\n", "a"), None);
    }
}
