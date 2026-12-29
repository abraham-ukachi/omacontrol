# Desktop Controls & Host Limits

OmaControl turns a paired phone into a wireless trackpad, keyboard, air mouse, audio endpoint, and live screen viewer for an Omarchy/Linux host.

Everything runs **LAN-only** over mutual TLS on ports `8765` (pairing) and `8766` (sessions). See [host-security.md](./host-security.md) for pairing, certificates, disconnection, and revocation details.

## Trackpad gestures (1 to 5 fingers)

Gestures start only when the first finger lands inside the active gesture area (the trackpad upright, or the laptop screen in fullscreen). Touches starting on the Controls sheet, scroll rail, or toolbar buttons stay local.

| Fingers | Gesture | Action | Omarchy binding |
| :--- | :--- | :--- | :--- |
| 1 | Move | Move pointer | Pointer motion |
| 1 | Tap | Left click | Left mouse button |
| 1 | Hold | Right click | Right mouse button |
| 1 | Tap-tap drag | Click and drag | Left button held |
| 1 | Right-edge drag | Scroll | Vertical wheel |
| 2 | Vertical drag | Scroll | Vertical wheel |
| 3 | Tap | Middle click | Middle mouse button |
| 3 | Swipe left / right | Next / previous workspace | `Super+Tab` / `Super+Shift+Tab` |
| 4 | Tap | Toggle Omarchy menu | `Super+Space` |
| 4 | Swipe up | Toggle fullscreen | `Super+F` |
| 4 | Swipe down | Toggle scratchpad | `Super+S` |
| 4 | Swipe left / right | Next / previous workspace | `Super+Tab` / `Super+Shift+Tab` |
| 5 | Tap | Toggle Apps launcher | `Super+Alt+Space` |
| 5 | Swipe up | Toggle fullscreen | `Super+F` |
| 5 | Swipe down | Minimize focused window | `Super+M` |
| 5 | Swipe left / right | Next / previous workspace | `Super+Tab` / `Super+Shift+Tab` |

Three resting fingers still allow two-finger scrolling. Once four or five fingers are down, scroll ticks are suppressed so window shortcuts do not scroll underneath.

## Air mouse, keyboard, and display controls

- **Air mouse:** Android only. Uses the phone's gyroscope to move the pointer while held/toggled on; hidden when the device has no supported sensor.
- **Landscape fullscreen:** Android leaves the manifest unlocked (`orientation = "unspecified"`) and locks non-desktop pages to portrait at runtime so Android 14+ / HyperOS honour desktop rotation requests, with a fixed `LANDSCAPE` / `REVERSE_LANDSCAPE` fallback if `SENSOR_LANDSCAPE` does not turn the window.
- **Keyboard:** Sends text and named keys to the paired host via `ydotool` (the host user must be in the `input` group).
- **Screen view:** Separate 10 fps frame stream connection (`grim` scaled to the longest edge) so clicks never queue behind frames. Pointer scaling uses each monitor's logical size (`width / scale`, rotated with transform).
- **Brightness:** Reads and writes `/sys/class/backlight` (preferring firmware backlight over raw GPU backlight) or falls back to `brightnessctl`. Polled every 2 s while idle and throttled while dragging.
- **Monitor picker:** Lists monitors and switches focus through `hyprctl`.
- **Audio & microphone:** Host audio streams over PipeWire (`pw-record` from the default sink) to the phone; phone mic feeds a virtual `omacontrol_mic` source on the host.

Controls only appear on the phone when the host advertises the matching capability.

## Disconnect and recovery

- A 500 ms heartbeat detects a silent or dropped session within ~2 s, stops sending queued input commands so nothing blocks on a dead socket, and redials automatically.
- **Disconnect** in **Settings › Omarchy host › Paired phones** (on the laptop) closes the live session while keeping the pairing.
- **Revoke** closes the live session immediately and permanently rejects that phone's certificate even after restarting the host.

## Platform and hardware limitations

| Area | Current requirement / limit |
| :--- | :--- |
| Host OS | Omarchy / Linux (`x86_64`). Windows and macOS hosts are not shipped yet. |
| Screen view & monitors | Requires **Hyprland** (`grim` + `hyprctl`). Other Linux compositors support input, audio, and mic only. |
| Pointer & keyboard | Requires `ydotool` running with the user in the `input` group. |
| Backlight | Desktop monitors without `/sys/class/backlight` or `brightnessctl` hide the brightness slider. |
| Multi-finger gestures | Android only (uses raw `MotionEvent` data through the vendored Slint Android backend). |
| Air mouse | Android only (requires gyroscope hardware). |
| iOS client | Control of paired laptops is not at Android parity yet (no raw multi-finger gesture hook or gyro air mouse). |
