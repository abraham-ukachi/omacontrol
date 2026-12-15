<p align="center">
  <!-- OmaControl - App Icon -->
  <a href="https://github.com/abraham-ukachi/omacontrol" target="_blank">
    <img src="./.github/omacontrol-icon-192.png" alt="OmaControl - App Icon" width="64" height="64" />
  </a>
</p>


<p align="center" style="width:512px; margin:0 auto;">
  <b>OmaControl</b> is one remote for your TVs and ACs — over Wi-Fi or IR, written in <b>Rust</b> 🦀 with <b>Omarchy</b>'s look & feel.
</p>

<p align="center" style="margin-top:12px;">
    <a href="https://github.com/abraham-ukachi/omacontrol/releases" target="_blank"><b>Download the APK, iOS .ipa or Linux build &rarr;</b></a>
</p>




# `omacontrol`

> IMPORTANT: This is a work in progress until version 1.0. Android and iOS are the phone clients today; 1.0 adds an Omarchy/Linux desktop host and the LAN-connected device and computer controls below.


## What is OmaControl? 📺

Picture your living room 🛋️: the Samsung remote is under a cushion, the bedroom LG has its own, the Roku stick wants a third one, and the air conditioner 🥵 hides its remote in a drawer. That's a lot of remotes! 😅

