<p align="center">
  <!-- OmaControl - App Icon -->
  <a href="https://github.com/abraham-ukachi/omacontrol" target="_blank">
    <img src="./.github/omacontrol-icon-192.png" alt="OmaControl - App Icon" width="64" height="64" />
  </a>
</p>


<p align="center" style="width:512px; margin:0 auto;">
  <b>OmaControl</b> is one remote for your TVs, your air conditioners, your projectors (Beta) and your Omarchy laptop — over Wi-Fi or IR, written in <b>Rust</b> 🦀 with <b>Omarchy</b>'s look & feel.
</p>

<p align="center" style="margin-top:12px;">
    <a href="https://github.com/abraham-ukachi/omacontrol/releases/latest" target="_blank"><b>Download the APK, iOS .ipa or Linux build &rarr;</b></a>
</p>

<p align="center" style="margin-top:8px;">
    <a href="https://omacontrol.vercel.app" target="_blank"><b>Visit the website &amp; open the demo app &rarr;</b></a>
</p>




# `omacontrol`

> IMPORTANT: This is a work in progress until version 1.0. It already runs every day on Android, Linux (Omarchy) and iOS, but some devices and flows still need testing on real hardware: see [Roadmap](#roadmap-) and tell us what breaks in **Settings › Feedback**.


## What is OmaControl? 📺

Picture your living room 🛋️: the Samsung remote is under a cushion, the bedroom LG has its own, the Freebox wants a third one, the air conditioner 🥵 hides its remote in a drawer, and your Omarchy laptop is plugged into the TV across the room, too far for its trackpad. That's a lot of remotes! 😅

**OmaControl** puts them all in your pocket 📱, in one calm, beautiful app that looks like it shipped with [Omarchy](https://omarchy.org).

- 📺 It finds the **TVs** on your Wi‑Fi (Samsung, LG, Roku and **Android TV / Google TV**, the Freebox Player included), pairs with them once 🤝, and turns your phone into their remote: arrows, OK, volume, channels, media keys, streaming shortcuts and even **typing** ⌨️ and **voice search** 🎙️.
- ❄️ No Wi‑Fi on that TV, or it's an **air conditioner**? If your phone has an **IR blaster** 🔴 (most Xiaomi, POCO & Redmi phones do), OmaControl speaks infrared: 10 AC protocols built in, a wizard for when you don't know the brand, **Flipper-IRDB** search, and any Pronto, raw, Flipper `.ir` or LIRC code you paste. The IR database also opens a **category browser** for projectors, soundbars, receivers, players, cable boxes and TVs, with tap-to-copy codes.
- 📽️ **PJLink projectors (Beta)** live under **Projectors** in the Add devices drawer and connect over the local network on TCP `4352` with an optional password, offering power, mute and input switching. Tested against a fake projector only so far, so treat it as Beta until real hardware confirms it.
- 🔊 **Sonos soundbars and speakers (Beta)** live under **Media** in the Add devices drawer and connect over the local network on TCP `1400`, offering play/pause, volume and mute, and show the room name. Tested against a fake server only so far, so treat it as Beta until real hardware confirms it.
- 🎼 **Yamaha MusicCast soundbars and speakers (Beta)** also live under **Media** and connect over the local network on HTTP port `80` (`/YamahaExtendedControl/v1/`), offering power, play/pause, volume and mute, and show the friendly name. Tested against a fake server only so far, so treat it as Beta until real hardware confirms it.
- 💻 Pair it with your **Omarchy laptop** and the phone becomes its screen, trackpad, keyboard, speaker and microphone: live screen, multi-finger gestures, an air mouse, brightness, monitors, landscape fullscreen.
- ➕ One **Add a device** drawer for all of it: what's found nearby, seven categories, a search that understands brands, IP addresses and pasted IR codes, and a live check that tells you what answers on an address before you add it.

And it wears every **Omarchy theme** 🎨: Tokyo Night, Gruvbox, Rose Pine, Flexoki Light... 23 of them, painted exactly like [Omacalc](https://github.com/omacom-io/omacalc): two colors, a few mixes, iA Writer Mono, nothing else. In **ten languages** 🌍, and it updates itself ⬆️.

> MOTTO: We'll always do [**more**](#roadmap-) 😜


---


## Website & demo 🌐

The OmaControl website is live at <https://omacontrol.vercel.app>. It is the Blood build in [`web/blood`](./web/blood), deployed to Vercel from `web/blood/dist`.

- **Open demo app** buttons open a browser demo of the app in a new tab. Demo data stays in your browser.
- Trailing-slash links (for example `/pricing/` and `/app/devices/`) redirect to the matching page.

> NOTE: The demo app is a web prototype. It does not connect to real TVs, ACs or laptops.


## Screens 📱

Real screenshots from the Android app (Ristretto theme). They are subject to change: we will keep them up to date until version 1.0.

| Devices | TV remote | Channels | Settings |
|:---:|:---:|:---:|:---:|
| ![Devices — network scan and device list](./docs/screenshots/devices.png) | ![TV remote — D-pad, volume and channel keys](./docs/screenshots/remote.png) | ![Channels and apps — number pad and typing](./docs/screenshots/channels.png) | ![Settings — theme, language, updates and about](./docs/screenshots/settings.png) |
| **Add a device** | **Air conditioner** | **Omarchy laptop** | **Theme picker** |
| ![Add a device — nearby devices and category grid](./docs/screenshots/add-device.png) | ![Air conditioner — power, mode, fan and temperature](./docs/screenshots/ac.png) | ![Omarchy laptop — live screen, toggles and trackpad](./docs/screenshots/laptop.png) | ![Theme picker — Ristretto, Catppuccin, Gruvbox and more](./docs/screenshots/themes.png) |

### Reference mockups

<img width="800" alt="OmaControl screens in Tokyo Night" src="./docs/design/omacontrol-screens-tokyo-night.png" />

| No. | Screen | What it does |
|:----|:-------|:-------------|
| 1 | *`Devices`* | Scans your network (SSDP + mDNS) behind an ASCII radar and shows this phone's LAN IP; swipe a device away to remove it (after a confirmation), long-press to rename, archive, move or remove, reorder in Move mode; **Add** opens the drawer below |
| 2 | *`Add a device`* | A sheet over the whole screen that stops at the keyboard: **Found nearby** (TVs and laptops the scan saw), seven category tiles (**Laptops**, **TVs**, **Projectors**, **Air conditioners**, **Any IR remote**, *Smart home* marked *soon*, and **Media**), and **Add manually** (**IP / URL** · **Auto-test** · **IR code**). The search bar finds brands, devices and protocols, grouped with filter chips, and reads what you type: an address is checked live, a pasted IR code is offered for import, `auto` starts the AC auto-test |
| 3 | *`Remote`* | Power, input, mute, the D-pad with an inverted-ink **OK** (or a round one you can swipe), back / home / menu, **VOL** & **CH** rockers, rewind / play / fast-forward, an in-place number pad (**123**) and trackpad. Android TVs ask for their **pairing code** here, once, and get a mic: hold it to talk, or tap it to listen hands-free (a TV that won't take the phone's audio gets the phone's own speech recognizer) |
| 4 | *`Channels & apps`* | A big monospace channel display, **saved channels** (`4002` → **BFMTV**: type the number, **+ save**, name it; tap to tune, **long-press** to rename, **swipe up** to delete), streaming shortcuts, a number pad and **type to TV** |
| 5 | *`AC`* | Air conditioners over IR: power, mode, fan, − 22° +, timer, sleep & swing, plus per-key code import |
| 6 | *`AC setup`* | Tries each built-in protocol, a pasted code, or a code picked in Flipper-IRDB; **Auto scan** runs a warned, cancellable 675-candidate NEC sweep; review a match with **Previous**/**Next** before saving. A new AC is only saved once a code works |
| 7 | *`Settings`* | **Language**, **Theme** (all 23 Omarchy themes, or *Omarchy (live)* on Linux), **Updates** (Stable or Beta, **Check now**), **Omarchy host** (pair, open the desktop; on Linux: paired phones with Disconnect and Revoke), **About** and **Feedback** |
| 8 | *`Laptop desktop`* | The paired Omarchy laptop's live screen on top, five toggles (**Type**, **Audio**, **Mic**, **Air** on Android, **More**) and a big trackpad with 1–5 finger gestures (tap, hold, tap-tap drag, edge/two-finger scroll, 3-finger middle click and workspace swipe, 4- and 5-finger menu, apps, fullscreen, scratchpad and minimize). Swipe up for the **Controls** sheet: brightness kept in sync, the monitor picker, Landscape, Disconnect. **Fullscreen**, turning the phone sideways, or the **rotate** button (Android, even with the rotation lock on) fills the phone with the laptop's screen |

> TIP: Switch between **Devices**, **Remote**, **Channels** and **Settings** with the bottom tabs on phones (or the left sidebar on wider windows). Subpages (AC, AC setup and the laptop) show a **Back** button in the header.

<img width="800" alt="The remote in Flexoki Light, Gruvbox and Rose Pine" src="./docs/design/omacontrol-remote-themes.png" />

> NOTE: These are the reference mockups (`docs/design`), rendered with the real font and theme colors.


## Supported devices 🔌

| No. | Device | How | Pairing | Status |
|:----|:-------|:----|:--------|:-------|
| 1 | *`Samsung`* (Tizen, 2016+) | Wi‑Fi · secure WebSocket `:8002` | press **Allow** on the TV once | ✅ 0.1.0 |
| 2 | *`LG`* (webOS) | Wi‑Fi · SSAP `:3001` / `:3000` + pointer socket | press **Yes** on the TV once | ✅ 0.1.0 |
| 3 | *`Roku`* / Roku TV | Wi‑Fi · ECP HTTP `:8060` | none | ✅ 0.1.0 |
| 4 | *`Android TV`* / Google TV (Freebox Player, Chromecast with Google TV, Sony, TCL, Philips, Hisense, Xiaomi...) | Wi‑Fi · Android TV Remote v2 `:6467` pairing + `:6466` remote | type the 6-character code the TV shows, once | 🧪 0.3.0 |
| 5 | *`Samsung`*, *`LG`*, *`Sony`* TVs | Infrared (the phone's IR blaster) | none | ✅ 0.1.0 |
| 6 | *`Air conditioners`* (fixed & portable): Midea, Coolix, Gree, TCL112, Electra, LG, Samsung, Kelvinator, Haier and Daikin protocols (Comfee, Cecotec, Toshiba, Beko, AUX, De'Longhi...) | Infrared (state-based frames; timers on Midea, Gree, TCL and Haier) | the wizard (**Test** until it beeps), the NEC auto-test, Flipper-IRDB, or a pasted code | 🧪 0.2.2 |
| 7 | *`PJLink projector`* (Class 1) | Wi‑Fi · TCP `:4352` | none, or the projector's PJLink password | 🧪 0.14.6 · Beta (fake-server tests only) |
| 8 | *`Sonos`* soundbar or speaker | Wi‑Fi · UPnP/SOAP `:1400` | none on your LAN | 🧪 Beta (fake-server tests only) |
| 9 | *`Yamaha MusicCast`* soundbar or speaker | Wi‑Fi · HTTP `:80` (`/YamahaExtendedControl/v1/`) | none on your LAN | 🧪 Beta (fake-server tests only) |
| 10 | *`Omarchy laptop`* | Wi‑Fi · mDNS `_omacontrol-host._tcp`, mutual TLS on `:8765` (pairing) / `:8766` (sessions) | approve the **Pair request** on the laptop once | 🧪 0.7.1 |
| 11 | *`Other Linux`* laptop | same host | same | 🧪 beta: input, audio and mic; the screen view needs Hyprland |
| 12 | *Windows, Mac, Fire TV, Panasonic, Vizio, VIDAA, Cast, Kodi, smart home* | — | — | listed as *soon* in the drawer |


## Install ⬇️

| No. | Platform | Get it | Notes |
|:----|:---------|:-------|:------|
| 1 | *`Android`* (8+) | `omacontrol-vX.Y.Z.apk` from [Releases](https://github.com/abraham-ukachi/omacontrol/releases/latest) | Allow *Install unknown apps* once; the app then updates itself in place |
| 2 | *`Omarchy / Linux`* (x86_64) | the one-liner below | Installs the app, the laptop host, the desktop entry and the auto-updater |
| 3 | *`iPhone & iPad`* (iOS 15+) | `omacontrol-vX.Y.Z-unsigned.ipa` from [Releases](https://github.com/abraham-ukachi/omacontrol/releases/latest) | Sideload it with [AltStore](https://altstore.io) / [SideStore](https://sidestore.io) or re-sign it (see below) |

### Omarchy / Linux

Run this once on the laptop (nothing to clone; it needs `curl` and asks for `sudo` only to install the firewall helper):

```sh
curl -fsSL https://raw.githubusercontent.com/abraham-ukachi/omacontrol/main/scripts/install_release.sh | bash -s -- --auto-update
```

It installs the newest release into `~/.local` (verified against the release's `SHA256SUMS`): `omacontrol`, `omacontrol-host`, the launcher entry and icon, the root-owned network helper in `/usr/local/lib/omacontrol`, and `omacontrol-update` with a systemd **user** timer. Leave out `--auto-update` to install once without the timer.

### Set up the laptop

1. Install OmaControl on the laptop (above) and launch it: the app starts the laptop host by itself.
2. On the phone, tap **Add → Laptops → Omarchy**, or the laptop's card under **Found nearby**. No card? Type its address (`192.168.1.20`, `omarchy-x1.local` or `http://…:8765`): the drawer checks it live.
3. A **Pair request** pops up on the laptop, always on top: press **Approve**. That's it.

Both devices must be on the same network; discovery uses mDNS (UDP `5353`), so changing DHCP addresses are fine. The host ports (TCP `8765`, `8766`) only need to be open to private ranges: the installer does that, and when a firewall still blocks them, **Settings › Omarchy host** shows *Blocked* and an **Allow network access** button (ufw or firewalld, `10.0.0.0/8`, `172.16.0.0/12`, `192.168.0.0/16`). Input uses `ydotool` (your user in the `input` group), the screen `grim`, brightness `/sys/class/backlight` or `brightnessctl`, monitors `hyprctl`; a control only shows on the phone when the laptop can actually do it.

### Automatic updates

| No. | Where | How |
|:----|:------|:----|
| 1 | *`Linux`* | The timer checks GitHub 30 s after boot, then **every minute** (cheaply: an `ETag` and `If-None-Match`, so an unchanged list is a `304`). A newer release for your channel is checked against `SHA256SUMS` and installed without `sudo`; the previous binaries come back if it fails. A running app is never killed: restart it to use the update |
| 2 | *`Android`* | While open: checks every minute, offers **Update** / **Later**, downloads the APK, verifies it and hands it to the system installer |
| 3 | *`iOS`* | Offers the new version and opens its release page |

Pick **Stable** or **Beta** in **Settings › Updates** (a beta build follows Beta until you change it).

```sh
omacontrol-update --check                                   # what would be installed, if anything
omacontrol-update --now                                     # check and install right away
systemctl --user list-timers omacontrol-update.timer        # when it runs next
journalctl --user -u omacontrol-update                      # what it did
curl -fsSL https://raw.githubusercontent.com/abraham-ukachi/omacontrol/main/scripts/install_release.sh | bash -s -- --no-auto-update   # turn it off
```

### iPhone and iPad

iOS only runs signed apps, so sideload the unsigned `.ipa` with a tool that signs it with your Apple ID: **AltStore** or **SideStore** with a free Apple ID (apps expire after **7 days**; they refresh them for you), or re-sign it with a paid Apple Developer account (CI also attaches a signed `.ipa` when the `IOS_*` secrets exist). On iOS, OmaControl controls **network TVs**; iPhones have **no IR blaster**, so IR TVs and air conditioners are hidden, and the TV mic isn't on iOS yet. Allow **Local Network** access when iOS asks.


## Tech stack & versions 🧰

Versions as built on 2026-12-16:

| No. | Tool | Version | Notes |
|:----|:-----|:--------|:------|
| 1 | [Rust](https://www.rust-lang.org) | **stable** (1.100) | Edition 2021. Release profile: `opt-level = "s"`, LTO, stripped. |
| 2 | [Slint](https://slint.dev) | **1.18** | The UI (`app/ui/*.slint`), translated with bundled gettext catalogs. Android: `backend-android-activity-06` + FemtoVG; desktop: winit + Skia. |
| 3 | [tungstenite](https://github.com/snapview/tungstenite-rs) + [rustls](https://github.com/rustls/rustls) | **0.24** / **0.23** | WebSockets to Samsung & LG (self-signed TV certificates accepted on the LAN only), mutual TLS to the laptop. |
| 4 | [ureq](https://github.com/algesten/ureq) | **2.12** | Roku ECP, UPnP descriptions, Flipper-IRDB, update checks and the feedback form ([Web3Forms](https://web3forms.com)). |
| 5 | [rsa](https://github.com/RustCrypto/RSA) + [rcgen](https://github.com/rustls/rcgen) + [x509-parser](https://github.com/rusticata/x509-parser) | **0.9** / **0.13** / **0.16** | Android TV pairing, and the phone's and laptop's certificates. |
| 6 | [jni](https://github.com/jni-rs/jni-rs) | **0.21** | Android: the IR blaster, haptics, speech, sensors, audio, rotation and the installer. |
| 7 | [objc2](https://github.com/madsmtm/objc2) | **0.5** | iOS: haptics, links and the phone's language. |
| 8 | [cargo-apk](https://github.com/rust-mobile/cargo-apk) + [XcodeGen](https://github.com/yonaskolb/XcodeGen) | latest | The APK and the iOS app (see [`.github/workflows/android.yml`](./.github/workflows/android.yml)). |
| 9 | [iA Writer Mono](https://github.com/iaolo/iA-Fonts) | S | The font of Omacalc, bundled under the SIL OFL 1.1. |


## How it works 🦀⚡

| No. | Piece | File | What it does |
|:----|:------|:-----|:-------------|
| 1 | *`Discovery`* | [crates/omacontrol-core/src/discovery.rs](./crates/omacontrol-core/src/discovery.rs) | SSDP `M-SEARCH` per brand and mDNS for `_androidtvremote2._tcp`; reads each TV's friendly name |
| 2 | *`Add drawer`* | [catalog.rs](./crates/omacontrol-core/src/catalog.rs), [probe.rs](./crates/omacontrol-core/src/probe.rs), [app/ui/add.slint](./app/ui/add.slint), [app/src/add.rs](./app/src/add.rs) | What can be added (supported, beta or soon) and its grouped search; the smart input (address, IR code, `auto`); the live check that knocks on every supported port at once (`6466/6467`, `8001/8002`, `3000/3001`, `8060`, `8765`, `4352`, `1400`, `.local` names over mDNS) and picks the best match |
| 3 | *`Protocols`* | [crates/omacontrol-core/src/tv/](./crates/omacontrol-core/src/tv) | One module per brand behind the same `Remote` trait (`press`, `type_text`, `launch`): Samsung, LG, Roku, Android TV, Beta PJLink, Beta Sonos and Beta MusicCast; Android TV speaks protobuf over TLS with its own certificate, tested against a fake TV |
| 4 | *`Infrared`* | [ir.rs](./crates/omacontrol-core/src/ir.rs), [ir_import.rs](./crates/omacontrol-core/src/ir_import.rs), [ir_database.rs](./crates/omacontrol-core/src/ir_database.rs) | NEC, Samsung32, Sony SIRC & Pronto → pulse patterns and TV code sets; pasted Pronto, raw, Flipper `.ir` and LIRC codes; Flipper-IRDB's AC and AV category files (CC0-1.0, internet required) |
| 5 | *`Air conditioners`* | [crates/omacontrol-core/src/ac.rs](./crates/omacontrol-core/src/ac.rs) | The 10 protocols' state frames, timers, imported codes, the NEC sweep, and the state the remote keeps (IR is one way) |
| 6 | *`Laptop host`* | [crates/omacontrol-core/src/host/](./crates/omacontrol-core/src/host), [crates/omacontrol-host/](./crates/omacontrol-host) | Pairing with approval, mutual-TLS sessions, a 10 fps screen stream on its own connection, input through `ydotool`, audio both ways, brightness, monitors, a 500 ms heartbeat that shows a dropped link within ~2 s |
| 7 | *`Gestures`* | [crates/omacontrol-gestures/](./crates/omacontrol-gestures) | One- through five-finger scroll, taps and swipes on the trackpad and in fullscreen ([docs/desktop-controls.md](./docs/desktop-controls.md)) |
| 8 | *`Updates`* | [update.rs](./crates/omacontrol-core/src/update.rs), [app/src/updates.rs](./app/src/updates.rs), [scripts/omacontrol-update](./scripts/omacontrol-update) | The newest release for your channel by SemVer, `ETag` checks, `SHA256SUMS`, rollback |
| 9 | *`Themes`* | [crates/omacontrol-core/src/theme.rs](./crates/omacontrol-core/src/theme.rs) | The 23 Omarchy themes and Omacalc's color mixing; *Omarchy (live)* follows `colors.toml` on Linux |
| 10 | *`Store`* | [crates/omacontrol-core/src/store.rs](./crates/omacontrol-core/src/store.rs) | Devices, tokens, saved channels, the pairings and your settings, in one JSON file (saved atomically, with a backup) |
| 11 | *`App`* | [app/src/lib.rs](./app/src/lib.rs) | Wires the UI to the core; a worker thread does all the talking to TVs, the IR blaster and the network, so the UI never waits |
| 12 | *`Platform bits`* | [app/src/android_*.rs](./app/src), [app/src/ios.rs](./app/src/ios.rs), [ios/](./ios) | IR blaster, haptics, links, speech, sensors, audio, rotation and the installer through JNI; the iOS glue and Xcode project |


## Build & run 🛠️

```sh
cargo test --workspace                 # every test, no TV needed
cargo test -p omacontrol-core --release -- --ignored   # + Android TV pairing against a fake TV
cargo run -p omacontrol                # the app on your desktop
cargo run -p omacontrol-host           # the laptop host on its own
cargo apk run --lib -p omacontrol      # on your Android phone (NDK + cargo-apk)
ios/generate.sh && open ios/OmaControl.xcodeproj   # on your iPhone (macOS, Xcode, xcodegen)
python3 scripts/check_translations.py  # the ten catalogs agree
```

On Arch/Omarchy, building from source needs `sudo pacman -S --needed base-devel pkgconf fontconfig libxkbcommon wayland`, then `cargo install --locked --path app`. Every push to `main` builds the APK, the Linux bundle and the iOS app in GitHub Actions; **every tag ships all three** plus a `SHA256SUMS` on its release.

OmaControl follows the system language by default; pick another in **Settings**. Every screen is translated into German, Spanish, French, Hindi, Italian, Japanese, Portuguese, Russian, Turkish and Simplified Chinese; English covers the rest.


## Security and trust 🔐

The phone-to-laptop link is **LAN-only** (mDNS discovery, direct TCP `8765`/`8766`, no relay), every phone needs your **explicit approval** on the laptop, and every session is **mutual TLS** with the certificates exchanged at pairing. A paired phone can use the laptop's keyboard and pointer, see its screen, set brightness and monitors, listen to its audio and feed it a microphone. **Settings › Omarchy host › Paired phones** (on the laptop) lists each phone with **Disconnect** and **Revoke**: revoking ends its live session at once and refuses its certificate from then on. TLS to TVs accepts self-signed certificates only on the local network. Details: [docs/host-security.md](./docs/host-security.md).


## Roadmap 🗺️

The [GitHub 1.0 milestone](https://github.com/abraham-ukachi/omacontrol/milestone/1) tracks delivery.

### Shipped

- [x] 📺 Samsung, LG, Roku and Android TV / Google TV over Wi‑Fi; Samsung, LG and Sony over IR
- [x] ❄️ Air conditioners over IR: 10 protocols, timers, the wizard, the NEC auto-test, Flipper-IRDB and pasted codes
- [x] 🎙️ Android TV voice search
- [x] 💻 The paired Omarchy laptop: live screen, trackpad gestures, typing, audio, mic, air mouse, brightness, monitors, landscape fullscreen and rotate
- [x] ➕ The Add a device drawer: found nearby, categories, grouped search, live address check
- [x] ⬆️ Auto-updates with Stable and Beta channels
- [x] 🎨 All 23 Omarchy themes, 🌍 ten languages, 🍎 iOS (unsigned `.ipa`)

### Still to do for 1.0

- [ ] 🍎 **iOS at parity**: the TV mic, and the `.ipa` validated on real devices.
- [ ] 🐧 **Other Linux, Windows and Mac laptops**: the screen view beyond Hyprland, then hosts for the other systems.
- [ ] 🔊 **More AV devices**: soundbars (Yamaha MusicCast, HEOS), set-top boxes, Fire TV, Vizio, Panasonic, VIDAA.
- [ ] 🏠 **Smart home and media**: Hue, Tuya, Matter; Cast, Kodi.
- [ ] 🎮 **Xbox and PlayStation 5** through their supported interfaces.
- [ ] ✅ **1.0 gates**: supported devices and limits documented, core flows validated on real hardware, signed builds.
- [ ] 🌍 **Localization**: reviewed translations, toward 50 languages.


## More

Made with 🫶🏽 in Marseille by [Abraham Ukachi](https://github.com/abraham-ukachi). Design language from [Omarchy](https://omarchy.org) & [Omacalc](https://github.com/omacom-io/omacalc) by DHH and the Omarchy team (not affiliated).

License: [MIT](./LICENSE).
