# OmaControl 1.0 Release Gates & Runbook

This document defines the verifiable gates for issue [#11](https://github.com/abraham-ukachi/omacontrol/issues/11) before tagging `v1.0.0`.

## Support matrix

| Platform | Target / package | Status | Install & update path | Known limits |
| :--- | :--- | :--- | :--- | :--- |
| **Android 8+** | `omacontrol-vX.Y.Z.apk` (`aarch64-linux-android`) | Primary mobile client | Download APK from GitHub Releases; in-app updater checks every minute with `ETag` and verifies `SHA256SUMS` | IR blaster features require hardware emitter; air mouse requires gyroscope; raw multi-finger gestures use vendored Slint Android backend |
| **Omarchy / Linux (x86_64)** | `omacontrol-linux-x86_64.tar.gz` (`omacontrol`, `omacontrol-host`, `omacontrol-netgrant`) | Primary host + desktop client | `scripts/install_release.sh --auto-update` (systemd user timer `omacontrol-update.timer` + `SHA256SUMS` verification + rollback) | Screen view & monitor picker require Hyprland (`grim` + `hyprctl`); keyboard/pointer require `ydotool` + `input` group; firewall helper needs `sudo` once |
| **iOS 15+** | `omacontrol-vX.Y.Z-unsigned.ipa` (`aarch64-apple-ios`) | Beta (unsigned unless `IOS_*` secrets set) | Sideload with AltStore / SideStore or re-sign; in-app update prompt links to Releases | No IR blaster hardware; TV voice mic not yet implemented; laptop multi-finger & gyro air mouse not at Android parity |
| **Other Linux compositors** | Same Linux bundle | Beta | Same as Omarchy / Linux | Input, audio, and mic only; screen view needs Hyprland |
| **Windows / macOS hosts** | — | Not shipped | — | Listed as *soon* in the Add drawer |

Device-level support and expansion limits live in [device-matrix.md](./device-matrix.md). Desktop controls and host limits live in [desktop-controls.md](./desktop-controls.md). Security and revocation details live in [host-security.md](./host-security.md).

## Setup & troubleshooting

| Symptom | Likely cause | Fix |
| :--- | :--- | :--- |
| Phone cannot find laptop | Different Wi-Fi/VLAN or blocked UDP `5353` / TCP `8765`–`8766` | Put both on the same LAN, or type the laptop IP in **Add**; on Linux open **Settings › Omarchy host › Allow network access** (allows private RFC1918 ranges only) |
| Laptop refuses pointer / keyboard input | `ydotool` missing or user not in `input` group | Install/enable `ydotool`, ensure your user is in `input`, then re-login |
| Screen view missing or blank | Not running Hyprland, or `grim` / `hyprctl` missing | Verify `grim` and `hyprctl` work in the session; other compositors hide screen controls |
| Brightness slider hidden | No writable `/sys/class/backlight` and no `brightnessctl` | Expected on desktop monitors without backlight control; install `brightnessctl` if supported |
| Laptop fullscreen stays portrait (Android 14+ / HyperOS) | OS rejected runtime orientation change | Update to `v0.14.5+` (unlocked manifest + fixed landscape fallback); inspect `adb logcat -s OmaControl` if it persists |
| Phone shows *"This laptop removed this phone"* | Pairing was revoked on the laptop | Re-pair from **Add → Laptops** and press **Approve** on the laptop |
| `omacontrol-update` skips install | Network helper changed (exit `3`) or checksum mismatch | Run `scripts/install_release.sh` interactively when the netgrant helper changes; never bypass a `SHA256SUMS` failure |
| `adb-phone` finds no device | Wireless debugging disabled or phone off Wi-Fi | Re-enable Wireless debugging on the phone and run `adb-phone` (or `adb-phone pair <port> <code>`) |

## CI & build coverage

Workflows on GitHub Actions:

- **`.github/workflows/ci.yml`** (every push to `main` and every PR):
  - `shellcheck` on `scripts/install_release.sh`, `scripts/omacontrol-update`, `scripts/test_update.sh`
  - `scripts/test_update.sh` (SemVer ordering, channels, checksums, rollback)
  - `python3 scripts/check_translations.py` (all 10 locales agree)
  - `cargo test --workspace`
  - `cargo check -p omacontrol`
  - `cargo clippy --workspace --all-targets -- -D warnings`
- **`.github/workflows/android.yml`** (every push to `main`, every `v*` tag, and manual dispatch):
  - `apk`: verifies tag matches `Cargo.toml` version, enforces permanent Android signing key on tagged builds, builds release APK, uploads to release
  - `linux`: builds `omacontrol`, `omacontrol-host`, and `omacontrol-netgrant`, packages tarball with desktop entry, icon, installer, updater, and systemd units
  - `ios`: generates Xcode project via XcodeGen, builds unsigned `.ipa` (and signed `.ipa` when `IOS_*` secrets are present), builds & smoke-tests in iOS Simulator
  - `checksums` (tagged builds only): downloads all three release assets and publishes `SHA256SUMS`

## Android signing key gate (verified)

- Repository secrets `ANDROID_KEYSTORE_BASE64` and `ANDROID_KEYSTORE_PASSWORD` are **configured**.
- In `.github/workflows/android.yml`, tagged builds (`GITHUB_REF_TYPE=tag`) **fail closed** if either secret is missing; they never fall back to a throwaway key.
- Optional iOS signing secrets (`IOS_CERT_P12_BASE64`, `IOS_CERT_PASSWORD`, `IOS_PROVISION_PROFILE_BASE64`) are not required for unsigned sideload releases.

## Real-hardware validation checklist (pre-1.0)

Check off each row on real hardware before tagging `v1.0.0`:

- [ ] **Android → Omarchy pairing:** discovery via mDNS, manual IP check, 60 s approval prompt, mutual TLS connection, reconnect after Wi-Fi blip
- [ ] **Android → Omarchy controls:** keyboard typing, 1–5 finger trackpad gestures (`v0.14.5`), gyroscope air mouse, live screen view, brightness slider, monitor picker, host audio out, phone mic in
- [ ] **Android → Omarchy landscape fullscreen:** rotate phone sideways and tap rotate button (`v0.14.5`); verify fullscreen landscape and exit back to portrait
- [ ] **Disconnect & revoke:** Disconnect ends live session and keeps pairing; Revoke ends live session immediately and survives laptop restart
- [ ] **Android → TVs:** verify at least one device per claimed brand (Samsung Tizen, LG webOS, Roku, Android TV/Google TV + voice search)
- [ ] **Android → IR:** TV IR blaster (Samsung/LG/Sony) and AC wizard/state control + Flipper-IRDB import
- [ ] **Android → IR AV browser (Beta):** browse a Flipper-IRDB AV category (for example Projectors or SoundBars), copy a playable code, and paste/play it on real IR hardware
- [ ] **PJLink projector (Beta):** add a real PJLink Class 1 projector by IP with and without a password, and verify power, mute, and input switching; keep the row Beta in release notes if no projector is available
- [ ] **Sonos soundbar (Beta):** add a real Sonos speaker or soundbar by IP and verify play/pause, volume up/down, mute, and the room name; keep the row Beta in release notes if no Sonos device is available
- [ ] **Yamaha MusicCast soundbar (Beta):** add a real MusicCast speaker or soundbar by IP and verify power, play/pause, volume up/down, mute, and the friendly name; keep the row Beta in release notes if no MusicCast device is available
- [ ] **Persistence:** devices, tokens, saved channels, theme, language, and pairings survive app restart and update
- [ ] **Updates:** Linux `omacontrol-update` and Android in-app updater upgrade cleanly and verify `SHA256SUMS`
- [ ] **iOS smoke test:** install unsigned `.ipa` on real iPhone/iPad via AltStore/SideStore, allow Local Network, control a network TV
- [ ] **Permissions:** deny and re-grant Local Network / Microphone / Install unknown apps; verify clear error states

## Version, tag, and release procedure

1. Confirm all PRs/commits for the release are on `main` and `CI` is green.
2. Bump `[workspace.package] version` in `Cargo.toml` (and matching `Cargo.lock` entry).
3. Update `Project-Id-Version` headers in all 10 translation files under `app/translations/<locale>/LC_MESSAGES/omacontrol.po` (or run `python3 scripts/check_translations.py` to confirm sync).
4. Add a concise entry to `CHANGELOG.md` and update `README.md` / `docs/` if any user-facing flow changed.
5. Run local verification:
   - `python3 scripts/check_translations.py`
   - `cargo test --workspace`
   - `cargo clippy --workspace --all-targets -- -D warnings`
6. Commit to `main`, create annotated or lightweight tag `vX.Y.Z` (must exactly match `Cargo.toml` version), and push `main` and the tag.
7. Watch `.github/workflows/android.yml` until `apk`, `linux`, `ios`, and `checksums` all succeed and verify `SHA256SUMS` is attached to the GitHub Release.
8. Note: stable `v1.0.0` has no `-beta` suffix, so both Stable and Beta update channels will offer it.
9. Install on Linux (`scripts/install_release.sh vX.Y.Z`) and Android, run a quick smoke check, and close milestone #1 / issue #11 once every hardware gate above is checked.
