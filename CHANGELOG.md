# Changelog

All notable changes to this project will be documented in this file. Versions follow [SemVer](https://semver.org), see [CONTRIBUTING.md](./CONTRIBUTING.md#git-commit-messages) for the commit guidelines.

## [Unreleased]

## [0.14.8] - 2027-01-01

### Fixed
- :tv: **Android TV and Google TV settings drawer on a held Menu key.** Holding Menu on the remote now sends a held Home key for 1.2 s, which opens the TV's Quick Settings drawer from the right, also over an app. A held Menu key did nothing on most Android TVs. Not tested on a real Android TV yet.

## [0.14.7] - 2026-12-29

### Fixed
- :mag: **Projectors in the Add devices grid.** Added a **Projectors** category with tiles for PJLink network projectors and Flipper-IRDB projector codes, so projectors are visible from the Add devices drawer without scrolling through the TV list.

## [0.14.6] - 2026-12-29

### Added
- :tv: **Beta PJLink Class 1 projector support (untested on real hardware).** Add a PJLink projector by IP on TCP `4352` with an optional password and control power, mute and next input; the address check now detects port `4352`, and the protocol also queries info, lamp hours and error status. Verified against fake TCP servers in unit tests only; see `docs/device-matrix.md`.
- :mag: **Flipper-IRDB AV category browser.** Open the IR database from Any IR remote to browse ACs, projectors, soundbars, AV receivers, streaming devices, Blu-ray/DVD players, cable boxes and TVs; tap a playable code to copy it for pasting into the IR import flow.
- :memo: **Device matrix and 1.0 release docs.** Added `docs/device-matrix.md` (families, interfaces and limits) and `docs/release-1.0.md` (support matrix, hardware validation checklist and release runbook).

## [0.14.5] - 2026-12-29

### Added
- :hand: **Four- and five-finger trackpad gestures (Android).** Four fingers: tap toggles the Omarchy menu (`Super+Space`), swipe up toggles fullscreen (`Super+F`), swipe down toggles the scratchpad (`Super+S`). Five fingers: tap opens Apps (`Super+Alt+Space`), swipe up toggles fullscreen (`Super+F`), swipe down minimizes the focused window (`Super+M`). Sideways swipes still switch workspaces, and scroll ticks are suppressed once four or five fingers are down.
- :memo: **Desktop controls and host limits documentation.** Added `docs/desktop-controls.md` and refreshed `README.md` to match the bottom-tab / sidebar navigation and 1–5 finger gestures.

### Fixed
- :iphone: **Landscape fullscreen rotation on Android.** Unlocked the activity manifest (`orientation = "unspecified"`, while locking non-desktop pages to portrait at runtime) so HyperOS / Android 14+ honour runtime orientation requests, requested landscape before entering fullscreen from the rotate button, and added a fixed `LANDSCAPE` / `REVERSE_LANDSCAPE` fallback if `SENSOR_LANDSCAPE` leaves the window upright.
- :bug: **Serialized gesture unit tests.** Guarded the global gesture recognizer state with a test mutex to stop parallel CI races.

## [0.14.4] - 2026-12-28

### Fixed
- :bug: **Navigation tabs span the full width.** Fixed a layout constraint where the 23px tab icon squeezed all four tabs to the left in both the bottom bar and the desktop sidebar. Bottom tabs now share four equal-width slots with cleaner active-dot spacing.

## [0.14.3] - 2026-12-28

### Added
- :lipstick: **Bottom tabs and a desktop sidebar.** Devices, Remote, Channels and Settings are one tap away, with the TV-guide icon for Channels. On wider windows the tabs move to a left sidebar automatically.
- :arrow_left: **Header Back with a real back stack.** Subpages (AC, AC setup and the laptop) show a Back button in the header, and closing the laptop returns to Devices.

### Fixed
- :bug: **Tap ripples stay inside their own key.** Ripples are clipped to the rounded key, each half of the VOL/CH rockers, every D-pad arrow and OK, and the trackpad.

## [0.14.2] - 2026-12-26

### Fixed
- :bug: **Remote key ripple.** The tap ripple stays inside the key (no more bleed-out) and now shows on every remote key, including the VOL/CH rockers, D-pad and trackpad.
- :bug: **Hold-to-repeat responds right away.** Repeatable remote keys and rockers fire on press, then keep repeating while held.
- :bug: **Paired laptop status stays put.** Background laptop discovery no longer overwrites a paired/connected host status with a "no host found" or "select a host" message.

## [0.14.1] - 2026-12-24

### Added
- :computer: **Laptops on the Devices screen.** Paired and nearby Omarchy laptops appear in a **Laptops** section at the top of Devices, with discovery on launch: tap a paired laptop to open its desktop right away, or a nearby one to pair, without going through Settings.
- :repeat: **Hold-to-repeat on the remote.** Holding the VOL/CH rockers, the D-pad arrows, rewind/forward and the keypad's CH/VOL keys repeats the press after ~400 ms and keeps repeating every 130–180 ms, like a real remote; OK and one-shot keys stay single presses.

### Fixed
- :bug: A custom host port typed by address is used even when another host answers on the default port.

## [0.14.0] - 2026-12-16

The first stable release since 0.5.0: the Stable update channel offers it. 0.12 and 0.13 rebuilt the laptop's desktop page; 0.14 brings one drawer to add everything.

### Highlights since 0.11
- :lipstick: **A calmer desktop page** (0.12): the laptop's live screen on top, five toggles (Type, Audio, Mic, Air, More), a big trackpad with every gesture, and a Controls sheet for brightness (kept in sync with the laptop), monitors and Disconnect.
- :iphone: **Landscape fullscreen and the rotate button** (0.12, 0.13): fullscreen, turning the phone sideways or the rotate button (Android, even with the rotation lock on) fills the phone with the laptop's screen.
- :zap: **A snappier link** (0.13): a 10 fps screen stream on its own connection, so taps never wait behind a frame; drags land where you aim on high-resolution monitors; a dropped link shows within ~2 s and redials.

### Added
- :heavy_plus_sign: **The Add a device drawer.** **Add** on the Devices screen opens a sheet over the whole window that ends at the keyboard's top: the subnet, a search bar, **Found nearby** (TVs and Omarchy laptops the last scan saw, as cards: tap a TV to open it, a laptop to pair with it), six category tiles with a dot for what was found (**Laptops**, **TVs**, **Air conditioners**, **Any IR remote**, and *Smart home* and *Media* marked *soon*), and a fixed **Add manually** row (**IP / URL** · **Auto-test** · **IR code**).
  - **Laptops**: Omarchy, *Other Linux* (beta: the screen view needs Hyprland), Windows and Mac (*soon*), add by IP or hostname, and a link to the set-up steps. The laptop screen walks through *Reach the laptop* → *Approve on the laptop* → *Ready*, checking the address live.
  - **TVs**: a grid of brands (Samsung, LG, Roku, Google TV, Sony, Philips, TCL, Hisense, Xiaomi, Freebox; Fire TV, Panasonic, Vizio, VIDAA *soon*), **IR TV** (Samsung, LG, Sony codes built in) and *Other TV*. A network brand asks for its address and is added as that brand.
  - **Air conditioners**: *Don't know the brand?* (the code wizard), each of the 10 built-in protocols (opens setup on that protocol), and **Flipper-IRDB** (search, then the picked code is tested in setup).
  - **Any IR remote**: import a code, the NEC auto-test, IR TVs, Flipper-IRDB.
  - **Search** finds brands, protocols, aliases (Beko → Coolix, Freebox → Android TV) and nearby devices, grouped by category with filter chips, the match highlighted. It also reads what you type: an address (IPv4, a hostname, `host:port` or a URL) gets an *Add by IP* card with a live check, a pasted Pronto/raw/Flipper/LIRC code an *Import* card, and `auto` starts the AC auto-test.
  - **Add manually › IP / URL** knocks on every supported port at once (Android TV `6466/6467`, Samsung `8001/8002`, LG `3000/3001`, Roku `8060`, the laptop `8765` or the port you typed), resolves `.local` names over mDNS, shows ✓ or *no answer* per type, and offers **Add as** the best match. Checks start 350 ms after the last keystroke and only the newest one shows.
  - *Soon* items carry a dashed tag; tapping one says so instead of pretending.
- :mag: The Devices scan also looks for laptops (`_omacontrol-host._tcp`) at the same time, for the drawer's nearby cards.
- :computer: A laptop can be paired by address, not only through discovery; a laptop already paired is found again by its address.
- :globe_with_meridians: Every new screen string in all ten languages.

### Changed
- :wastebasket: The old Add footer (IP field, Omarchy Laptop, IR brands, Air conditioner) is gone: all of it lives in the drawer.
- :snowflake: A new air conditioner from the drawer is still only saved once a code works (the wizard's *It works*, a found NEC code, or a Flipper-IRDB or pasted code you tested); closing setup forgets it. A pasted code arrives prefilled in setup, and `auto` opens the sweep's warning.
- :white_check_mark: Tests: core (`probe`: address and URL parsing, the smart input, port plan, best match, a concurrent loopback check, mDNS `A` query and answer; `catalog`: soon items, views, grouped and translated search) and app (search groups and chips, drill-ins, check rows).

## [0.13.0-beta] - 2026-12-16

### Added
- :arrows_counterclockwise: **A rotate button on the desktop page** (Android). Next to the fullscreen button over the laptop's screen, on the fullscreen rail and as **Landscape** in the Controls sheet: one tap turns the page into landscape fullscreen (black bars, system bars hidden) even with the phone's rotation lock on (the activity asks for `SENSOR_LANDSCAPE`, so either way round works). Tap it again, or the way out, to go back upright. Screen readers read each button's name (*Rotate to landscape*, *Back to portrait*, *Exit fullscreen*, *Fullscreen*), in all ten languages.
- :heartbeat: **Dropped sessions show within ~2 s.** A quiet session is pinged every 500 ms and every reply must come within 1.5 s (3 s for the commands that run a tool on the laptop, longer for long texts), so a Wi-Fi drop or a sleeping laptop dims the picture under *Connection lost · reconnecting…* within two seconds instead of after fifty failed frames (~5 s). The phone redials every second (1.5 s connect timeout) and picks up where it was; after 8 silent seconds it ends the session with the usual error. Input made while the link is down is dropped instead of waiting out a dead socket.

### Fixed
- :iphone: **The desktop page didn't turn sideways** (reported on a POCO X6 Pro, Android 14 / HyperOS). The APK's manifest was right (`configChanges` `0xDF0` = orientation, screenSize, screenLayout, smallestScreenSize, keyboard, keyboardHidden, navigation; `screenOrientation` portrait), so the activity was never restarted; what failed was the turn itself: the page only asked for a sensor orientation once, from the session thread after a fresh connect (never when coming back to a live session), and (most likely, as nothing else in the path can fail silently) that run-time `FULL_SENSOR` request after a `portrait` manifest wasn't honoured on that build. Now the page asks again every time it shows, uses `FULL_USER` (turns with the phone when auto-rotate is on, respects the rotation lock), and a small accelerometer watchdog backs it up: phone held sideways for 0.7 s with auto-rotate on but the window still upright, it asks for `SENSOR_LANDSCAPE` outright, and back upright it lets go. Leaving fullscreen while sideways keeps the page upright only until you hold the phone upright again. Every request is logged (`adb logcat -s OmaControl`) with the requested and current orientation and the auto-rotate setting.
- :dart: **Drags land where you aim on high-resolution monitors.** The pointer's scale came from the frame's size, a 720-pixel JPEG, so on a 2880×1800 panel a sweep across the picture or the trackpad only crossed half the screen (or a quarter). The host now sends each monitor's size in the compositor's layout (the mode divided by its scale, turned with its transform: the space the pointer moves in) with the monitor list and with every frame, and the phone scales drags by it. Older hosts fall back to the monitor's mode.
- :zap: **Clicks and keys no longer wait behind a frame.** The capture (a `hyprctl`, a `grim` and an ImageMagick run per frame) ran on the same connection and thread as input, so a tap queued behind it. Frames now come on a connection and a thread of their own: a 0.13 host streams them (`ScreenStream`, 10 fps) and skips a frame rather than queueing it when the phone is behind, and the phone skips one while the page is still drawing the last. Capture is one process: `grim` scales to the frame size itself (`-s`) and writes the JPEG; ImageMagick is only the fallback for an old `grim`. The host reads `hyprctl monitors` twice a second instead of once per frame, and always captures one monitor (the focused one) instead of the whole layout when none was named. A 0.12 host still works: the phone asks it for each frame, on the separate connection too.
- :raised_hands: **Two- and three-finger gestures only start on the trackpad** (upright) **or the laptop's screen** (fullscreen). They were recognized anywhere in the window, so two fingers on the Controls sheet or the fullscreen rail scrolled the laptop or switched its workspace. The first finger now decides: a touch that starts on the sheet, the rail, a button or the brightness slider is theirs alone.
- :bulb: **The brightness no longer disappears when `hyprctl monitors` fails.** It only travelled inside the monitor list, so a busy or missing `hyprctl` hid the slider. A 0.13 host answers `BrightnessGet` on its own, and the phone polls it separately from the monitors.

### Changed
- :handshake: Protocol: still version 1 and compatible both ways. New capabilities (`frame_stream`, `brightness`) say what a host can do; new fields (`MonitorInfo.logical_width/height`, `ScreenFrame.source_width/height`) are optional; older phones and hosts ignore what they don't know.
- :white_check_mark: Tests: core (liveness timings, pointer scale, logical sizes, old/new wire shapes), host (layout sizes from `hyprctl`, `grim -s` factor, monitor choice, a frame stream on its own connection while pings answer, per-frame asks to an older host, brightness on its own) and gestures (two fingers starting on the sheet, a three-finger swipe on the rail, a cancelled outside touch).

## [0.12.1-beta] - 2026-12-15

### Fixed
- :lipstick: The desktop page's trackpad fills the space under the icon row again: the row, the header, the screen and the peek strip no longer stretch, so the gap above the trackpad is gone and the pad takes the bottom ~40% as designed.
- :lipstick: The Controls sheet's Type and Fullscreen lines are short enough to read in full on a phone (*type text on the laptop*, *edge to edge; or turn the phone*).

## [0.12.0-beta] - 2026-12-15

### Changed
- :lipstick: **A calmer desktop page.** The header shows the laptop's name and *Connected · N fps* (the live rate) with the session menu. The laptop's screen sits on top, letterboxed to its own shape, with a small fullscreen button. Under it, one row of five round, labelled toggles: **Type** (the text bar, right above the keyboard), **Audio** (the laptop's sound on the phone), **Mic** (the phone as the laptop's mic), **Air** (the gyroscope air mouse, Android only) and **More**. The trackpad fills the rest, with the scroll strip on its right edge and a faint reminder of its gestures; every gesture stays (tap, hold for right-click, tap-tap drag, edge and two-finger scroll, three-finger tap for a middle click, three-finger swipe for workspaces). A peek strip at the bottom shows the brightness and the current monitor; swipe it up (or tap More) for the **Controls** sheet: a large brightness slider (when the laptop has a backlight), the monitor picker with each monitor's size (when there is more than one), every toggle with a line on what it does, the trackpad's gestures, and **Disconnect**. Swipe it down or tap outside to close it. The old wall of buttons is gone.
- :iphone: **Landscape fullscreen.** Fullscreen, or simply turning the phone sideways on the desktop page, fills the whole phone with the laptop's screen, edge to edge with black bars (never cropped), and hides the status and navigation bars (immersive: swipe from an edge to peek at them). Tapping and dragging on the screen still drives the pointer. A translucent rail on the right carries Type, Audio, Mic, brightness and the way out; it hides after 3 s and a tap on the right edge brings it back. Turning back upright leaves fullscreen when turning sideways started it; leaving fullscreen while sideways keeps the page upright until you ask for fullscreen again. iOS keeps the app upright for now, so its fullscreen is the button.

### Fixed
- :bug: **Fullscreen didn't fill the phone.** The system bars were hidden with `View.setSystemUiVisibility` called from Slint's native thread; Android only allows that on the UI thread, threw `CalledFromWrongThreadException` and the error was swallowed, so the bars stayed and fullscreen kept their room (and a sideways phone kept the notch's strip too). A small Java helper now does it on the UI thread with `WindowInsetsController` (hide status and navigation bars, show transient bars by swipe; the old flags below Android 11), draws into the cutout while immersive, and the activity handles rotation in-process (`configChanges`) with the Slint window resized on every configuration change.
- :bug: **The brightness slider now follows the laptop.** It only ever showed the level read when the page opened (or a monitor was focused): dragging didn't move it, changes made on the laptop never reached it, every touch move queued a blocking round trip (one `brightnessctl` process each) so the backlight lagged behind the finger, and the host read the level with `brightnessctl get`/`max` but set it with `brightnessctl set N%`, two different conversions. Now the host reads `/sys/class/backlight` (the panel's own backlight: firmware, then platform, then raw) and sets the same device with the same rounding, as percent of `max_brightness` (through the `brightness` file when writable, `brightnessctl -d <device> set <raw>` otherwise), and answers with the level it reads afterwards. The phone sends at most one level every 100 ms while you drag (the last one always goes out), polls the host's level every 2 s, follows your finger while you drag and for a moment after, then settles on the host's real value.
- :zap: The live feed no longer pauses while controls stream in: a frame is fetched every 100 ms whatever else the session is doing.

### Added
- :white_check_mark: Host tests for the backlight scale (percent ↔ raw round trip on common ranges, coarse ranges that never blank a lit panel or drift, device choice, reading `actual_brightness` and writing the same scale back on a fake sysfs) and core tests for the slider's throttle, poll and hold.

## [0.11.1-beta] - 2026-12-14

### Changed
- :zap: **Update checks every minute, cheaply.** The Linux timer now runs 30 s after boot and then every minute (`AccuracySec=5s`, no random delay). `omacontrol-update` asks for `releases?per_page=10` with the last `ETag` (`If-None-Match`, kept with the list in `~/.cache/omacontrol/`), so an unchanged list is a `304` that doesn't count against GitHub's 60 unauthenticated requests an hour, and a `304` with the same channel and installed binary ends the run at once. A rate limit (`403`/`429`) is waited out until `X-RateLimit-Reset` (or `Retry-After`) without asking again. The timer runs the new `--timer` mode: the journal only shows updates and errors, an error repeated run after run is logged once (and being offline doesn't fail the unit every minute), and a release that failed to install is retried hourly. The channel file is re-read every run, so a Stable/Beta switch applies within a minute.
- :arrows_counterclockwise: **The timer updates itself.** Installing a release (by the updater or `install_release.sh`) now replaces changed systemd units, reloads systemd and restarts `omacontrol-update.timer`, so a laptop on the 6-hour schedule moves to the 1-minute one with its next update; no need to re-run the curl command.
- :bell: The apps check every minute while open, with the same `ETag` logic (the last list is kept in memory, so a `304` or a channel switch still gets an answer), check right away when the channel changes (also mid-check), and wait out rate limits. Later still silences that version; a newer one is offered at once.
- :white_check_mark: `scripts/test_update.sh` runs the conditional requests against a local HTTP server (ETag kept and sent, silent `304`, channel switch on a `304`, new `ETag`, `403`/`429` back-off without new requests, errors logged once, unit refresh and timer restart); core unit tests cover the `ETag` / rate-limit / prompt rules.

## [0.11.0-beta] - 2026-12-14

### Added
- :arrows_counterclockwise: **Automatic updates on Omarchy/Linux** (opt-in): `install_release.sh --auto-update` (also works piped: `curl -fsSL …/scripts/install_release.sh | bash -s -- --auto-update`) installs `~/.local/bin/omacontrol-update` and a systemd user timer (2 min after boot, then every 6 h). It picks the newest release for your channel by SemVer (prereleases included; a stable `X.Y.Z` beats `X.Y.Z-beta`), downloads the tarball and `SHA256SUMS`, refuses a missing or wrong digest, installs without `sudo` (previous binaries kept as `.old` and restored on failure), takes a lock, logs to the journal and sends a desktop notification. It never kills a running OmaControl, restarts an `omacontrol-host` user service if you run one, and when a release changes the root-owned firewall helper it skips it and asks you to run `install_release.sh` once. `omacontrol-update --check` is a dry run; `--no-auto-update` turns it off.
- :bell: **Update notices in the apps**: Settings › Updates picks the channel (**Stable** or **Beta**; a beta build defaults to Beta), shows the current version and **Check now**. The apps check on launch and every 6 h while open, and offer **Update** / **Later** (Later skips that version). Android also posts a notification (asking for the permission once on Android 13+), downloads the APK, verifies it against `SHA256SUMS` and hands it to the system installer (opening *Install unknown apps* when needed); the Linux app runs `omacontrol-update --now` and asks for a restart, and writes the channel to `~/.config/omacontrol/update-channel` for the timer; iOS opens the release page. Network failures stay silent unless you tapped Check now.
- :closed_lock_with_key: Every release publishes a `SHA256SUMS` asset covering the APK, the Linux tarball and the `.ipa`; `install_release.sh` verifies the tarball against it.

### Changed
- :package: The Linux tarball also carries `install_release.sh`, `omacontrol-update` and its systemd units; `install_release.sh` can install a local tarball (`--from`) and skip root-only steps (`--user-only`), and swaps binaries through a rename so a running app is never overwritten in place.
- :construction_worker: CI shellchecks the install scripts and runs `scripts/test_update.sh` (version order, channels, checksum mismatch, missing entries, rollback, lock).

## [0.10.0-beta] - 2026-12-14

### Added
- :closed_lock_with_key: **Paired phones, Disconnect and Revoke** ([#10](https://github.com/abraham-ukachi/omacontrol/issues/10)): Settings › Omarchy host on the Linux app lists every paired phone with when it paired and whether it is connected now (accent dot) or when it was last seen. **Disconnect** ends a phone's live session and keeps the pairing; **Revoke** (with a confirmation) removes the pairing, ends every live connection of that phone at once (desktop feed, input, host audio, phone mic source) and refuses its certificate on the next connect, also after a restart.
- :iphone: A phone the laptop removed says *"This laptop removed this phone. Pair again to continue."*, forgets the pairing and can pair again, instead of retrying forever. A dropped connection on the desktop page now redials the host (still over mutual TLS) and never makes the phone forget its pairing.
- :memo: [docs/host-security.md](./docs/host-security.md), linked from the README's new "Security and trust" section: LAN-only, mutual TLS, explicit approval, what a paired phone can do, how to revoke, and the firewall helper.

### Changed
- :lock: The host binds each session to the certificate it was opened with (a paired phone can no longer present another phone's device id), refuses phones with a readable TLS alert even when none is paired, tells live connections why it closed them, and rewrites its backup on revocation so a fallback load cannot bring a revoked phone back.
- :zap: Wire frames go out in one write, so a refused phone reads the host's refusal instead of a broken pipe.

### Fixed
- :white_check_mark: The phone-mic host test skips itself when no PulseAudio/PipeWire server runs (CI runners have none), so CI on main is green again.

## [0.9.16-beta] - 2026-12-08

### Added
- :iphone: **The phone's microphone on the host**: a "Phone mic" toggle on the desktop page records the phone's mic (asking for the permission once) and feeds a virtual input the host gets named `omacontrol_mic`, which any host app can pick as a microphone. The source exists only while the toggle is on or the desktop session lives.

## [0.9.15-beta] - 2026-12-08

### Added
- :iphone: **The host's audio on the phone**: a "Host audio" toggle on the desktop page streams what the computer plays (its default output's monitor, captured by PipeWire's `pw-record`) over the paired session and plays it through the phone's speaker or plugged headphones, paced by a blocking `AudioTrack` write. The stream runs on its own connection, stops with the toggle, and dies with the desktop session. Latency is roughly 200-300 ms; this is a listening link, not a lip-sync one.

## [0.9.14-beta] - 2026-12-07

### Added
- :iphone: **Three-finger gestures**: a quick, unmoved three-finger tap middle-clicks on the host, and a horizontal three-finger swipe switches workspaces (swipe left is next, right is previous, played as Omarchy's Super+Tab / Super+Shift+Tab). A resting third or fourth finger still scrolls, as before.

## [0.9.13-beta] - 2026-12-07

### Added
- :iphone: **Two-finger scroll** on the paired host: drag two fingers anywhere on the phone and the host's wheel turns (24 logical px of travel per tick, same pace as the trackpad's scroll strip). The gestures are recognized natively - Slint's touch areas only ever see one finger - by a vendored Slint Android backend that feeds the raw touch events to the new `omacontrol-gestures` recognizer; while two fingers are down, the trackpad's own clicks are swallowed, so a scroll never clicks.

## [0.9.12-beta] - 2026-12-07

### Fixed
- :bug: **The desktop page no longer gets stuck at "Connecting…"**: re-opening the paired host after leaving it (or after the session cut off) starts a fresh session instead of talking to a dead one, and the header's menu icon works again - closing always returns to the host's settings page.
- :bug: **The pointer no longer drifts**: the gyroscope's rotation is dropped entirely while the air mouse is off, and the sensors stop (and their rotation resets) whenever the desktop page closes.
- :bug: The prompt bar now sits **above the phone's keyboard** (the controls climb over it while typing), and the Enter control sends a real newline instead of the two characters `\n`.

### Changed
- :iphone: **The live feed runs at 10 fps** (a frame every 100 ms) instead of once a second.
- :iphone: **Fullscreen, the real thing**: the expand icon (arrows, not a box) fills the phone's view entirely - the system bars hide and the phone rotates freely - with a small round close button on the top right; leaving fullscreen restores portrait.
- :iphone: **The prompt bar looks like the assistant's**: a rounded 1px outline around a text field that grows with the text (four lines at most), with round buttons under it - a newline key on the right and the accent send arrow at the very end.
- :iphone: The **Brightness caption is gone**; the slider speaks for itself.

## [0.9.11-beta] - 2026-12-06

### Changed
- :iphone: **The desktop page is a trackpad now**: the host's screen sits on top and a real trackpad box (~40% of the page) sits below it, carrying all the gestures - tap to click, hold to right-click, tap-tap-move to drag, right edge to scroll. The click and scroll **buttons are gone**; a sweep across the trackpad moves the pointer across the host's screen.
- :iphone: A corner button on the screen toggles **fullscreen**, where the host's screen takes the whole page (the session's own tap-and-drag still works there); tapping it again brings the trackpad back.

## [0.9.10-beta] - 2026-12-06

### Added
- :iphone: **Scroll mode** on the desktop page: with the toggle on, dragging anywhere on the pad turns the host's wheel (one notch per 24px of travel) instead of moving the pointer, so scrolling is not limited to the narrow edge strip.

## [0.9.9-beta] - 2026-12-06

### Added
- :computer: **Scrolling the host's desktop**: the frame's right edge is a scroll strip - drag down to wheel down, up to wheel up, one notch per 24px of finger travel. The host drives the wheel through its own `uinput` device, because `ydotool` has no scroll.
- :iphone: **Air mouse** (Android): the desktop page's toggle turns the phone's gyroscope into a pointer - tilt the phone like a remote and the host's pointer follows. A dead zone keeps a still hand still; the sensitivity is one setting (`AIR_MOUSE_GAIN`).

## [0.9.8-beta] - 2026-12-06

### Added
- :computer: Trackpad gestures on the desktop view: a quick tap is a left click (as before), a press held still right-clicks, and tap-tap-move holds the left button down so a drag starts with two taps. A **Left / Middle / Right** key row sends an explicit click of any mouse button.

## [0.9.7-beta] - 2026-12-06

### Changed
- :computer: The desktop view is a live feed now: the phone asks the host for a fresh frame every second on its own, so the screen keeps updating without touching anything. If the host stops answering for a few seconds the session closes itself with a clear status instead of hanging on a stale picture.
- :iphone: The **Refresh** button is gone - nothing on the desktop page needs a manual refresh any more.

## [0.9.6-beta] - 2026-12-06

### Fixed
- :keyboard: Typing to the host no longer fails with `json: cannot serialize`: the session's `Text` command was a tagged newtype variant, which serde cannot put a type tag on; it is a struct variant now, and a round-trip test covers every command.
- :iphone: On the desktop page the text field spans the full row with **Send** and **Enter** side by side beneath it, and **Refresh** keeps its own key height instead of stretching over the leftover space.

## [0.9.5-beta] - 2026-12-05

### Fixed
- :computer: The host's system tools (`hyprctl`, `grim`, `brightnessctl`, `ydotool`) now run with a clean dynamic-library environment, so an OmaControl launched from a development shell or an AppImage no longer passes its own libraries down and fails every frame grab with loader errors.
- :iphone: The host status line is one short elided line again: a tool error no longer wraps its whole stderr across the desktop page and push the controls off screen.

## [0.9.4-beta] - 2026-12-05

### Added
- :computer: **The paired host's desktop on the phone**: after pairing, **Settings › Omarchy host › Open desktop** shows a still view of the host's screen. Drag on it to move the pointer, tap to click, type into the text row to send keystrokes, and control the host's backlight and monitor focus. Frames are captured on demand with `grim`, so an idle session costs nothing, and each control only appears when the host can actually do it. Input needs `ydotool` on the host; the view needs `grim` and ImageMagick; brightness needs `brightnessctl` and monitors come from `hyprctl`.

### Fixed
- :keyboard: Key codes sent to the host now match Linux's `input-event-codes.h` (the letters follow the keyboard's scan order, not the alphabet, and `1` was colliding with `Esc`), so keyboard injection types the right keys.
- :computer: Monitor parsing reads Hyprland's `dpmsStatus` field, and the reported backlight percentage is rounded instead of truncated.

## [0.9.3-beta] - 2026-12-05

### Added
- :unlock: Host network access is granted through the system's own authentication dialog. **Settings › Omarchy host** shows whether the firewall lets phones reach this laptop and offers **Allow network access**; the new `omacontrol-netgrant` helper then opens TCP `8765` and `8766` to private LAN ranges only (`10.0.0.0/8`, `172.16.0.0/12`, `192.168.0.0/16`) through ufw or firewalld. A range never names your laptop, your phone or your subnet, so new devices and new DHCP leases keep working.
- :package: The Linux release ships `omacontrol-netgrant`, and `scripts/install_release.sh` installs it root-owned and grants access once, so a fresh install works without any manual firewall command.

### Fixed
- :loud_sound: A refused or blocked pairing connection now names the port and the firewall to check, instead of only `connection timed out`.

## [0.9.2-beta] - 2026-12-04

### Fixed
- :computer: A pairing request now opens an always-on-top **Pair request** window, so a phone asking to pair can no longer time out while the prompt sits hidden behind other windows. The host waits a full minute for the answer, and the phone waits two.
- :mag: Host discovery stops at the first host it finds and hides any host on the device's own IP, so a laptop no longer lists (and tries to pair with) itself.
- :lock: A standalone `omacontrol-host` started without a terminal now refuses pairing with a clear message instead of silently denying the phone.

## [0.9.1-beta] - 2026-12-03

### Fixed
- :globe_with_meridians: Linux hosts now listen and answer on the mDNS multicast group, while Android holds a Wi-Fi multicast lock during discovery. Host discovery works across laptops with changing DHCP addresses, without per-laptop IP configuration.

## [0.9.0-beta] - 2026-12-03

### Added
- :mag: AC setup can search the Flipper-IRDB AC collection by brand and model, filter results, and import supported signals directly. Requests are bounded and use HTTPS; internet access is required.
- :globe_with_meridians: The database picker is translated in all ten bundled languages.

## [0.8.0-beta] - 2026-12-02

### Added
- :computer: The Linux desktop app starts the LAN host service when launched, unless it is already active, and handles pairing approvals in-app.
- :iphone: Mobile Devices → Add includes **Omarchy Laptop** and opens cancellable host discovery for up to one minute.
- :globe_with_meridians: The app's LAN IP address appears below the Devices title and in About.

### Changed
- :memo: README documents automatic host startup, pairing approval, firewall ports and the mobile discovery flow.

## [0.7.2-beta] - 2026-12-01

### Fixed
- :mag: Settings' Omarchy host page is accessible, lists discovered hosts, and only starts pairing after a host is selected.
- :white_check_mark: Discovery and pairing errors are shown instead of silently treating discovery failures as no hosts.

### Added
- :computer: The Linux release bundle and installer include `omacontrol-host`, the LAN pairing daemon.

## [0.7.1-beta] - 2026-12-01

### Added
- :lock: The Omarchy/Linux host now advertises pairing and mutual-TLS session ports, requires explicit approval, persists paired devices, and supports revocable sessions.
- :sparkles: Settings includes host discovery, pairing state, persisted host identity, and mutual-TLS session Ping/Pong connectivity.
- :white_check_mark: Loopback integration coverage verifies host pairing, mutual-TLS sessions, Ping/Pong, Close, and distinct listener ports.

## [0.7.0-beta] - 2026-11-18

### Added
- :iphone: An iOS app for iPhone and iPad (iOS 15+). It runs the same Slint UI on winit + Skia and controls network TVs (Samsung, LG, Roku, Android TV / Google TV with pairing), keeps clear of the notch and the home indicator, follows the phone's language, opens links in Safari/Mail and taps lightly on every key (`UIImpactFeedbackGenerator`). Data lives in the app's Library/Application Support.
- :construction_worker: Every release ships an unsigned `omacontrol-vX.Y.Z-unsigned.ipa` next to the APK and the Linux tarball, built on a macOS runner with Xcodegen (plus a simulator build as a check). When the `IOS_CERT_P12_BASE64`, `IOS_CERT_PASSWORD` and `IOS_PROVISION_PROFILE_BASE64` secrets exist, a signed `.ipa` is attached too. CI also launches the app in the iOS simulator and keeps a screenshot.
- :memo: README: installing the `.ipa` with AltStore/SideStore (free Apple ID, re-signed every 7 days) or a paid developer account and TestFlight.

### Changed
- :construction_worker: The release workflow is now "Android, Linux and iOS".

### Known limits on iOS
- No IR blaster on iPhones: IR TVs and air conditioners are hidden, as on Linux.
- The mic (TV voice search and the speech fallback) is hidden on iOS for now.

## [0.6.2-beta] - 2026-11-17

### Added
- :mag: `omacontrol --version` (or `-V`) prints the build it is and exits before any window opens, so an installed copy can be identified without guessing from file dates.
- :inbox_tray: `scripts/install_release.sh` installs the newest Linux release in one command: binary, icon and desktop entry into `~/.local`, with the installed digest checked against the tarball's. It takes the newest release even when it is a prerelease, which GitHub's "latest" link skips.

## [0.6.1-beta] - 2026-11-17

### Fixed
- :bug: The remote's lower rows keep even heights on an Android TV: the mic key carried a fixed-size icon, which capped the whole key row at the icon's 22 px and let the playback row grow into the space it freed. The icon is now sized by a property and only built when it has a size, so the mic, trackpad, magic and 123 keys stay level with the keys above.

## [0.6.0-beta.2] - 2026-11-17

### Added
- :construction_worker: `scripts/check_translations.py` compares every `@tr()` screen string with the ten catalogs and fails on a translation that drops a `{}` placeholder, a duplicate msgid or an empty entry. CI runs it on every push and pull request.

### Changed
- :memo: README: the mic's hold and tap modes with the phone's speech fallback, the AC timer key, the four pasted code formats, Rust 1.99 and the build date.

### Fixed
- :pencil2: Two code comments: `show_ac`'s doc line sat above `apply_ac_key`, and the Daikin test's note trailed off mid-sentence.

## [0.6.0-beta.1] - 2026-11-17

### Added
- :walking: The mic has two modes: hold it to talk and let go to send (walkie-talkie, the default), or tap it to listen hands-free and tap again to send.
- :speaking_head: When the TV won't take the phone's audio, the phone listens instead: its own speech recognizer turns your words into text, then the TV's search opens and the text goes in. Each step shows in the status line.
- :joystick: A trackpad in place of the keyboard key: drag to move (one D-pad step every 40 px, so a long drag repeats), tap for OK, long-press for Back. It works on every TV, IR ones included.
- :1234: 123 opens a number pad in place of the volume and playback keys, with saved channels, a close key and the "Type to TV" row (it rides above the keyboard). No more separate page.
- :o: Swipe the D-pad left for a round one (a ring of four arrows around OK), right for the boxy keys. The choice is remembered.
- :alarm_clock: AC timers for Midea, Gree, TCL and Haier: 30-minute steps up to 24 h (TCL: 20 minutes up to 12 h). A running AC gets an off timer, a stopped one an on timer; it's saved with the time it was set, so restarts keep it right (#9).
- :inbox_tray: Import IR codes: long-press any AC key to paste a Pronto code, raw timings, a Flipper Zero `.ir` file (Flipper-IRDB) or LIRC codes. Named codes in a file land on their keys; bad or unsupported codes say why. AC setup takes the same formats (#9).

### Changed
- :card_file_box: The Archived list shows just the count, small, instead of a big "N archived" title.

### Fixed
- :bug: Android TV voice: the TV heard nothing because the phone's audio went out in 8 KiB pieces, which TVs take but recognize as silence. Audio now goes out in full 20 KiB messages (1.28 s), the last one padded.
- :bug: Android TV voice: tapping to send ended the session at once, which cancels the search. The phone now keeps the session open with silence until the TV says it heard the end of speech, then closes it a beat later, in the background.
- :bug: Android TV voice: a reconnect while starting voice no longer loses the TV's session id.

## [0.5.0] - 2026-11-16

### Added
- :microphone: The Android TV mic is a tap now: tap to talk, tap again to send, and it stops on its own after 12 s. The TV's Google Assistant takes the phone's audio.
- :robot: On an Android TV that can't take phone audio, the mic opens Google Assistant on the TV instead of showing an error.
- :keyboard: Typed text reaches Android TV fields through the TV's input method (IME): the whole text lands in the focused field, then Enter, so Go opens a URL in the browser or runs a search.

### Fixed
- :bug: Voice sessions that the TV numbers 0 were never seen, so the mic always timed out.
- :bug: Voice audio goes out in 8–20 KiB pieces, as Android TV expects; smaller pieces were dropped.
- :bug: The remote answers the TV's set-active with the features both sides agreed on.
- :bug: Text sent as key presses now covers URL signs (`: ? = _ & + # * ! %`) and ends with Enter.

## [0.4.2-beta.1] - 2026-11-16

### Fixed
- :bug: A new air conditioner is only saved once its setup finds a code; leaving setup early no longer leaves an empty "Air conditioner" in Devices.
- :wastebasket: Air conditioners left unset by earlier versions are cleared from Devices on launch.

## [0.4.1-beta.1] - 2026-11-16

### Added
- :sparkles: A magic key on IR TVs, in place of the second Home: tap Auto scan learns any code the TV answers to, long-press learns it again.
- :mag: Learning an AC key no longer stops at its own address: after its 254 commands it sweeps every command at `00`, `04` and `08`.

### Changed
- :gear: Settings is a list like Home (Theme, Language, Feedback, About); Theme and Language open a picker drawer from the bottom with the current choice pinned on top.
- :lipstick: The Add sheet groups the infrared choices under an "IR" title; the buttons now read Air conditioner, Samsung, LG and Sony.

### Fixed
- :bug: The remote's media keys sit in two even rows again (the mic or keyboard key no longer lands out of place).

## [0.4.0-beta.2] - 2026-11-16

### Added
- :alarm_clock: A Timer key on NEC ACs, left of Sleep and Swing; learn it like any other key.

### Changed
- :thermometer: NEC ACs now go from 16 °C to 31 °C.
- :pencil2: "Auto-find" is now "Auto scan".

### Fixed
- :bug: Opening an AC that's already set up (NEC or pasted code) goes straight to its keys instead of the new-AC setup.

## [0.4.0-beta.1] - 2026-11-16

### Added
- :brain: NEC ACs with only a power code now learn each key: an unlearned key shows `?`, sweeps codes on the power address, and saves the one you confirm.
- :mag: "Auto-find" is now a visible key on the AC setup page, next to Test.

### Fixed
- :bug: Move mode grabs the row: the dragged device follows your finger, lifts above the list and drops into its new slot.
- :bug: Swiping a device left or right slides the row and reveals Remove; let go past the mark to remove it.
- :bug: The last device is no longer hidden under the footer.
- :bug: Renaming keeps the device name as the title, adds Cancel, and lifts the drawer above the keyboard.
- :bug: "Found it" during a NEC scan steps back to the code the AC reacted to and replays it.
- :bug: The archived view shows the archived count and a restore hint instead of a duplicate button.

## [0.3.7] - 2026-11-16

### Added
- :iphone: Device list actions: swipe to remove with confirmation, long-press to rename/archive/move/remove, restore archived devices, and reorder in Move mode.
- :microphone: Press-and-hold voice search on Android TVs that negotiate microphone support; Android requests microphone permission before capture.
- :mag: NEC scan review: move to previous or next candidates and replay each one before saving the selected code.
- :earth_americas: A Settings language picker for system default or any of the ten bundled languages.

### Improved
- :keyboard: Keep Add-by-IP controls above the on-screen keyboard while entering an address.
- :globe_with_meridians: Translate the new device, voice-search, and NEC review UI into all ten bundled languages.

## [0.3.6] - 2026-11-16

### Fixed
- :bug: Android locale detection now returns the language tag after the JNI string borrow is dropped, allowing the APK to compile.

## [0.3.5] - 2026-11-16

### Added
- :earth_americas: Translated every app screen, built-in prompt and status message into German, Spanish, French, Hindi, Italian, Japanese, Portuguese, Russian, Turkish and Simplified Chinese.
- :iphone: Select the phone's current Android language or the Linux desktop locale on startup; unsupported languages use English.

### Fixed
- :bug: Locale bundles were built but not selected at startup, and previously only the AC setup flow had translated strings.

## [0.3.4] - 2026-11-16

### Added
- :snowflake: Long-press **Test** on AC setup to open a warning and run a cancellable 675-candidate NEC sweep. The first code is the reported `00FF40BF`; OmaControl cannot detect IR responses, so the user confirms a match while the code is displayed.
- :earth_americas: Slint system-locale translation bundles for the AC setup flow in German, Spanish, French, Hindi, Italian, Japanese, Portuguese, Russian, Turkish and Simplified Chinese.

### Changed
- :memo: Added localization as a tracked 1.0 release requirement; translations fall back to English when the system locale is not bundled.

## [0.3.3] - 2026-11-15

### Added
- :computer: An x86_64 Linux release bundle with an app-launcher entry and icon.

### Changed
- :memo: Documented Omarchy/Linux install requirements and live-theme fallback behavior.
- :construction_worker: Android workflow now builds and publishes the Linux desktop bundle alongside the APK.

## [0.3.2] - 2026-11-15

### Added
- :art: Linux can follow Omarchy's active `colors.toml` theme live, with built-in themes still selectable.
- :dart: A tracked 1.0 roadmap for Omarchy/Linux, LAN-connected computer controls, AV devices, and release gates.

### Changed
- :lock: Tagged Android releases now require the permanent signing key instead of silently publishing an APK with a throwaway key.
- :memo: Documented Android release-key setup and the 1.0 scope.

## [0.3.1] - 2026-11-15

### Changed
- :point_up_2: Saved channels lose their **edit** button: **long-press** a channel to rename it (the name field opens with the keyboard), **swipe it up** to delete it, after an "Are you sure?" dialog. Drag the chips sideways to scroll them.
- :keyboard: The **Pronto code** field and its **Test code** key now ride just above the keyboard while you type, like the Channels screen, and a long placeholder is cut with an ellipsis instead of overflowing.
- :arrow_up: GitHub Actions bumped (checkout v7, setup-java v6, upload-artifact v7, action-gh-release v3), clearing the Node 20 warnings.

### Fixed
- :bug: Tuning a saved channel sent its digits too fast, so the Freebox showed `402` or `42` instead of `4002`. Digits now go out 350 ms apart.
- :zap: Images optimized (Imgbot, #1).

## [0.3.0-beta.1] - 2026-11-15

### Added
- :robot: **Android TV / Google TV** over the Android TV Remote protocol v2 (the Freebox Player TV Free 4K included): the app makes its own RSA certificate once, pairs with the 6-character code the TV shows (typos are caught before anything is sent), then drives keys, typing and app shortcuts on port 6466, answering the TV's pings to stay connected. Tested end to end against a fake TV.
- :mag: Android TVs are found with mDNS (`_androidtvremote2._tcp`) next to SSDP.
- :tv: **Saved channels**: type a number, **+ save**, name it (`4002` → `BFMTV`); one tap tunes it. Kept per TV, and kept through rescans.
- :gear: **Settings** with three tabs: **Theme** (moved out of the menu), **About** (version, Abraham Ukachi, GitHub, X, email, source, license) and **Feedback** (feedback or issue, optional reply email, title, message), sent straight to the maintainer's inbox through Web3Forms.
- :sparkles: An **ASCII radar** (with a bouncing bar and a blinking cursor) plays while scanning for devices.
- :point_up_2: Tap a device's name at the top of the Remote, Channels or AC screen to go back to the devices list.

## [0.2.4] - 2026-11-15

### Fixed
- :bug: The APK reports the crate version again: the workspace was still on 0.2.0 while the tags had moved on, so every build since 0.2.1 identified itself as 0.2.0 to Android.

### Changed
- :construction_worker: A release tag must match the workspace version: the Android workflow stops before building when `vX.Y.Z` and `Cargo.toml` disagree.

## [0.2.3] - 2026-11-14

### Added
- :snowflake: Two more air conditioner protocols: **Haier** (YRW02, 14-byte frame) and **Daikin** (35-byte, three-section state frame), next to Midea, Coolix, Gree, TCL, LG, Electra, Samsung and Kelvinator.

## [0.2.2] - 2026-11-14

### Added
- :snowflake: Four more air conditioner protocols: **LG**, **Electra** (Electra, AUX, AEG Chillflex, De'Longhi Pinguino, Frigidaire), **Samsung** and **Kelvinator**, next to Midea, Coolix, Gree and TCL.
- A pasted **Pronto code** for air conditioners no protocol reaches: the setup screen tests it, and the power key sends it.

### Changed
- AC setup sends each code four frames (on, on, off, on): a weak phone blaster gets several tries, a unit that is already running beeps on the off frame, and the code leaves it on.

### Fixed
- The device store is written atomically and the previous file is kept as `omacontrol.json.bak`; an unreadable file moves to `omacontrol.json.corrupt` and the backup is loaded instead of silently starting empty.

## [0.2.1] - 2026-11-14

### Fixed
- Adding a TV by IP no longer freezes the app: the brand probe runs on the worker thread, behind a "looking for the TV…" status.
- Clippy is clean with `--all-targets` (the Midea test vectors' digit grouping).

### Changed
- CI lints test code too (`cargo clippy --workspace --all-targets`), and `AGENTS.md` documents the same command.
- The docs match 0.2.0: **Devices** instead of *TVs*, six screens, the air conditioner module, and Android TV as 0.3.0.

## [0.2.0-beta.1] - 2026-11-14

### Added
- :snowflake: Air conditioners over IR: Midea, Coolix, Gree and TCL protocols (most rebadged portables and splits, Cecotec included).
- A setup that tries each protocol until the AC beeps (phones can send IR but not receive it).
- The AC remote: power, mode, fan, − 22° +, sleep and swing, with the state saved between launches.
- The OK key launcher icon (adaptive on Android 8+).

### Changed
- The TVs screen is now **Devices**, and **Add TV** is **Add**.

## [0.1.0-beta.2] - 2026-11-14

### Added
- A faint haptic tick on every key, rocker and menu button.
- A short accent-colored pulse on each tap while an IR device is in use.
- Six launcher icon concepts in `design/icons/`.

### Fixed
- The "type to TV" row and GO now ride just above the on-screen keyboard while typing.

## 0.1.0 (2026-11-14)

* :tada: First version of **OmaControl**: a Rust + Slint remote for smart TVs, with Omarchy's look & feel (Omacalc is the reference)
* :tv: Three screens: **TVs** on your network, the **Remote** (D-pad, OK, back, home, menu, VOL / CH rockers, media keys) and **Channels & apps** (number pad, streaming shortcuts, type to the TV)
* :mag: TV discovery with SSDP (Samsung, LG, Roku, Android TV), or add a TV by IP
* :satellite: Protocols: Samsung Tizen (secure WebSocket, token pairing), LG webOS (SSAP + pointer socket, client key pairing), Roku (ECP)
* :red_circle: Infrared engine (NEC, Samsung32, Sony SIRC, Pronto hex) and the phone's IR blaster (`ConsumerIrManager`): Samsung, LG and Sony TVs over IR
* :art: All 23 Omarchy themes (generated from `omacom/omarchy`), colors mixed the Omacalc way, iA Writer Mono
* :construction_worker: CI (tests, check, clippy) and an Android workflow that builds the APK (attached to every `v*` release)
