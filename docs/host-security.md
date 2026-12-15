# Security and trust: the Omarchy host 🔐

OmaControl can turn a phone into the keyboard, trackpad, screen, speaker and microphone of an Omarchy/Linux laptop. That is a lot of trust, so this page says plainly what a paired phone can do, how the pairing is protected, and how to take it back.

## The short version

| No. | Rule | How |
|:----|:-----|:----|
| 1 | **LAN only** | The phone finds the laptop with mDNS (UDP `5353`) and talks to it directly on TCP `8765` (pairing) and `8766` (sessions). There is no cloud relay, no account and no internet service in between. |
| 2 | **Explicit approval** | A phone is paired only when someone at the laptop says yes in OmaControl's always-on-top prompt (60 s, then it is refused). The standalone `omacontrol-host` asks in its terminal, and refuses outright when it has no terminal to ask in. |
| 3 | **Mutual TLS** | When the laptop approves a phone, each side keeps the other's certificate. Every session after that is TLS where both sides prove they hold their key: the phone pins the laptop's certificate, and the laptop accepts only the certificates of phones it currently has paired. The phone's device id must match the certificate it connects with, so one paired phone can never borrow another's pairing. |
| 4 | **Revocable at any time** | Settings › Omarchy host › Paired phones › **Revoke**. Revocation is immediate, and it is saved. |

## What a paired phone can do

While its session is open, a paired phone can do whatever the laptop advertises (a control only appears on the phone when the laptop can actually do it):

- **Input**: move the pointer, click, scroll, press keys and type text, as if it were a keyboard and mouse plugged into the laptop (through `ydotool`).
- **Screen**: see the laptop's desktop (still frames from `grim`), read and set the backlight (`/sys/class/backlight`, `brightnessctl` when the file is not writable) and focus a monitor (`hyprctl`).
- **Audio out**: listen to what the laptop plays (its default output's monitor, through PipeWire).
- **Microphone in**: feed the phone's microphone into a virtual input on the laptop named `omacontrol_mic`, which any app on the laptop can pick. The input exists only while the phone's *Phone mic* toggle is on.

Pair only phones you own or fully trust, on networks you trust.

## Seeing and revoking phones

On the laptop, open **Settings › Omarchy host**. Under **Paired phones** each phone shows its name, when it paired, and either *Connected now* (with the accent dot) or when it was last seen.

- **Disconnect** (only while the phone is connected) ends its session right away: the desktop view, input, the audio stream and the microphone source all stop. The pairing stays, so the phone can connect again whenever it likes.
- **Revoke** asks for confirmation, then removes the pairing and ends every live connection of that phone at once (desktop feed, input, audio both ways, the microphone source). Its certificate is refused on the very next connection, and keeps being refused after a restart of the laptop. The phone shows *"This laptop removed this phone. Pair again to continue."*, forgets the pairing on its side, and has to be approved again like a new phone.

If another OmaControl host service already runs on the laptop (for example `omacontrol-host` started on its own), the desktop app does not run a second one and cannot list that service's phones; stop the other service and restart the app to manage them here.

## What never grants control

- **Network trouble or a restart**: a dropped connection, a timeout or a laptop reboot never pairs anything. The phone only reconnects over the same mutual TLS, and only while the laptop still has it paired. A dropped connection also never makes a phone forget its pairing: only an explicit refusal from the laptop does.
- **A crash during a save**: the laptop keeps its pairings in `~/.config/omacontrol-host/host.json`, saved atomically with a backup; a revocation rewrites the backup too, so falling back to it can never bring a revoked phone back.
- **Discovery**: being seen on mDNS does not let anyone in. Pairing still needs your yes on the laptop.

## The firewall and `omacontrol-netgrant`

The host ports only need to be open to private networks. `scripts/install_release.sh` installs a small root-owned helper, `/usr/local/lib/omacontrol/omacontrol-netgrant`. When a firewall blocks the ports, Settings › Omarchy host shows *Blocked* and an **Allow network access** button: it opens your system's authentication dialog, then lets the helper allow TCP `8765` and `8766` from `10.0.0.0/8`, `172.16.0.0/12` and `192.168.0.0/16` only, through ufw or firewalld. Nothing is opened to the internet, and no device or subnet address is hardcoded.

## Known limits

- The very first pairing is trust on first use: the phone accepts the laptop's certificate when you approve it, and pins it from then on. Pair on a network you trust.
- The host listens on all of the laptop's interfaces; what reaches it from outside your LAN is decided by your firewall and router. Keep the ports closed to anything but private ranges (the netgrant rules above do exactly that).
