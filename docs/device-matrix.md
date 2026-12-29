# Device Family Compatibility Matrix

This matrix tracks every device family OmaControl supports today or plans for issue [#5](https://github.com/abraham-ukachi/omacontrol/issues/5). It separates **official, documented, or open-standard interfaces** from proprietary or reverse-engineered protocols, and marks nothing validated until tested on real hardware.

## Current baseline (v0.14.7)

| Family | Status | Discovery / setup | Pairing | Transport & ports | Supported commands | Limitations |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| **Samsung TV (Tizen, 2016+)** | Supported | SSDP `RemoteControlReceiver:1`, manual IP | Press **Allow** on TV once (token saved) | Secure WebSocket TCP `8002` (fallback `8001`) | Power, input, nav, OK, volume, mute, channel, digits, media, text, app launch | Self-signed LAN TLS only |
| **LG TV (webOS)** | Supported | SSDP `webos-second-screen:1`, manual IP | Press **Yes** on TV once (client key saved) | SSAP WebSocket TCP `3001`/`3000` + pointer socket | Power, input, nav, OK, volume, mute, channel, digits, media, text, app launch | Some older models use `3000` (non-TLS) |
| **Roku / Roku TV** | Supported | SSDP `roku:ecp`, manual IP | None | ECP HTTP TCP `8060` | Power, input, nav, OK, volume, mute, channel, digits, media, text, app launch | No authentication on LAN |
| **Android TV / Google TV** | Beta (validated on Freebox Player) | mDNS `_androidtvremote2._tcp`, DIAL SSDP, manual IP | 6-character on-screen code (TLS cert) | Android TV Remote v2 TCP `6467` (pair) / `6466` (remote) | Power, nav, OK, volume, mute, channel, digits, media, text, voice search (stream or phone STT) | Voice streaming depends on TV firmware |
| **IR TVs (Samsung, LG, Sony)** | Supported | Manual brand selection | None | Phone IR blaster (Samsung32, NEC, Sony SIRC 12-bit) | Power, input, nav, OK, volume, mute, channel, digits; media on Samsung/LG | Android with IR hardware only; one-way |
| **Air conditioners (IR)** | Beta | Wizard, NEC auto scan, Flipper-IRDB, paste | None | Phone IR blaster (10 built-in protocols + raw/Pronto/LIRC/Flipper) | Power, mode, fan, temp, timer (Midea/Gree/TCL/Haier), sleep, swing | Android with IR hardware only; one-way |
| **Omarchy / Linux host** | Beta | mDNS `_omacontrol-host._tcp`, manual IP/hostname | Explicit approval on laptop (60 s prompt) | Mutual TLS TCP `8765` (pair) / `8766` (session) | Keyboard, 1–5 finger trackpad, air mouse, screen view, brightness, monitors, audio out, phone mic | Full screen/monitor controls require Hyprland; multi-finger & air mouse are Android-only |

## Issue #5 expansion families

| Family | Interface class | Discovery / setup | Pairing / auth | Transport & ports | Planned baseline commands | Real-hardware validation & limits |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| **Projectors (PJLink)** | Open standard (JBMIA Class 1 implemented; Class 2 not implemented) | Manual IP / Add › Projectors › PJLink (`tv:pjlink`); probe checks TCP `4352` | None (`PJLINK 0`) or MD5 nonce + password (`PJLINK 1 <nonce>`) | TCP `4352`, ASCII terminated with `\r` | `POWR` (power/state), `INPT` / `INST` (input switch/list), `AVMT` (AV/video/audio mute), `ERST` (error status), `LAMP` (hours), `INFO` / `NAME` / `INF1` / `INF2` / `MANUF` / `MODEL`; remote: power, mute, next input | **Implemented — Beta / untested.** Verified against fake TCP servers in unit tests only; real-projector validation is pending. Class 2 (`FREZ`, speaker volume/mute, UDP search) is not implemented. No `\n` after `\r`. |
| **Projectors (Android TV / IR)** | Existing stack | Existing `_androidtvremote2._tcp` or manual IR | Same as Android TV / none for IR | Same as Android TV or IR (`NEC`, Pronto, raw, Flipper `.ir`) | Same as TV / IR remote | Android TV projectors should work via existing pairing; IR projectors need per-model code files. |
| **Soundbars & AV devices (IR)** | Existing IR stack + Flipper-IRDB category browser | Manual IR code paste / Flipper-IRDB (`ir:irdb` category browser: SoundBars, Audio_and_Video_Receivers, Streaming_Devices, Blu-Ray, DVD_Players, Cable_Boxes, TVs, Projectors) | None | Phone IR blaster (`38 kHz` NEC / Samsung32 / Sony / Pronto / raw) | Browse a category → brand → `.ir` file, tap a supported code to copy it, paste into the IR import flow (per-code playback) | **Beta / untested as a dedicated family.** One-way; Android with IR hardware only. Codes are filtered to signals OmaControl can play over a phone IR blaster. |
| **Soundbars (Sonos)** | Documented local UPnP/SOAP | SSDP / UPnP device description | None on LAN | HTTP/SOAP TCP `1400` (`/xml/device_description.xml`, `AVTransport`, `RenderingControl`) | Play, pause, stop, volume, mute | **Not implemented / not validated.** Needs a Sonos speaker/soundbar to validate. |
| **Soundbars (Yamaha MusicCast)** | Official vendor HTTP API | SSDP / manual IP | None on LAN | HTTP REST (`/YamahaExtendedControl/v1/...`) | Power, input, volume, mute, playback | **Not implemented / not validated.** MusicCast models only. |
| **Soundbars (Denon / Marantz HEOS)** | Official vendor CLI | SSDP / manual IP | None on LAN | Raw TCP CLI port `1255` (`heos://...`) | Play/pause, volume, mute, input/source, zone state | **Not implemented / not validated.** HEOS-enabled models only. |
| **Set-top boxes (Android TV / Roku)** | Existing stack | Existing mDNS / SSDP / manual IP | Same as Android TV / none for Roku | TCP `6466`/`6467` or `8060` | Full existing TV remote + channels + typing | Freebox Player / Android TV boxes already use this path; other boxes unvalidated. |
| **Set-top boxes (IR / CEC)** | Existing IR or TV pass-through | Manual IR paste / TV HDMI-CEC | None | Phone IR blaster or paired TV's CEC link | Power, nav, OK, channel, volume (model dependent) | Proprietary IPTV boxes without Android TV or IR are not supported. |
| **Xbox (One, Series X\|S)** | **No official public local control API** for retail consoles | None officially documented for retail control | Dev-only WDP cert / cloud OAuth for XSAPI | HDMI-CEC (via TV) or IR (Xbox One only; dropped on Series X\|S) | Via TV HDMI-CEC: power sync, basic nav/media where TV supports it | **Not implemented / not claimed.** Cloud Xbox Services REST API (XSAPI) does not provide local remote control; Windows Device Portal REST API applies only to Dev Mode/Dev Kits. Community SmartGlass (`xbox-smartglass-core`) is undocumented/reverse-engineered and is not represented as official vendor support. |
| **PlayStation 5** | **No official public local control API** for retail consoles | None officially documented for retail control | Proprietary Remote Play requires PSN account token; single active session | HDMI Device Link (HDMI-CEC) via paired TV | Via TV HDMI-CEC: power sync, basic nav/playback where TV supports it | **Not implemented / not claimed.** No official local HTTP/REST/TCP control API exists. Sony Remote Play allows only one active session and triggers HDMI-CEC wake if enabled. Community Remote Play clients are reverse-engineered and not represented as official vendor support. |

## Policy for consoles and closed ecosystems

- OmaControl does **not** bypass console authentication, encryption, or access controls.
- Undocumented/reverse-engineered protocols are not labeled as officially supported.
- No family in the expansion table is marked **Supported** in `catalog.rs` or `README.md` until at least one real representative device is tested and its model-specific limits are recorded here.

## Recommended implementation order (when test hardware is available)

1. **Validate PJLink Class 1 projectors** (TCP `4352`) on real hardware — implementation and fake-server tests are in place (Beta / untested); capture model-specific quirks and decide whether Class 2 is worth adding.
2. **Validate the Flipper-IRDB AV category browser** on real IR hardware, then add dedicated per-family IR profiles where one-way generic code playback is not enough.
3. **One documented local audio API** matching available test hardware (Sonos `:1400`, Yamaha MusicCast HTTP, or HEOS `:1255`).
4. **Set-top boxes**: document verified Android TV / Roku boxes; add non-TV IR profiles only where a real box needs them.
5. **Xbox / PS5**: keep honest HDMI-CEC / IR documentation only unless an official, documented local control interface becomes available.