**OmaControl** puts them all in your pocket 📱, in one calm, beautiful app that looks like it shipped with [Omarchy](https://omarchy.org). It finds the TVs on your Wi‑Fi 🔎 (Samsung, LG, Roku and **Android TV / Google TV**, the Freebox Player included), pairs with them once 🤝, and turns your phone into their remote: arrows, OK, volume, channels, media keys, streaming shortcuts (Netflix, YouTube, Prime...) and even **typing** ⌨️ into the TV's search box.

No Wi‑Fi on that old TV? If your phone has an **IR blaster** 🔴 (most Xiaomi, POCO & Redmi phones do), OmaControl speaks infrared too.

And it wears every **Omarchy theme** 🎨: Tokyo Night, Gruvbox, Rose Pine, Flexoki Light... 23 of them, painted exactly like [Omacalc](https://github.com/omacom-io/omacalc): two colors, a few mixes, iA Writer Mono, nothing else.

> MOTTO: We'll always do [**more**](#roadmap-) 😜


---


## Screens 📱

<img width="800" alt="OmaControl screens in Tokyo Night" src="./docs/design/omacontrol-screens-tokyo-night.png" />

| No. | Screen | What it does |
|:----|:-------|:-------------|
| 1 | *`Devices`* | Scans your network (SSDP + mDNS) behind an ASCII radar; **Add** by IP, IR or **Omarchy Laptop**; shows this app's LAN IP; swipe to remove after confirmation; long-press for rename, archive, move or remove; reorder in Move mode |
| 2 | *`Remote`* | Power, input, mute, the D-pad with an inverted-ink **OK**, back / home / menu, **VOL** & **CH** rockers, rewind / play / fast-forward, an in-place number pad (**123**) and trackpad, and a D-pad you can swipe round. Android TVs ask for their **pairing code** here, once, and get a mic: hold it to talk and let go to send, or tap it to listen hands-free and tap again to send (a TV that won't take the phone's audio gets the phone's own speech recognizer instead) |
| 3 | *`Channels & apps`* | A big monospace channel display, **saved channels** (`4002` → **BFMTV**: type the number, **+ save**, name it; tap to tune, **long-press** to rename, **swipe up** to delete), streaming shortcuts, a number pad with CH / VOL keys, and **type to TV** |
| 4 | *`Menu`* | Devices, Remote, Channels & apps, Settings |
| 5 | *`AC`* | Air conditioners over IR: power, mode, fan, − 22° +, timer, sleep & swing |
| 6 | *`AC setup`* | Tries each protocol, a pasted code (**Pronto**, raw, Flipper `.ir` or LIRC), or searches Flipper-IRDB online; long-press **Test** for a warned, cancellable 675-candidate NEC sweep; review a match with **Previous**/**Next** to replay candidates before saving |
| 7 | *`Settings`* | **Language** (system default or a supported language), **Theme** (all 23 Omarchy themes), **Updates** (Stable or Beta channel, **Check now**, the current version), **About** (including this app's LAN IP) and **Feedback**; Omarchy host discovery can be cancelled |
| 8 | *`Host desktop`* | The paired Omarchy laptop's live screen on top, a row of five toggles (**Type**, **Audio**, **Mic**, **Air** on Android, **More**) and a big trackpad (tap, hold, tap-tap drag, edge and two-finger scroll, three-finger tap and swipe). Swipe up the bottom strip for the **Controls** sheet: brightness (kept in sync with the laptop), the monitor picker, every toggle explained, and Disconnect. Fullscreen, or just turning the phone sideways, fills the phone with the laptop's screen edge to edge, with a side rail that hides itself |

> TIP: Tap the device's name at the top of the Remote, Channels or AC screen to jump back to your devices.

<img width="800" alt="The remote in Flexoki Light, Gruvbox and Rose Pine" src="./docs/design/omacontrol-remote-themes.png" />

> NOTE: These are the reference mockups (`docs/design`), rendered with the real font and theme colors.


## Supported devices 🔌

| No. | Device | How | Pairing | Status |
|:----|:-------|:----|:--------|:-------|
| 1 | *`Samsung`* (Tizen, 2016+) | Wi‑Fi · secure WebSocket `:8002` | press **Allow** on the TV once | ✅ 0.1.0 |
| 2 | *`LG`* (webOS) | Wi‑Fi · SSAP `:3001` / `:3000` + pointer socket | press **Yes** on the TV once | ✅ 0.1.0 |
| 3 | *`Roku`* / Roku TV | Wi‑Fi · ECP HTTP `:8060` | none | ✅ 0.1.0 |
| 4 | *`Samsung`*, *`LG`*, *`Sony`* | Infrared (phone's IR blaster) | none | ✅ 0.1.0 |
| 5 | *`Air conditioners`* (fixed & portable): Midea, Coolix, Gree, TCL, LG, Electra, Samsung, Kelvinator, Haier and Daikin protocols (Cecotec, Comfee, Kaysun, Toshiba, Beko, TCL, AUX, AEG, De'Longhi, LG, Haier, Daikin...) | Infrared (state-based codes) | tap **Test** until the AC beeps, or paste a Pronto, raw, Flipper `.ir` or LIRC code | 🧪 0.2.2 |
| 6 | *`Android TV`* / Google TV (Freebox Player TV Free 4K, Chromecast with Google TV, Sony, TCL, Philips...) | Wi‑Fi · Android TV Remote v2 `:6467` pairing + `:6466` remote | type the 6-character code the TV shows, once | 🧪 0.3.0 |


## Tech stack & versions 🧰

Versions as built on 2026-11-17:

| Tool | Version | Notes |
|:-----|:--------|:------|
| [Rust](https://www.rust-lang.org) | **stable** (1.99) | Edition 2021. Release profile: `opt-level = "s"`, LTO, stripped. |
| [Slint](https://slint.dev) | **1.x** | The UI (`app/ui/*.slint`). On Android: `backend-android-activity-06` + FemtoVG. |
| [tungstenite](https://github.com/snapview/tungstenite-rs) + [rustls](https://github.com/rustls/rustls) | **0.24** / **0.23** | WebSockets to Samsung & LG (self-signed TV certificates accepted on the LAN only). |
| [ureq](https://github.com/algesten/ureq) | **2.12** | Roku ECP, UPnP descriptions, and the feedback form ([Web3Forms](https://web3forms.com)). |
| [rsa](https://github.com/RustCrypto/RSA) + [rcgen](https://github.com/rustls/rcgen) + [x509-parser](https://github.com/rusticata/x509-parser) | **0.9** / **0.13** / **0.16** | Android TV: our own RSA certificate, and the pairing secret from both certificates. |
| [jni](https://github.com/jni-rs/jni-rs) | **0.21** | Android's `ConsumerIrManager` (the IR blaster). |
| [cargo-apk](https://github.com/rust-mobile/cargo-apk) | latest | Builds the APK (see [`.github/workflows/android.yml`](./.github/workflows/android.yml)). |
| [iA Writer Mono](https://github.com/iaolo/iA-Fonts) | S | The font of Omacalc, bundled under the SIL OFL 1.1. |


## How it works 🦀⚡

| No. | Piece | File | What it does |
|:----|:------|:-----|:-------------|
| 1 | *`Discovery`* | [crates/omacontrol-core/src/discovery.rs](./crates/omacontrol-core/src/discovery.rs) | Sends SSDP `M-SEARCH` for each brand and an mDNS query for `_androidtvremote2._tcp`, tells them apart, reads the TV's friendly name |
| 2 | *`Protocols`* | [crates/omacontrol-core/src/tv/](./crates/omacontrol-core/src/tv) | One module per brand behind the same `Remote` trait (`press`, `type_text`, `launch`). Android TV ([`androidtv.rs`](./crates/omacontrol-core/src/tv/androidtv.rs)) speaks protobuf over TLS with its own certificate, tested end to end against a fake TV |
| 3 | *`Infrared`* | [crates/omacontrol-core/src/ir.rs](./crates/omacontrol-core/src/ir.rs) | NEC, Samsung32, Sony SIRC & Pronto → pulse patterns, plus TV code sets; `ir_import.rs` reads pasted Pronto, raw, Flipper `.ir` and LIRC codes, while `ir_database.rs` searches Flipper-IRDB's AC files (CC0-1.0; internet required) |
| 4 | *`Air conditioners`* | [crates/omacontrol-core/src/ac.rs](./crates/omacontrol-core/src/ac.rs) | Midea, Coolix, Gree, TCL112, LG, Electra, Samsung, Kelvinator, Haier & Daikin state frames (timers on Midea, Gree, TCL and Haier), pasted and imported codes, and the state the remote keeps (IR is one way) |
| 5 | *`Themes`* | [crates/omacontrol-core/src/theme.rs](./crates/omacontrol-core/src/theme.rs) | The 23 Omarchy themes and Omacalc's color mixing |
| 6 | *`Store`* | [crates/omacontrol-core/src/store.rs](./crates/omacontrol-core/src/store.rs) | Paired TVs, their tokens, saved channels, the Android TV certificate and your theme, in one JSON file (saved atomically, with a backup) |
| 7 | *`Feedback`* | [crates/omacontrol-core/src/feedback.rs](./crates/omacontrol-core/src/feedback.rs) | Settings › Feedback: validates the form and posts it to Web3Forms, which emails it to the maintainer |
| 8 | *`UI`* | [app/ui/](./app/ui) | The seven screens (Devices, Remote, Channels & apps, Menu, AC, AC setup, Settings) and the ASCII scanner, in Slint |
| 9 | *`App`* | [app/src/lib.rs](./app/src/lib.rs) | Wires the UI to the core; a worker thread does all the talking to TVs, the IR blaster and the network |
| 10 | *`Android bits`* | [app/src/android_ir.rs](./app/src/android_ir.rs), [`haptics.rs`](./app/src/haptics.rs), [`android_url.rs`](./app/src/android_url.rs), [`android_multicast.rs`](./app/src/android_multicast.rs) | The IR blaster (`ConsumerIrManager`), the haptic tick, opening links, and the Wi-Fi multicast lock used during host discovery, through JNI |
| 11 | *`iOS bits`* | [app/src/ios.rs](./app/src/ios.rs), [ios/](./ios) | The haptic tap (`UIImpactFeedbackGenerator`), opening links and the phone's language through objc2; the Xcodegen project that packages the cargo-built app |


## Build & run 🛠️

```sh
cargo test -p omacontrol-core          # Core tests, no TV needed
cargo test -p omacontrol-core --release -- --ignored   # + Android TV pairing against a fake TV
cargo run -p omacontrol                # the UI on your desktop
cargo run -p omacontrol-host           # optional standalone LAN pairing service
cargo apk run --lib -p omacontrol      # on your Android phone (NDK + cargo-apk)
ios/generate.sh && open ios/OmaControl.xcodeproj   # on your iPhone (macOS, Xcode, xcodegen)
```

Every push to `main` builds an APK (`omacontrol-apk`), an x86_64 Linux bundle (`omacontrol-linux-x86_64`) and an iOS app (`omacontrol-ios`) in GitHub Actions. **Every tagged release ships all three**: the Android APK, the Linux tarball (including the host daemon) and the unsigned iOS `.ipa`. Android release builds require the permanent signing key to be configured as GitHub Actions secrets.

### Omarchy/Linux desktop

The x86_64 Linux release bundle includes the app, `omacontrol-host`, `omacontrol-netgrant`, a desktop launcher and its icon. On Omarchy, download `omacontrol-linux-x86_64.tar.gz` from [Releases](https://github.com/abraham-ukachi/omacontrol/releases) (the list includes beta releases), then install it:

```sh
tar -xzf omacontrol-linux-x86_64.tar.gz
install -Dm755 omacontrol ~/.local/bin/omacontrol
install -Dm755 omacontrol-host ~/.local/bin/omacontrol-host
install -Dm644 io.github.abraham_ukachi.omacontrol.desktop ~/.local/share/applications/io.github.abraham_ukachi.omacontrol.desktop
install -Dm644 omacontrol.png ~/.local/share/icons/hicolor/512x512/apps/omacontrol.png
sudo install -Dm755 omacontrol-netgrant /usr/local/lib/omacontrol/omacontrol-netgrant
```

`scripts/install_release.sh` does the same from the latest release (verified against its `SHA256SUMS`), also installs the updater (see [Automatic updates](#automatic-updates)) and installs the network helper as root-owned in `/usr/local/lib/omacontrol`. The desktop entry makes OmaControl available in the app launcher. The Linux app starts the LAN host service when launched if it is not already active, and asks you to approve each pairing request in an always-on-top prompt (the host on this laptop is hidden from discovery: a device cannot pair with itself). On Android, tap **Add → Omarchy Laptop** to open host discovery; it stops at the first host it finds, searches for up to one minute, and can be stopped at any time. Discovery uses mDNS, so laptops can use changing DHCP addresses without per-laptop IP configuration. Both devices must be on the same LAN, and mDNS needs UDP `5353`.

The host ports (TCP `8765` and `8766`) only need to be open to private networks. The installer does that for you; when a firewall blocks them, **Settings › Omarchy host** shows *Blocked* and an **Allow network access** button, which opens your system's authentication dialog and then allows those ports to `10.0.0.0/8`, `172.16.0.0/12` and `192.168.0.0/16` through ufw or firewalld. No device or subnet address is hardcoded, so a new phone or a new DHCP lease keeps working. The standalone `omacontrol-host` binary remains available when you want to run the service separately; started from a terminal it asks for approval there, and without a terminal it refuses to pair rather than approving silently. After pairing, **Open desktop** shows the laptop's screen on the phone: drag moves the pointer, a tap clicks, **Type** opens a text bar that types on the host's keyboard, and the **Controls** sheet sets the backlight and focuses a screen. Input injection uses `ydotool` (with the Omarchy user in the `input` group), the view uses `grim` and ImageMagick, brightness reads `/sys/class/backlight` and sets it there or through `brightnessctl`, and monitors come from `hyprctl`; a control only shows on the phone when the host can actually do it. The bundle targets x86_64 Omarchy/Arch Linux and uses the system Wayland, Fontconfig and xkbcommon libraries.

### Automatic updates

Run this once on the laptop (nothing to clone; it needs `curl` and asks for `sudo` only to install the firewall helper):

```sh
curl -fsSL https://raw.githubusercontent.com/abraham-ukachi/omacontrol/main/scripts/install_release.sh | bash -s -- --auto-update
```

It installs the newest release into `~/.local`, plus `~/.local/bin/omacontrol-update` and a systemd **user** timer (`~/.config/systemd/user/omacontrol-update.{service,timer}`) that checks GitHub 30 seconds after boot and then **every minute**. The check is cheap: it keeps the release list's `ETag` in `~/.cache/omacontrol/` and asks with `If-None-Match`, so an unchanged list comes back as a `304` that doesn't count against GitHub's 60 unauthenticated requests an hour; if GitHub rate-limits it anyway, it waits quietly until the limit resets. The journal stays quiet unless it installs something or fails, and a channel switch in the app applies at the next check. A newer release for your channel (**Settings › Updates**: Stable, or Beta for every preview; a beta build follows Beta until you change it) is downloaded, checked against the release's `SHA256SUMS`, and installed without `sudo`; the previous binaries are kept and put back if the install fails. A running OmaControl is never killed: you get a notification, and restarting it applies the update. If a release changes the root-owned firewall helper, the notification asks you to run the install command once more. Each update also installs that release's timer and service and restarts the timer, so a laptop set up with an older schedule switches to the new one by itself after its next update.

```sh
omacontrol-update --check                                   # what would be installed, if anything
omacontrol-update --now                                     # check and install right away
systemctl --user list-timers omacontrol-update.timer        # when it runs next
journalctl --user -u omacontrol-update                      # what it did
curl -fsSL https://raw.githubusercontent.com/abraham-ukachi/omacontrol/main/scripts/install_release.sh | bash -s -- --no-auto-update   # turn it off
```

The apps also check for updates while they're open (on launch, every minute with the same `ETag` trick, and right away when you switch channel) and offer **Update** / **Later** (Later skips that version; a newer one is offered at once): Android downloads the APK, verifies it against `SHA256SUMS` and hands it to the system installer (allow *Install unknown apps* for OmaControl once; it upgrades in place), the Linux app runs `omacontrol-update --now`, and iOS opens the release page.

### iPhone and iPad (iOS 15+)

Each release has an unsigned `omacontrol-vX.Y.Z-unsigned.ipa`. iOS only runs signed apps, so sideload it with a tool that signs it with your Apple ID:

- **[AltStore](https://altstore.io) or [SideStore](https://sidestore.io)** with a free Apple ID: open the `.ipa` in AltStore/SideStore (or "Open in…" from Files). Apps signed with a free Apple ID expire after **7 days**; AltStore/SideStore refreshes them for you (keep it refreshing, or reinstall).
- **A paid Apple Developer account**: re-sign the `.ipa` with your own certificate and profile, or build it from source in Xcode, and ship it through TestFlight. If the repository has the `IOS_CERT_P12_BASE64`, `IOS_CERT_PASSWORD` and `IOS_PROVISION_PROFILE_BASE64` secrets, CI also attaches a signed `omacontrol-vX.Y.Z.ipa`.

On iOS OmaControl controls **network TVs** (Samsung, LG, Roku, Android TV / Google TV). iPhones have **no IR blaster**, so IR TVs and air conditioners are hidden there, and the **mic is not available on iOS yet**. Allow **Local Network** access when iOS asks: without it the app can't reach your TVs. If the scan finds nothing, add the TV by its IP address.

### Build the Linux app from source

To build and install from source, use a stable Rust toolchain and these Arch packages:

```sh
sudo pacman -S --needed base-devel pkgconf fontconfig libxkbcommon wayland
cargo install --locked --path app
```

Without an active Omarchy `colors.toml`, the desktop app keeps its built-in theme picker and uses Tokyo Night by default. When the file is available, **Omarchy (live)** follows its colors without a restart.

OmaControl follows the phone's system language on Android and iOS and the desktop locale on Linux by default; choose a different language in **Settings** to override it. All app screens and built-in prompts are translated into German, Spanish, French, Hindi, Italian, Japanese, Portuguese, Russian, Turkish and Simplified Chinese; English is used for English and unsupported locales. Operating-system and protocol diagnostic details may retain the language supplied by the underlying service.

The NEC sweep is an OmaControl-defined candidate set, not IrCode Finder's verified sequence. It begins with `00FF40BF`; because a phone cannot receive IR, watch the AC and tap **Found it** when it reacts, then replay adjacent candidates with **Previous**/**Next** before choosing **Use this**.

After backing up the keystore and password in your vault, configure the repository secrets without printing either value:

```sh
base64 -w0 /path/to/omacontrol-release.p12 | gh secret set ANDROID_KEYSTORE_BASE64 --repo abraham-ukachi/omacontrol
gh secret set ANDROID_KEYSTORE_PASSWORD --repo abraham-ukachi/omacontrol < /path/to/omacontrol-release.pass
```


## Security and trust 🔐

The phone-to-laptop link is **LAN-only** (mDNS discovery, direct TCP `8765`/`8766`, no relay), every phone needs your **explicit approval** on the laptop, and every session is **mutual TLS** with the certificates exchanged at pairing. A paired phone can use the laptop's keyboard and pointer, see its screen, set brightness and monitors, listen to its audio and feed it a microphone. **Settings › Omarchy host › Paired phones** lists each phone (paired date, connected now or last seen) with **Disconnect** and **Revoke**: revoking ends its live session at once and refuses its certificate from then on, even after a restart, and the phone must pair again. The firewall helper (`omacontrol-netgrant`) only opens the host ports to private ranges. Details: [docs/host-security.md](./docs/host-security.md).


## Roadmap 🗺️

The [GitHub 1.0 milestone](https://github.com/abraham-ukachi/omacontrol/milestone/1) tracks delivery. The 1.0 host target is **Omarchy/Linux**; Windows and macOS hosts are out of scope for this release.

### Shipped foundation

- [x] 📺 Samsung, LG, Roku and Android TV / Google TV over Wi‑Fi
- [x] 🔴 Samsung, LG and Sony TVs over IR
- [x] 🎨 All 23 built-in Omarchy themes
- [x] ❄️ Air conditioners over IR: power, mode, temperature, fan, swing and sleep
- [x] 📺 Channels saved by name
- [x] ⚙️ Settings: theme, About and Feedback
- [x] 🗂️ Device management: swipe to confirm removal, long-press actions, archive and reorder
- [x] 🎙️ Android TV voice search: hold the mic to talk, or tap it to listen hands-free, with the phone's own speech recognizer when the TV won't take its audio
- [x] 🌍 Selectable language: system default or one of the bundled translations
- [x] 🍎 iOS app for iPhone and iPad (iOS 15+): the same screens on the network TVs (Samsung, LG, Roku, Android TV / Google TV), shipped in every release as an unsigned `.ipa`

### Required for 1.0

- [x] 🐧 **Omarchy/Linux desktop app**: install and run on Omarchy; follow changes to `~/.local/state/omarchy/current/theme/colors.toml` without restarting.
- [ ] 🍎 **iOS at parity**: the mic and TV voice search on iOS, and the `.ipa` validated on real devices (AltStore/SideStore and a signed build).
- [ ] 🔐 **Paired Linux host**: a discoverable host component for phone-to-computer features. LAN-only for 1.0, with authenticated/encrypted sessions and explicit pairing and host approval; no cloud relay.
- [ ] 🖥️ **Remote desktop and display controls**: view and control the Omarchy desktop from the phone, including useful display controls such as brightness and monitor selection. Shipped in 0.9.4 as still frames with pointer, keyboard text, backlight and monitor focus.
- [ ] 🖐️ **Phone as computer input**: keyboard, one-to-five-finger trackpad gestures, and gyroscope-driven air-mouse cursor control. Drag-to-move, tap-to-click and typed text shipped in 0.9.4; gestures and the air-mouse are pending.
- [ ] 🎧 **Phone as computer audio device**: listen to Omarchy audio on the phone; send the phone microphone to the Linux host and, where supported, Android TV and other compatible TVs.
- [ ] 🔊 **More AV devices**: soundbars, projectors and set-top boxes, with a documented baseline command set and at least one tested representative device per supported family.
- [ ] 🎮 **Xbox and PlayStation 5**: provide supported control integrations; validate each console's available interfaces and document model- and capability-specific limits.
- [x] ⏲️ **AC timers** and 📚 **broader IR code support**: timers on Midea, Gree, TCL and Haier, and Pronto / raw / Flipper / LIRC import per key
- [x] 🔎 In-app IR database lookup: search Flipper-IRDB AC brands and models, then import supported signals without pasting (CC0-1.0; internet required)
- [ ] ✅ **1.0 release gates**: document supported devices and limitations; validate pairing, recovery, responsiveness and core flows on real hardware; publish repeatable desktop and Android builds signed with the permanent release key.
- [x] 🌍 **Localization foundation**: select the system language automatically and translate all screens into the initial 10 languages.
- [ ] 🌍 **Localization expansion**: review translations and expand toward 50 languages.

The phone/host connection is deliberately local and user-approved in 1.0. Console and media-device integrations must use supported interfaces or documented IR codes; any device-specific limitations must be visible rather than implied to work universally.


## More

Made with 🫶🏽 in Marseille by [Abraham Ukachi](https://github.com/abraham-ukachi). Design language from [Omarchy](https://omarchy.org) & [Omacalc](https://github.com/omacom-io/omacalc) by DHH and the Omarchy team (not affiliated).

License: [MIT](./LICENSE).
