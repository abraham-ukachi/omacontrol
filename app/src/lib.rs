//! # OmaControl
//!
//! The app: the Slint UI (`ui/*.slint`) wired to `omacontrol-core`.
//! Everything that talks to a TV runs on a worker thread, so the UI never waits on the network.

use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;
#[cfg(target_os = "linux")]
use std::time::Instant;

use std::cell::{Cell, RefCell};

use omacontrol_core::feedback::{Feedback as FeedbackForm, Kind as FeedbackKind};
use omacontrol_core::host::{
    host_ended_session, host_refused, open_frame_feed, open_host_session, open_host_session_within, pair_host, HostAnnouncement, HostIdentity, MonitorInfo,
};
#[cfg(target_os = "android")]
use omacontrol_core::host::{open_audio_stream, open_mic_stream};
use omacontrol_core::host::brightness::BrightnessSync;
use omacontrol_core::ir::Pattern;
use omacontrol_core::store::PairedHost;
use omacontrol_core::tv::androidtv::{Identity, Pairing};
use omacontrol_core::{
    connect, connect_android_tv, discover, AcChange, AcProtocol, App, Brand, Device, DeviceSection,
    Error, IrTransmitter, Key, Remote, Store, Theme as OmaTheme, Transport,
};
use slint::{Color, ModelRc, SharedString, VecModel};

#[cfg(target_os = "linux")]
use omacontrol_host::{HostConfig, HostServer};
#[cfg(target_os = "linux")]
use omacontrol_core::host::firewall;

slint::include_modules!();

#[cfg(target_os = "android")]
mod android_audio;
#[cfg(target_os = "android")]
mod android_ir;
#[cfg(target_os = "android")]
mod android_multicast;
#[cfg(target_os = "android")]
mod android_sensors;
#[cfg(target_os = "android")]
mod android_speech;
#[cfg(target_os = "android")]
mod android_ui;
#[cfg(target_os = "android")]
mod android_updates;
#[cfg(target_os = "android")]
mod android_url;
#[cfg(target_os = "android")]
mod android_voice;
#[cfg(target_os = "android")]
mod haptics;
#[cfg(target_os = "ios")]
mod ios;
mod updates;
mod voice;

use voice::{voice_report, wire_voice, VoiceSource};
mod add;

/// Opens a link (About: GitHub, X, mail) in the app that handles it.
fn open_url(url: &str) {
    #[cfg(target_os = "android")]
    {
        android_url::open(url);
    }
    #[cfg(target_os = "ios")]
    {
        ios::open_url(url);
    }
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    {
        let opener = if cfg!(target_os = "macos") {
            "open"
        } else if cfg!(windows) {
            "explorer"
        } else {
            "xdg-open"
        };
        let _ = std::process::Command::new(opener).arg(url).spawn();
    }
}

/// "0.3.0 · Android", for the feedback email.
fn version_line() -> String {
    let os = if cfg!(target_os = "android") {
        "Android"
    } else if cfg!(target_os = "ios") {
        "iOS"
    } else {
        std::env::consts::OS
    };
    format!("{} · {os}", env!("CARGO_PKG_VERSION"))
}

fn local_ip_address() -> Option<String> {
    for destination in [("224.0.0.251", 5353), ("192.0.2.1", 9)] {
        let Ok(socket) = std::net::UdpSocket::bind("0.0.0.0:0") else {
            continue;
        };
        if socket.connect(destination).is_ok() {
            if let Ok(address) = socket.local_addr() {
                if let std::net::IpAddr::V4(ip) = address.ip() {
                    if !ip.is_loopback() && !ip.is_unspecified() {
                        return Some(ip.to_string());
                    }
                }
            }
        }
    }
    None
}

#[cfg(target_os = "linux")]
fn ask_pair_request(
    answer: &Rc<Cell<Option<bool>>>,
    device_name: &str,
) -> Option<PairRequestWindow> {
    let window = PairRequestWindow::new().ok()?;
    window.set_device_name(device_name.into());
    let replied = answer.clone();
    window.on_answered(move |approved| replied.set(Some(approved)));
    let closed = answer.clone();
    window.window().on_close_requested(move || {
        closed.set(Some(false));
        slint::CloseRequestResponse::HideWindow
    });
    window.show().ok()?;
    Some(window)
}

#[cfg(target_os = "linux")]
struct HostApprovalRequest {
    device_name: String,
    response: Sender<bool>,
}

#[cfg(target_os = "linux")]
struct PendingHostApproval {
    response: Sender<bool>,
    deadline: Instant,
}

#[cfg(target_os = "linux")]
fn start_linux_host_server(approval_tx: Sender<HostApprovalRequest>) -> Option<HostServer> {
    use std::net::{SocketAddr, TcpStream};

    let mut config = HostConfig::default();
    config.capabilities = omacontrol_host::capabilities();
    config.name = std::env::var("OMACONTROL_HOST_NAME").unwrap_or_else(|_| "Omarchy".into());
    config.port = std::env::var("OMACONTROL_HOST_PORT")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(config.port);
    config.session_port = std::env::var("OMACONTROL_HOST_SESSION_PORT")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(config.session_port);

    let service_active = |port| {
        let address = SocketAddr::from(([127, 0, 0, 1], port));
        TcpStream::connect_timeout(&address, Duration::from_millis(150)).is_ok()
    };
    if service_active(config.port) && service_active(config.session_port) {
        log::info!("OmaControl host service is already active");
        return None;
    }

    config.approve = Arc::new(move |request, _code| {
        let (response, answer) = mpsc::channel();
        if approval_tx
            .send(HostApprovalRequest {
                device_name: request.device_name.clone(),
                response,
            })
            .is_err()
        {
            return false;
        }
        answer.recv_timeout(Duration::from_secs(60)).unwrap_or(false)
    });

    match omacontrol_host::start(config) {
        Ok(server) => {
            log::info!("OmaControl host service started with the desktop app");
            Some(server)
        }
        Err(error) => {
            log::error!("could not start OmaControl host service: {error}");
            None
        }
    }
}

/// The paired phones on Settings › Omarchy host: listed once a second (name, when it
/// paired, here now or last seen), with Revoke and Disconnect wired to the running host.
#[cfg(target_os = "linux")]
fn wire_host_phones(
    ui: &AppWindow,
    controller: Option<omacontrol_host::HostController>,
) -> Option<slint::Timer> {
    ui.set_host_phones_live(controller.is_some());
    let controller = controller?;
    let last = Rc::new(RefCell::new(None::<Vec<omacontrol_host::PairedPhone>>));
    let refresh = {
        let (controller, last, weak) = (controller.clone(), last.clone(), ui.as_weak());
        Rc::new(move || {
            let phones = controller.phones();
            if last.borrow().as_ref() == Some(&phones) {
                return;
            }
            let rows: Vec<PairedPhoneRow> = phones
                .iter()
                .map(|phone| PairedPhoneRow {
                    id: phone.device_id.clone().into(),
                    name: phone.device_name.clone().into(),
                    paired: omacontrol_host::local_date_time(phone.paired_at_unix).into(),
                    seen: phone
                        .last_seen_unix
                        .map(omacontrol_host::local_date_time)
                        .unwrap_or_default()
                        .into(),
                    connected: phone.connected,
                })
                .collect();
            if let Some(ui) = weak.upgrade() {
                ui.set_host_phones(ModelRc::from(Rc::new(VecModel::from(rows))));
            }
            *last.borrow_mut() = Some(phones);
        })
    };
    refresh();
    let (revoker, again, weak) = (controller.clone(), refresh.clone(), ui.as_weak());
    ui.on_revoke_phone(move |id| {
        let error = match revoker.revoke(&id) {
            Ok(_) => String::new(),
            Err(error) => {
                log::error!("could not save the revoked phone: {error}");
                error.to_string()
            }
        };
        if let Some(ui) = weak.upgrade() {
            ui.set_host_phones_error(error.into());
        }
        again();
    });
    let again = refresh.clone();
    ui.on_disconnect_phone(move |id| {
        controller.disconnect(&id);
        again();
    });
    let timer = slint::Timer::default();
    timer.start(slint::TimerMode::Repeated, Duration::from_secs(1), move || refresh());
    Some(timer)
}

/// Root-owned helper that opens the host ports; installed by `scripts/install_release.sh`.
#[cfg(target_os = "linux")]
const NETGRANT_HELPER: &str = "/usr/local/lib/omacontrol/omacontrol-netgrant";

#[cfg(target_os = "linux")]
fn refresh_net_access(ui: &AppWindow) {
    let code = match firewall::access() {
        firewall::Access::NotNeeded => "not-needed",
        firewall::Access::Allowed => "allowed",
        firewall::Access::NeedsGrant => "needs-grant",
    };
    ui.set_net_access_code(code.into());
    ui.set_net_access_detail("".into());
}

/// Asks the system for permission, then opens the ports. Runs off the UI thread.
#[cfg(target_os = "linux")]
fn grant_network_access(weak: slint::Weak<AppWindow>) {
    if let Some(ui) = weak.upgrade() {
        ui.set_net_access_code("granting".into());
        ui.set_net_access_detail("".into());
    }
    let helper = std::env::var("OMACONTROL_NETGRANT").unwrap_or_else(|_| NETGRANT_HELPER.into());
    thread::spawn(move || {
        let outcome = if !std::path::Path::new(&helper).is_file() {
            Err("The network helper is not installed. Install OmaControl from a release.".to_string())
        } else {
            match std::process::Command::new("/usr/bin/pkexec")
                .arg(&helper)
                .arg("allow")
                .output()
            {
                Ok(output) if output.status.success() => Ok(()),
                Ok(output) => Err(first_line(&output.stderr, &output.stdout)),
                Err(error) => Err(format!("Could not ask the system for permission: {error}")),
            }
        };
        let _ = weak.upgrade_in_event_loop(move |ui| match outcome {
            Ok(()) => refresh_net_access(&ui),
            Err(detail) => {
                ui.set_net_access_code("failed".into());
                ui.set_net_access_detail(detail.into());
            }
        });
    });
}

#[cfg(target_os = "linux")]
fn first_line(stderr: &[u8], stdout: &[u8]) -> String {
    let stderr = String::from_utf8_lossy(stderr);
    let stdout = String::from_utf8_lossy(stdout);
    let text = if stderr.trim().is_empty() {
        stdout.as_ref()
    } else {
        stderr.as_ref()
    };
    text.lines()
        .find(|line| !line.trim().is_empty())
        .unwrap_or("The system did not allow network access.")
        .trim()
        .to_string()
}

enum TvStatus {
    Pairing,
    NotPaired,
    PickTv,
    Looking,
    Connecting(String),
    Approval,
    AskingCode,
    TypeCode,
    Connected(String),
    PairError(String),
    Error(String),
}

fn update_tv_status(weak: &slint::Weak<AppWindow>, status: TvStatus, online: bool) {
    let (code, detail) = match status {
        TvStatus::Pairing => ("pairing", String::new()),
        TvStatus::NotPaired => ("not-paired", String::new()),
        TvStatus::PickTv => ("pick-tv", String::new()),
        TvStatus::Looking => ("looking", String::new()),
        TvStatus::Connecting(detail) => ("connecting", detail),
        TvStatus::Approval => ("approval", String::new()),
        TvStatus::AskingCode => ("asking-code", String::new()),
        TvStatus::TypeCode => ("type-code", String::new()),
        TvStatus::Connected(detail) => ("connected", detail),
        TvStatus::PairError(detail) => ("pair-error", detail),
        TvStatus::Error(detail) => ("error", detail),
    };
    let code = code.to_string();
    let _ = weak.upgrade_in_event_loop(move |ui| {
        ui.set_tv_status_code(code.into());
        ui.set_tv_status_detail(detail.into());
        ui.set_online(online);
    });
}

fn update_host_status(weak: &slint::Weak<AppWindow>, code: &str, detail: &str) {
    let code = code.to_string();
    // A tool's stderr can run for dozens of lines; the status row shows one short line.
    let detail = status_line(detail);
    let _ = weak.upgrade_in_event_loop(move |ui| {
        ui.set_host_status_code(code.clone().into());
        ui.set_host_status_detail(detail.into());
        refresh_laptop_rows(&ui, &code);
    });
}

fn laptop_rows(
    store: Option<&Store>,
    status: &str,
    discovered: &[HostAnnouncement],
) -> ModelRc<LaptopRow> {
    let mut rows = Vec::new();
    let paired = store.and_then(|s| s.paired_host.as_ref());
    if let Some(pairing) = paired {
        let state = if status == "open" || status == "connected" {
            "connected"
        } else {
            "paired"
        };
        rows.push(LaptopRow {
            id: format!("paired:{}", pairing.announcement.host).into(),
            name: pairing.accepted.host_name.clone().into(),
            state: state.into(),
            ip: pairing.announcement.host.clone().into(),
        });
    }
    for (index, host) in discovered.iter().enumerate() {
        let same = paired.is_some_and(|p| {
            p.announcement.host == host.host
                || (!host.id.is_empty() && p.accepted.host_id == host.id)
        });
        if same {
            continue;
        }
        rows.push(LaptopRow {
            id: format!("nearby:{index}").into(),
            name: if host.name.is_empty() {
                host.host.clone()
            } else {
                host.name.clone()
            }
            .into(),
            state: "nearby".into(),
            ip: host.host.clone().into(),
        });
    }
    ModelRc::from(Rc::new(VecModel::from(rows)))
}

fn refresh_laptop_rows(ui: &AppWindow, status: &str) {
    let rows = {
        let app_store = APP_STORE.lock().unwrap();
        let store = app_store.as_ref().map(|s| s.lock().unwrap());
        let discovered = DISCOVERED_HOSTS.lock().unwrap();
        laptop_rows(store.as_deref(), status, &discovered)
    };
    ui.set_laptop_devices(rows);
}

/// The host refused this phone (it revoked the pairing, or no longer knows the phone's
/// certificate): forget the pairing so the next tap on the host pairs again, and say so.
fn forget_paired_host(weak: &slint::Weak<AppWindow>, store: &Arc<Mutex<Store>>) {
    {
        let mut s = store.lock().unwrap();
        s.paired_host = None;
        if let Err(error) = s.save() {
            log::warn!("could not forget the revoked host pairing: {error}");
        }
    }
    let _ = weak.upgrade_in_event_loop(|ui| ui.set_hosts(ModelRc::default()));
    update_host_status(weak, "revoked", "");
}

/// The first line of a message, cut to a length a status row can show.
fn status_line(message: &str) -> String {
    let line = message.lines().next().unwrap_or("").trim();
    if line.chars().count() <= 140 {
        line.to_string()
    } else {
        let mut cut: String = line.chars().take(140).collect();
        cut.push('…');
        cut
    }
}

#[cfg(target_os = "android")]
fn discover_omacontrol_hosts(
    wait: Duration,
    cancel: &AtomicBool,
    ignore_ip: Option<&str>,
) -> omacontrol_core::Result<Vec<HostAnnouncement>> {
    android_multicast::with_multicast_lock(|| {
        omacontrol_core::host::discover_first(wait, cancel, |host| !is_own_host(host, ignore_ip))
    })
    .map_err(|error| Error::Protocol(format!("Wi-Fi multicast access: {error}")))?
}

#[cfg(not(target_os = "android"))]
fn discover_omacontrol_hosts(
    wait: Duration,
    cancel: &AtomicBool,
    ignore_ip: Option<&str>,
) -> omacontrol_core::Result<Vec<HostAnnouncement>> {
    omacontrol_core::host::discover_first(wait, cancel, |host| !is_own_host(host, ignore_ip))
}

/// A host on this very device cannot be paired, so it never reaches the list.
fn is_own_host(host: &HostAnnouncement, own_ip: Option<&str>) -> bool {
    let address = host.host.trim();
    address.is_empty() || address == "0.0.0.0" || address == "::" || Some(address) == own_ip
}

fn language_for_locale(locale: &str) -> &'static str {
    let locale = locale
        .trim()
        .split(['.', '@'])
        .next()
        .unwrap_or_default()
        .replace('-', "_");
    let normalized = locale.to_ascii_lowercase();
    let language = normalized.split('_').next().unwrap_or_default();
    match language {
        "de" => "de",
        "es" => "es",
        "fr" => "fr",
        "hi" => "hi",
        "it" => "it",
        "ja" => "ja",
        "pt" => "pt",
        "ru" => "ru",
        "tr" => "tr",
        "zh" if !normalized.contains("hant")
            && !["_tw", "_hk", "_mo"]
                .iter()
                .any(|region| normalized.ends_with(region)) =>
        {
            "zh_CN"
        }
        _ => "en",
    }
}

fn valid_language(language: &str) -> bool {
    matches!(
        language,
        "system" | "en" | "de" | "es" | "fr" | "hi" | "it" | "ja" | "pt" | "ru" | "tr" | "zh_CN"
    )
}

fn select_translation(language: &str) {
    let selected = if language == "system" {
        #[cfg(target_os = "android")]
        let locale = match android_language_tag() {
            Ok(locale) => locale,
            Err(error) => {
                log::warn!("could not read Android system language: {error}");
                "en".to_string()
            }
        };
        #[cfg(target_os = "ios")]
        let locale = ios::language_tag().unwrap_or_else(|| "en".to_string());
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        let locale = ["LC_ALL", "LC_MESSAGES", "LANG"]
            .iter()
            .filter_map(|name| std::env::var(name).ok())
            .find(|value| !value.is_empty())
            .unwrap_or_else(|| "en".to_string());
        language_for_locale(&locale)
    } else {
        language
    };
    if let Err(error) = slint::select_bundled_translation(selected) {
        log::warn!("could not select translation {selected}: {error}");
        if let Err(fallback_error) = slint::select_bundled_translation("en") {
            log::error!("could not select English translation fallback: {fallback_error}");
        }
    }
}

#[cfg(target_os = "android")]
fn android_language_tag() -> Result<String, jni::errors::Error> {
    use jni::objects::{JObject, JString, JValue};
    use jni::JavaVM;

    let context = ndk_context::android_context();
    let vm = unsafe { JavaVM::from_raw(context.vm().cast()) }?;
    let mut env = vm.attach_current_thread()?;
    let context = unsafe { JObject::from_raw(context.context().cast()) };
    let resources = env
        .call_method(
            &context,
            "getResources",
            "()Landroid/content/res/Resources;",
            &[],
        )?
        .l()?;
    let configuration = env
        .call_method(
            &resources,
            "getConfiguration",
            "()Landroid/content/res/Configuration;",
            &[],
        )?
        .l()?;
    let locales = env
        .call_method(
            &configuration,
            "getLocales",
            "()Landroid/os/LocaleList;",
            &[],
        )?
        .l()?;
    let locale = env
        .call_method(&locales, "get", "(I)Ljava/util/Locale;", &[JValue::Int(0)])?
        .l()?;
    let tag = env
        .call_method(&locale, "toLanguageTag", "()Ljava/lang/String;", &[])?
        .l()?;
    let language_tag: String = env.get_string(&JString::from(tag))?.into();
    Ok(language_tag)
}

/// A faint tick under the finger (Android and iOS; desktops have nothing to vibrate).
fn haptic_tick() {
    #[cfg(target_os = "android")]
    haptics::tick();
    #[cfg(target_os = "ios")]
    ios::tick();
}

/// The phone's IR blaster (Android only).
fn blaster() -> Option<Arc<dyn IrTransmitter>> {
    #[cfg(target_os = "android")]
    {
        let ir = android_ir::AndroidIr;
        if ir.has_emitter() {
            return Some(Arc::new(ir));
        }
    }
    None
}

/// What the worker thread is asked to do.
/// The pause between digits when a saved channel is tuned.
const TUNE_DIGIT_GAP_MS: u64 = 350;
/// The live feed's pace: a frame every 100 ms (10 fps) while the desktop page is open.
const FEED_INTERVAL: Duration = Duration::from_millis(100);
/// The same pace, as the frame rate a 0.13+ host streams at.
const FEED_FPS: u8 = 10;
/// Two taps within this gap start a drag on the second press.
const TAP_GAP: Duration = Duration::from_millis(300);
/// A press held this long without moving is a right click.
const HOLD_FOR_RIGHT_CLICK: Duration = Duration::from_millis(550);
/// How many pointer pixels one radian of air-mouse tilt covers.
#[cfg(target_os = "android")]
const AIR_MOUSE_GAIN: f32 = 1200.0;
/// Gives the user time to observe the AC before the next NEC candidate is sent.
const NEC_SCAN_STEP_GAP_MS: u64 = 350;

enum Job {
    Scan,
    HostDiscover,
    HostSelect(i32),
    /// A laptop the Add drawer found nearby: pair with it.
    HostPair(HostAnnouncement),
    /// A laptop typed in by address (an IP or a name) and its pairing port.
    HostAddress(String, u16),
    /// A control for the paired host's desktop, handled on the desktop session thread.
    HostDesktop(DesktopJob),
    /// A TV, projector or speaker added by IP: find its brand (unless the drawer already knows it),
    /// optional PJLink password, then connect.
    Probe(String, Option<Brand>, Option<String>),
    Connect(Device),
    Press(Key),
    LongPress(Key),
    Text(String),
    Launch(App),
    /// IR frames for the air conditioner, sent one after another.
    Ac(Vec<Pattern>),
    /// A bounded NEC discovery sweep; cancellation is checked between frames.
    AcScan {
        candidates: Vec<String>,
        cancel: Arc<AtomicBool>,
        dismissed: Arc<AtomicBool>,
    },
    /// A saved channel: its digits, one after another.
    Tune(String),
    /// The code an Android TV shows while pairing.
    Pair(String),
    CancelPair,
    #[cfg(target_os = "android")]
    VoiceStart,
    #[cfg(target_os = "android")]
    VoiceAudio(Vec<u8>),
    #[cfg(target_os = "android")]
    VoiceStop,
    #[cfg(target_os = "android")]
    VoiceError(String),
    /// What the phone's own recognizer heard: open the TV's search and type it there.
    VoiceText(String),
    /// Settings › Feedback, sent to the maintainer's inbox.
    Feedback(FeedbackForm),
}

/// One control for the paired host's desktop. Sent from the UI to the desktop session thread.
enum DesktopJob {
    /// Open the session and show the desktop.
    Open,
    PointerMove(i32, i32),
    /// The finger landed on the pad.
    PointerDown,
    /// The finger left the pad; true when it moved more than a jitter while down.
    PointerUp(bool),
    /// Scroll by whole wheel ticks: positive `dy` scrolls down, positive `dx` right.
    PointerScroll(i32, i32),
    /// More than one finger is down (`true`) or back to one or none (`false`): the
    /// two-finger scroll's recognizer tells the pad to swallow its clicks meanwhile.
    PadMultiTouch(bool),
    /// A quick, unmoved three-finger tap: the host's middle mouse button.
    MiddleClick,
    /// A horizontal three-finger swipe: `1` switches to the next workspace, `-1`
    /// to the previous one.
    WorkspaceSwitch(i32),
    /// A multi-finger shortcut chord played on the host (keys pressed in order,
    /// released in reverse).
    Shortcut(&'static [&'static str]),
    /// The paired host's audio on the phone: `true` opens the audio stream and
    /// starts playing it, `false` stops both.
    Audio(bool),
    /// The phone's microphone on the host: `true` starts recording and feeds the
    /// host's virtual mic source, `false` stops both.
    Mic(bool),
    SendText(String),
    SetBrightness(i32),
    FocusMonitor(i32),
    /// Close the session and go back to the host settings.
    Close,
}

/// Where the desktop session thread listens for controls; the air mouse's pointer
/// moves arrive on the UI thread from the gyroscope, so they need this to reach it.
static DESKTOP_JOBS: Mutex<Option<Sender<DesktopJob>>> = Mutex::new(None);

static APP_STORE: Mutex<Option<Arc<Mutex<Store>>>> = Mutex::new(None);
static DISCOVERED_HOSTS: Mutex<Vec<HostAnnouncement>> = Mutex::new(Vec::new());

/// Whether the phone should be playing the host's audio, and the flag that ends
/// the player thread when the toggle goes off or the session closes. The sensors
/// pattern again: a thread keeps reading for a moment after the toggle, so the
/// flag, not the toggle, is the thread's truth.
static AUDIO_STOP: AtomicBool = AtomicBool::new(false);
/// Same pattern for the phone's microphone thread.
static MIC_STOP: AtomicBool = AtomicBool::new(false);

/// The air mouse's un-flushed rotation, in radians, with the last sample's timestamp.
#[cfg(target_os = "android")]
static AIR_MOUSE: Mutex<(f32, f32, Option<i64>)> = Mutex::new((0.0, 0.0, None));
/// Whether the gyroscope should be driving the pointer at all. The sensors keep
/// sending samples for a moment after a stop, and a leftover rotation must never
/// reach the pointer with the air mouse switched off.
#[cfg(target_os = "android")]
static AIR_MOUSE_ON: AtomicBool = AtomicBool::new(false);

#[derive(Clone)]
enum IrDatabaseItem {
    Directory(omacontrol_core::ir_database::Entry),
    File(omacontrol_core::ir_database::Entry),
    Signal(omacontrol_core::ir_import::Imported),
}

#[derive(Default)]
struct IrDatabaseBrowser {
    active: bool,
    /// True for the general AV IR browser (browse categories and copy a code); false for
    /// the AC picker, whose signals start AC setup/import.
    browse: bool,
    loading: bool,
    location: String,
    query: String,
    error: String,
    copied: String,
    copy_code: String,
    copy_tick: i32,
    items: Vec<IrDatabaseItem>,
    visible: Vec<usize>,
    history: Vec<(String, Vec<IrDatabaseItem>)>,
    generation: u64,
}

impl IrDatabaseBrowser {
    fn refresh_visible(&mut self) {
        let query = self.query.trim().to_ascii_lowercase();
        self.visible = self
            .items
            .iter()
            .enumerate()
            .filter_map(|(index, item)| {
                let label = match item {
                    IrDatabaseItem::Directory(entry) | IrDatabaseItem::File(entry) => {
                        entry.name.replace('_', " ")
                    }
                    IrDatabaseItem::Signal(signal) if signal.name.is_empty() => {
                        format!("Signal {}", index + 1)
                    }
                    IrDatabaseItem::Signal(signal) => signal.name.clone(),
                };
                (query.is_empty() || label.to_ascii_lowercase().contains(&query)).then_some(index)
            })
            .collect();
    }

    fn labels(&self) -> Vec<SharedString> {
        self.visible
            .iter()
            .filter_map(|&index| self.items.get(index))
            .enumerate()
            .map(|(row, item)| match item {
                IrDatabaseItem::Directory(entry) | IrDatabaseItem::File(entry) => {
                    entry.name.replace('_', " ").into()
                }
                IrDatabaseItem::Signal(signal) if signal.name.is_empty() => {
                    format!("Signal {}", row + 1).into()
                }
                IrDatabaseItem::Signal(signal) => signal.name.clone().into(),
            })
            .collect()
    }
}

fn update_ir_database_ui(weak: &slint::Weak<AppWindow>, state: &IrDatabaseBrowser) {
    let active = state.active;
    let browse = state.browse;
    let loading = state.loading;
    let can_back = !state.history.is_empty();
    let location = state.location.clone();
    let query = state.query.clone();
    let error = state.error.clone();
    let copied = state.copied.clone();
    let copy_code = state.copy_code.clone();
    let copy_tick = state.copy_tick;
    let items = state.labels();
    let _ = weak.upgrade_in_event_loop(move |ui| {
        ui.set_ac_database_active(active);
        ui.set_ac_database_browse(browse);
        ui.set_ac_database_loading(loading);
        ui.set_ac_database_can_back(can_back);
        ui.set_ac_database_location(location.into());
        ui.set_ac_database_query(query.into());
        ui.set_ac_database_error(error.into());
        ui.set_ac_database_copied(copied.into());
        ui.set_ac_database_copy_code(copy_code.into());
        ui.set_ac_database_copy_tick(copy_tick);
        ui.set_ac_database_items(ModelRc::from(Rc::new(VecModel::from(items))));
    });
}

fn finish_ir_database_load(
    weak: &slint::Weak<AppWindow>,
    browser: &Arc<Mutex<IrDatabaseBrowser>>,
    generation: u64,
    result: std::result::Result<Vec<IrDatabaseItem>, String>,
) {
    let mut state = browser.lock().unwrap();
    if !state.active || state.generation != generation {
        return;
    }
    state.loading = false;
    match result {
        Ok(items) => {
            state.items = items;
            state.error.clear();
        }
        Err(error) => {
            state.items.clear();
            state.error = error;
        }
    }
    state.refresh_visible();
    update_ir_database_ui(weak, &state);
}

/// Applies one AC key to the state we show. Per-key (NEC) remotes never report back, so this
/// is our own count of what the AC should be doing.
fn apply_ac_key(state: &mut omacontrol_core::ac::AcState, action: &str, per_key: bool) -> Option<AcChange> {
    use omacontrol_core::ac::{NEC_MAX_TEMP, NEC_MIN_TEMP};
    Some(match action {
        "power" => {
            state.power = !state.power;
            // Switching it by hand overrides a timer, as on the AC's own remote.
            state.timer = None;
            AcChange::State
        }
        "mode" => {
            state.mode = state.mode.next();
            AcChange::State
        }
        "fan" => {
            state.fan = state.fan.next();
            AcChange::State
        }
        "warmer" if per_key => {
            state.step_temp(true, NEC_MIN_TEMP, NEC_MAX_TEMP);
            AcChange::State
        }
        "cooler" if per_key => {
            state.step_temp(false, NEC_MIN_TEMP, NEC_MAX_TEMP);
            AcChange::State
        }
        "warmer" => {
            state.warmer();
            AcChange::State
        }
        "cooler" => {
            state.cooler();
            AcChange::State
        }
        // The AC keeps its own timer (each press steps it); we only send the key.
        "timer" if per_key => AcChange::State,
        "swing" => {
            state.swing = !state.swing;
            AcChange::Swing
        }
        "sleep" => {
            state.sleep = !state.sleep;
            AcChange::Sleep
        }
        _ => return None,
    })
}

/// The shared state of a NEC sweep (finding the power code, or learning one more key).
#[derive(Clone, Default)]
struct NecScan {
    cancel: Rc<RefCell<Option<Arc<AtomicBool>>>>,
    dismissed: Rc<RefCell<Option<Arc<AtomicBool>>>>,
    /// Each candidate as a code `custom_frames` plays (`NEC …`, `SAMSUNG …`, `SONY …`).
    candidates: Rc<RefCell<Vec<String>>>,
    selected: Rc<Cell<usize>>,
}

impl NecScan {
    fn start(&self, ui: &AppWindow, tx: &Sender<Job>, candidates: Vec<String>) {
        let cancel = Arc::new(AtomicBool::new(false));
        let dismissed = Arc::new(AtomicBool::new(false));
        *self.cancel.borrow_mut() = Some(cancel.clone());
        *self.dismissed.borrow_mut() = Some(dismissed.clone());
        *self.candidates.borrow_mut() = candidates.clone();
        self.selected.set(0);
        ui.set_ac_scan_active(true);
        ui.set_ac_scan_finished(false);
        ui.set_ac_scan_cancelled(false);
        ui.set_ac_scan_count(0);
        ui.set_ac_scan_index(0);
        ui.set_ac_scan_review(false);
        ui.set_ac_scan_total(candidates.len() as i32);
        ui.set_ac_scan_code("".into());
        ui.set_ac_scan_result("".into());
        if let Err(e) = tx.send(Job::AcScan { candidates, cancel, dismissed }) {
            *self.cancel.borrow_mut() = None;
            ui.set_ac_scan_active(false);
            ui.set_ac_scan_finished(true);
            ui.set_ac_scan_result(e.to_string().into());
        }
    }

    /// Closes the card, whatever the sweep is doing.
    fn close(&self, ui: &AppWindow) {
        if let Some(dismissed) = self.dismissed.borrow().as_ref() {
            dismissed.store(true, Ordering::Relaxed);
        }
        if let Some(cancel) = self.cancel.borrow_mut().take() {
            cancel.store(true, Ordering::Relaxed);
        }
        ui.set_ac_scan_active(false);
        ui.set_ac_scan_finished(false);
        ui.set_ac_scan_cancelled(false);
        ui.set_ac_scan_review(false);
        ui.set_ac_scan_result("".into());
        ui.set_ac_learning("".into());
    }
}

fn nec_label(address: u8, command: u8) -> String {
    format!("NEC {:08X}", omacontrol_core::ir::nec_code(address, command))
}

/// An IR TV gets a magic key in place of the second Home; it shows `?` until it is learned.
fn show_tv_magic(ui: &AppWindow, d: &Device) {
    ui.set_tv_ir(d.transport == omacontrol_core::tv::Transport::Infrared);
    ui.set_tv_magic_learned(d.ac_keys.contains_key("magic"));
}

fn nec_codes(candidates: Vec<(u8, u8)>) -> Vec<String> {
    candidates.into_iter().map(|(address, command)| nec_label(address, command)).collect()
}

/// The frames of one scan candidate (empty if it doesn't parse, which our own codes always do).
fn code_frames(code: &str) -> Vec<omacontrol_core::ir::Pattern> {
    omacontrol_core::ac::custom_frames(code).unwrap_or_default()
}

/// Shows an air conditioner on the AC page.
fn show_ac(ui: &AppWindow, d: &Device) {
    let s = d.ac_state;
    ui.set_current_is_ac(true);
    ui.set_ac_name(d.name.clone().into());
    let nec = d.ac_code.as_deref().and_then(omacontrol_core::ac::nec_parts).is_some();
    ui.set_ac_power_only(d.ac_code.is_some() && !nec && d.ac_keys.is_empty());
    ui.set_ac_nec(nec);
    let has = |key: &str| d.ac_keys.contains_key(key);
    ui.set_ac_learned(AcLearned {
        mode: has("mode"),
        fan: has("fan"),
        cooler: has("cooler"),
        warmer: has("warmer"),
        timer: has("timer"),
        sleep: has("sleep"),
        swing: has("swing"),
    });
    ui.set_ac_status(match (&d.ac_protocol, d.ac_code.is_some()) {
        (_, true) => d
            .ac_code
            .as_deref()
            .filter(|code| code.starts_with("NEC "))
            .map(|code| format!("{code} · IR").into())
            .unwrap_or_else(|| "code · IR".into()),
        (Some(p), false) => format!("{} · IR", p.label()).into(),
        (None, false) => "not set up yet".into(),
    });
    ui.set_ac_status_error(false);
    // A timer that ran out already did its job on the AC.
    let mut s = s;
    s.settle_timer(omacontrol_core::ac::now_unix());
    let spec = d.ac_protocol.and_then(|p| p.timer_spec());
    ui.set_ac_timer_supported(spec.is_some());
    ui.set_ac_timer_step(spec.map_or(30, |t| i32::from(t.step)));
    ui.set_ac_timer_max(spec.map_or(24 * 60, |t| i32::from(t.max)));
    let now = omacontrol_core::ac::now_unix();
    ui.set_ac_timer_left(s.timer.map_or(0, |t| i32::from(t.minutes_left(now))));
    ui.set_ac_timer_on(s.timer.is_some_and(|t| t.turns_on));
    ui.set_ac_power(s.power);
    ui.set_ac_temp(s.temp as i32);
    ui.set_ac_mode(s.mode.label().into());
    ui.set_ac_fan(s.fan.label().into());
    ui.set_ac_swing(s.swing);
    ui.set_ac_sleep(s.sleep);
    ui.global::<Feedback>().set_ir(true);
}

fn show_ac_setup(ui: &AppWindow, index: usize, tested: bool) {
    ui.set_ac_setup_index(index as i32);
    ui.set_ac_setup_count(AcProtocol::ALL.len() as i32);
    ui.set_ac_setup_protocol(AcProtocol::ALL[index].label().into());
    ui.set_ac_setup_error("".into());
    ui.set_ac_setup_tested(tested);
}

fn color(rgb: omacontrol_core::theme::Rgb) -> Color {
    Color::from_argb_encoded(rgb.argb())
}

/// Paints the whole UI with an Omarchy theme.
fn apply_theme(ui: &AppWindow, theme: &OmaTheme) {
    let g = ui.global::<Theme>();
    let (bg, fg) = (theme.background, theme.foreground);
    g.set_name(theme.name.clone().into());
    g.set_bg(color(bg));
    g.set_fg(color(fg));
    g.set_accent(color(theme.accent));
    g.set_key(color(theme.key()));
    g.set_key_pressed(color(bg.mix(fg, 0.14)));
    g.set_key_border(color(theme.key_border()));
    g.set_operator(color(theme.operator()));
    g.set_operator_pressed(color(bg.mix(fg, 0.25)));
    g.set_primary_pressed(color(fg.mix(bg, 0.22)));
    g.set_divider(color(theme.divider()));
    g.set_muted(color(theme.muted()));
}

#[cfg(target_os = "linux")]
const OMARCHY_THEME_NAME: &str = "Omarchy (live)";

#[cfg(target_os = "linux")]
fn omarchy_colors_path() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .map(|home| PathBuf::from(home).join(".local/state/omarchy/current/theme/colors.toml"))
}

#[cfg(target_os = "linux")]
fn load_omarchy_theme() -> Result<(OmaTheme, String), String> {
    let path = omarchy_colors_path().ok_or_else(|| "HOME is not set".to_string())?;
    let source = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let theme =
        OmaTheme::from_omarchy_colors(OMARCHY_THEME_NAME, &source).map_err(|e| e.to_string())?;
    Ok((theme, source))
}

#[cfg(target_os = "linux")]
fn selected_theme(name: &str) -> Result<OmaTheme, String> {
    if name == OMARCHY_THEME_NAME {
        load_omarchy_theme().map(|(theme, _)| theme)
    } else {
        Ok(OmaTheme::named(name))
    }
}

#[cfg(not(target_os = "linux"))]
fn selected_theme(name: &str) -> Result<OmaTheme, String> {
    Ok(OmaTheme::named(name))
}

#[cfg(target_os = "linux")]
fn watch_omarchy_theme(
    weak: slint::Weak<AppWindow>,
    store: Arc<Mutex<Store>>,
    initial_source: String,
) -> slint::Timer {
    let timer = slint::Timer::default();
    let mut last_observed = Some(initial_source);
    timer.start(
        slint::TimerMode::Repeated,
        Duration::from_secs(1),
        move || {
            let selected = store.lock().unwrap().theme.clone();
            if selected
                .as_deref()
                .is_some_and(|name| name != OMARCHY_THEME_NAME)
            {
                return;
            }

            match load_omarchy_theme() {
                Ok((theme, source)) if last_observed.as_deref() != Some(source.as_str()) => {
                    last_observed = Some(source);
                    if let Some(ui) = weak.upgrade() {
                        apply_theme(&ui, &theme);
                    }
                }
                Ok(_) => {}
                Err(error) => {
                    let marker = format!("\0{error}");
                    if last_observed.as_deref() != Some(marker.as_str()) {
                        log::warn!("could not read Omarchy theme: {error}");
                        last_observed = Some(marker);
                    }
                }
            }
        },
    );
    timer
}

/// The saved channels of the current TV.
fn channel_rows(store: &Store) -> ModelRc<ChannelRow> {
    let rows: Vec<ChannelRow> = store
        .current
        .as_deref()
        .and_then(|ip| store.device(ip))
        .map(|d| {
            d.channels
                .iter()
                .map(|c| ChannelRow {
                    number: c.number.clone().into(),
                    name: c.name.clone().into(),
                })
                .collect()
        })
        .unwrap_or_default();
    ModelRc::from(Rc::new(VecModel::from(rows)))
}

fn rows(store: &Store, archived: bool) -> ModelRc<DeviceRow> {
    let mut devices: Vec<&Device> = store
        .devices
        .iter()
        .filter(|d| d.archived == archived)
        .collect();
    // TVs, then projectors, soundbars, then air conditioners; the saved order holds inside each section.
    devices.sort_by_key(|d| d.section());
    let mut last_group = None;
    let rows: Vec<DeviceRow> = devices
        .into_iter()
        .map(|d| {
            let group = match d.section() {
                DeviceSection::Tv => 0,
                DeviceSection::Projector => 1,
                DeviceSection::Soundbar => 2,
                DeviceSection::AirConditioner => 3,
            };
            let section_start = last_group != Some(group);
            last_group = Some(group);
            DeviceRow {
                id: d.ip.clone().into(),
                name: d.name.clone().into(),
                meta: if d.is_ac() {
                    match (&d.ac_protocol, d.ac_code.is_some()) {
                        (_, true) => "code · IR".into(),
                        (Some(p), false) => format!("{} · IR", p.label()).into(),
                        (None, false) => "IR · tap to set up".into(),
                    }
                } else if d.transport == Transport::Infrared {
                    format!("{} · IR", d.brand.label()).into()
                } else if d.model.is_empty() {
                    d.brand.label().into()
                } else {
                    format!("{} · {}", d.model, d.brand.label()).into()
                },
                ip: if d.transport == Transport::Infrared {
                    "IR".into()
                } else {
                    d.ip.rsplit('.').next().unwrap_or_default().into()
                },
                current: store.current.as_deref() == Some(d.ip.as_str()),
                ac: d.is_ac(),
                group,
                section_start,
            }
        })
        .collect();
    ModelRc::from(Rc::new(VecModel::from(rows)))
}

/// Starts the app. `inset_top` / `inset_bottom` keep the UI clear of the status and navigation bars.
pub fn run(data_dir: PathBuf, inset_top: f32, inset_bottom: f32) {
    let ui = AppWindow::new().expect("the window opens");
    #[cfg(target_os = "linux")]
    let (host_approval_tx, host_approval_rx) = mpsc::channel::<HostApprovalRequest>();
    #[cfg(target_os = "linux")]
    let host_server = start_linux_host_server(host_approval_tx);
    let store = Arc::new(Mutex::new(Store::load(&data_dir)));
    *APP_STORE.lock().unwrap() = Some(store.clone());
    let selected_language = store
        .lock()
        .unwrap()
        .language
        .as_deref()
        .unwrap_or("system")
        .to_string();
    select_translation(&selected_language);
    ui.set_language(selected_language.into());

    #[cfg(target_os = "linux")]
    let live_theme = omarchy_colors_path()
        .filter(|path| path.is_file())
        .and_then(|_| match load_omarchy_theme() {
            Ok(theme) => Some(theme),
            Err(error) => {
                log::warn!("could not load Omarchy theme: {error}");
                None
            }
        });

    {
        let s = store.lock().unwrap();
        #[cfg(target_os = "linux")]
        let theme = if s.theme.as_deref() == Some(OMARCHY_THEME_NAME)
            || (s.theme.is_none() && live_theme.is_some())
        {
            live_theme
                .as_ref()
                .map(|(theme, _)| theme.clone())
                .unwrap_or_else(|| OmaTheme::named("Tokyo Night"))
        } else {
            OmaTheme::named(s.theme.as_deref().unwrap_or("Tokyo Night"))
        };
        #[cfg(not(target_os = "linux"))]
        let theme = OmaTheme::named(s.theme.as_deref().unwrap_or("Tokyo Night"));
        apply_theme(&ui, &theme);
        ui.set_dpad_round(s.dpad_round);
        ui.set_voice_supported(false);
        ui.set_devices(rows(&s, ui.get_archived_view()));
        ui.set_laptop_devices(laptop_rows(Some(&s), "paired", &DISCOVERED_HOSTS.lock().unwrap()));
        ui.set_channels(channel_rows(&s));
        if let Some(host) = s.paired_host.as_ref() {
            ui.set_host_status_code("paired".into());
            ui.set_host_status_detail(host.accepted.host_name.clone().into());
            ui.set_hosts(ModelRc::from(Rc::new(VecModel::from(vec![format!(
                "{} ({})",
                host.announcement.name, host.announcement.host
            )
            .into()]))));
        } else {
            ui.set_host_status_code("unpaired".into());
            ui.set_host_status_detail("".into());
            ui.set_hosts(ModelRc::default());
        }
        if let Some(d) = s.current.as_deref().and_then(|ip| s.device(ip)) {
            if d.is_ac() {
                show_ac(&ui, d);
                ui.set_page(if d.ac_protocol.is_some() || d.ac_code.is_some() { 4 } else { 0 });
            } else {
                ui.set_tv_name(d.name.clone().into());
                show_tv_magic(&ui, d);
                ui.set_page(1);
                ui.set_voice_supported(false);
            }
        }
    }
    ui.set_inset_top(inset_top);
    ui.set_inset_bottom(inset_bottom);
    ui.set_version(env!("CARGO_PKG_VERSION").into());
    ui.set_ip_address(local_ip_address().unwrap_or_default().into());
    ui.set_can_add_host(cfg!(any(target_os = "android", target_os = "ios")));
    ui.set_host_mode(cfg!(target_os = "linux"));
    ui.set_air_mouse_supported(cfg!(target_os = "android"));
    // Turning a phone sideways on the desktop page fills it with the laptop; a desktop
    // window that happens to be wide keeps the normal page.
    ui.set_rotation_fullscreen(cfg!(any(target_os = "android", target_os = "ios")));
    // The rotate button needs the activity's orientation, so Android only (iOS keeps
    // the app upright for now).
    ui.set_rotate_supported(cfg!(target_os = "android"));
    // The manifest leaves orientation unlocked so Android 14+/HyperOS honour runtime
    // landscape requests on the desktop page; lock portrait here for every other page.
    #[cfg(target_os = "android")]
    android_ui::reset();
    // The air mouse: the gyroscope's samples accumulate here, and a fast timer turns
    // the radians into relative pointer moves for the desktop session.
    #[cfg(target_os = "android")]
    {
        android_sensors::set_sink(|motion| {
            if !AIR_MOUSE_ON.load(Ordering::Relaxed) {
                return;
            }
            let mut air = AIR_MOUSE.lock().unwrap();
            // The first sample has no predecessor; cap the step a resumption can take.
            let dt = air
                .2
                .map_or(0.0, |last| ((motion.timestamp - last) as f32 / 1e9).clamp(0.0, 0.1));
            air.2 = Some(motion.timestamp);
            air.0 += motion.y * dt;
            air.1 -= motion.x * dt;
        });
        let timer = Box::leak(Box::new(slint::Timer::default()));
        timer.start(slint::TimerMode::Repeated, Duration::from_millis(30), || {
            if !AIR_MOUSE_ON.load(Ordering::Relaxed) {
                return;
            }
            let radians = {
                let mut air = AIR_MOUSE.lock().unwrap();
                let radians = (air.0, air.1);
                air.0 = 0.0;
                air.1 = 0.0;
                radians
            };
            let (dx, dy) = (
                (radians.0 * AIR_MOUSE_GAIN).round() as i32,
                (radians.1 * AIR_MOUSE_GAIN).round() as i32,
            );
            if dx == 0 && dy == 0 {
                return;
            }
            if let Some(sender) = DESKTOP_JOBS.lock().unwrap().as_ref() {
                let _ = sender.send(DesktopJob::PointerMove(dx, dy));
            }
        });
    }
    // The multi-finger gestures (the two-finger scroll): recognized from the raw
    // touch events the vendored backend forwards, sent straight to the session thread.
    // Only touches that start on the trackpad (upright) or the laptop's screen
    // (fullscreen) make gestures; the page keeps that area up to date.
    let gate_ui = ui.as_weak();
    omacontrol_gestures::set_gate(move |x, y| {
        let Some(ui) = gate_ui.upgrade() else {
            return false;
        };
        let (left, top) = (ui.get_host_gesture_x(), ui.get_host_gesture_y());
        let (width, height) = (ui.get_host_gesture_width(), ui.get_host_gesture_height());
        width > 0.0 && height > 0.0 && x >= left && x < left + width && y >= top && y < top + height
    });
    omacontrol_gestures::set_sink(|gesture| {
        let job = match gesture {
            omacontrol_gestures::Gesture::PadActive(on) => DesktopJob::PadMultiTouch(on),
            omacontrol_gestures::Gesture::Scroll(ticks) => DesktopJob::PointerScroll(0, ticks),
            omacontrol_gestures::Gesture::MiddleClick => DesktopJob::MiddleClick,
            omacontrol_gestures::Gesture::Workspace(step) => DesktopJob::WorkspaceSwitch(step),
            omacontrol_gestures::Gesture::Menu => DesktopJob::Shortcut(&["super", "space"]),
            omacontrol_gestures::Gesture::Fullscreen => DesktopJob::Shortcut(&["super", "f"]),
            omacontrol_gestures::Gesture::Scratchpad => DesktopJob::Shortcut(&["super", "s"]),
            omacontrol_gestures::Gesture::Apps => {
                DesktopJob::Shortcut(&["super", "leftalt", "space"])
            }
            omacontrol_gestures::Gesture::Minimize => DesktopJob::Shortcut(&["super", "m"]),
        };
        if let Some(sender) = DESKTOP_JOBS.lock().unwrap().as_ref() {
            let _ = sender.send(job);
        }
    });
    #[cfg(target_os = "linux")]
    refresh_net_access(&ui);
    #[cfg(target_os = "linux")]
    if firewall::access() == firewall::Access::NeedsGrant {
        log::warn!(
            "the firewall blocks the host ports; Settings › Omarchy host can open them"
        );
    }
    let apps: Vec<SharedString> = App::ALL.iter().map(|a| a.label().into()).collect();
    ui.set_apps(ModelRc::from(Rc::new(VecModel::from(apps))));
    let themes: Vec<SharedString> = OmaTheme::all().into_iter().map(|t| t.name.into()).collect();
    #[cfg(target_os = "linux")]
    let themes = if live_theme.is_some() {
        let mut themes = themes;
        themes.insert(0, OMARCHY_THEME_NAME.into());
        themes
    } else {
        themes
    };
    ui.set_themes(ModelRc::from(Rc::new(VecModel::from(themes))));
    let languages: Vec<SharedString> = [
        "system", "en", "de", "es", "fr", "hi", "it", "ja", "pt", "ru", "tr", "zh_CN",
    ]
    .into_iter()
    .map(Into::into)
    .collect();
    ui.set_languages(ModelRc::from(Rc::new(VecModel::from(languages))));

    let ir = blaster();
    ui.set_has_ir(ir.is_some());
    let host_discovery_cancel = Arc::new(AtomicBool::new(false));
    let jobs = spawn_worker(ui.as_weak(), store.clone(), ir, host_discovery_cancel.clone());

    wire_voice(&ui, &jobs);

    let st = store.clone();
    ui.on_set_dpad_round(move |round| {
        let mut s = st.lock().unwrap();
        s.dpad_round = round;
        let _ = s.save();
    });

    // Reconnect to the last TV, and look for others.
    if let Some(d) = {
        let s = store.lock().unwrap();
        s.current
            .as_deref()
            .and_then(|ip| s.device(ip))
            .filter(|d| !d.is_ac())
            .cloned()
    } {
        let _ = jobs.send(Job::Connect(d));
    }
    let _ = jobs.send(Job::Scan);
    let _ = jobs.send(Job::HostDiscover);

    let tx = jobs.clone();
    ui.on_rescan(move || {
        let _ = tx.send(Job::Scan);
    });

    // A new AC lives here, unsaved, until its setup finds a code: closing setup forgets it.
    let pending_ac: Rc<RefCell<Option<Device>>> = Rc::new(RefCell::new(None));
    let (tx, st, weak, pending) = (jobs.clone(), store.clone(), ui.as_weak(), pending_ac.clone());
    ui.on_pick(move |id| {
        let id = id.to_string();
        pending.borrow_mut().take();
        let device = st
            .lock()
            .unwrap()
            .device(&id)
            .filter(|d| !d.archived)
            .cloned();
        if let (Some(d), Some(ui)) = (device.clone(), weak.upgrade()) {
            if d.is_ac() {
                let mut s = st.lock().unwrap();
                s.current = Some(d.ip.clone());
                if let Err(error) = s.save() {
                    log::warn!("could not save current device selection: {error}");
                }
                ui.set_devices(rows(&s, ui.get_archived_view()));
                ui.set_voice_supported(false);
                show_ac(&ui, &d);
                // Set up once (a protocol, a NEC power code or a pasted code): straight to its keys.
                if d.ac_protocol.is_some() || d.ac_code.is_some() {
                    ui.set_page(4);
                } else {
                    show_ac_setup(&ui, 0, false);
                    ui.set_page(5);
                }
                return;
            }
            ui.set_current_is_ac(false);
            ui.set_voice_supported(false);
            ui.set_pairing(false);
            ui.set_tv_name(d.name.clone().into());
                show_tv_magic(&ui, &d);
            ui.set_page(1);
            {
                // Show this TV's saved channels right away (the connection catches up).
                let mut s = st.lock().unwrap();
                s.current = Some(d.ip.clone());
                ui.set_channels(channel_rows(&s));
                ui.set_devices(rows(&s, ui.get_archived_view()));
                if let Err(error) = s.save() {
                    log::warn!("could not save current device selection: {error}");
                }
            }
            let _ = tx.send(Job::Connect(d));
        }
    });

    let tx = jobs.clone();
    ui.on_open_laptop(move |id| {
        let id = id.to_string();
        if id.starts_with("paired:") {
            let _ = tx.send(Job::HostDesktop(DesktopJob::Open));
        } else if let Some(index) = id.strip_prefix("nearby:").and_then(|i| i.parse::<usize>().ok()) {
            let host = DISCOVERED_HOSTS.lock().unwrap().get(index).cloned();
            if let Some(host) = host {
                let _ = tx.send(Job::HostPair(host));
            }
        }
    });

    let (st, weak) = (store.clone(), ui.as_weak());
    ui.on_set_archived_view(move |archived| {
        if let Some(ui) = weak.upgrade() {
            ui.set_archived_view(archived);
            let s = st.lock().unwrap();
            ui.set_devices(rows(&s, archived));
        }
    });

    let (st, weak) = (store.clone(), ui.as_weak());
    ui.on_archive_device(move |id, archived| {
        let id = id.to_string();
        let mut s = st.lock().unwrap();
        let was_current = s.current.as_deref() == Some(id.as_str());
        if !s.archive_device(&id, archived) {
            return;
        }
        if let Err(error) = s.save() {
            log::warn!("could not save device archive change: {error}");
        }
        if let Some(ui) = weak.upgrade() {
            ui.set_devices(rows(&s, ui.get_archived_view()));
            if was_current && archived {
                ui.set_page(0);
                ui.set_current_is_ac(false);
                ui.set_voice_supported(false);
                ui.set_channels(channel_rows(&s));
            }
        }
    });

    let (st, weak) = (store.clone(), ui.as_weak());
    ui.on_remove_device(move |id| {
        let id = id.to_string();
        let mut s = st.lock().unwrap();
        let was_current = s.current.as_deref() == Some(id.as_str());
        if !s.remove_device(&id) {
            return;
        }
        if let Err(error) = s.save() {
            log::warn!("could not save device removal: {error}");
        }
        if let Some(ui) = weak.upgrade() {
            ui.set_devices(rows(&s, ui.get_archived_view()));
            if was_current {
                ui.set_page(0);
                ui.set_current_is_ac(false);
                ui.set_voice_supported(false);
                ui.set_channels(channel_rows(&s));
            }
        }
    });

    let (st, weak) = (store.clone(), ui.as_weak());
    ui.on_rename_device(move |id, name| {
        let id = id.to_string();
        let name = name.to_string();
        let mut s = st.lock().unwrap();
        if !s.rename_device(&id, &name) {
            return;
        }
        if let Err(error) = s.save() {
            log::warn!("could not save device rename: {error}");
        }
        if let Some(ui) = weak.upgrade() {
            ui.set_devices(rows(&s, ui.get_archived_view()));
            if s.current.as_deref() == Some(id.as_str()) {
                if let Some(device) = s.device(&id) {
                    if device.is_ac() {
                        show_ac(&ui, device);
                    } else {
                        ui.set_tv_name(device.name.clone().into());
                    }
                }
            }
        }
    });

    let (st, weak) = (store.clone(), ui.as_weak());
    ui.on_move_device(move |id, steps| {
        let id = id.to_string();
        let mut s = st.lock().unwrap();
        if !s.move_device(&id, steps as isize) {
            return;
        }
        if let Err(error) = s.save() {
            log::warn!("could not save device order: {error}");
        }
        if let Some(ui) = weak.upgrade() {
            ui.set_devices(rows(&s, ui.get_archived_view()));
        }
    });

    let tx = jobs.clone();
    ui.on_add_ip(move |ip| {
        let ip = ip.trim().to_string();
        if ip.is_empty() {
            return;
        }
        // The worker probes the brands (a few TCP connects) and connects, so the UI never waits.
        let _ = tx.send(Job::Probe(ip, None, None));
    });

    let (tx, st, weak) = (jobs.clone(), store.clone(), ui.as_weak());
    ui.on_add_ir(move |brand| {
        let brand = match brand.as_str() {
            "Samsung" => Brand::Samsung,
            "LG" => Brand::Lg,
            _ => Brand::Sony,
        };
        let d = Device::infrared_tv(brand);
        let mut s = st.lock().unwrap();
        s.upsert(d.clone());
        let _ = s.save();
        if let Some(ui) = weak.upgrade() {
            ui.set_devices(rows(&s, ui.get_archived_view()));
            ui.set_current_is_ac(false);
            ui.set_voice_supported(false);
            ui.set_tv_name(d.name.clone().into());
                show_tv_magic(&ui, &d);
            ui.set_page(1);
        }
        let _ = tx.send(Job::Connect(d));
    });

    // Air conditioners.
    let setup_index = Rc::new(Cell::new(0usize));
    let (st, weak, idx, pending) = (store.clone(), ui.as_weak(), setup_index.clone(), pending_ac.clone());
    ui.on_add_ac(move || {
        let s = st.lock().unwrap();
        let mut n = s.devices.iter().filter(|d| d.is_ac()).count() + 1;
        while s.devices.iter().any(|d| d.ip == format!("ir:ac:{n}")) {
            n += 1;
        }
        let d = Device::infrared_ac(n);
        *pending.borrow_mut() = Some(d.clone());
        if let Some(ui) = weak.upgrade() {
            // A fresh setup: no code or sweep warning left from an earlier one.
            ui.set_ac_setup_code("".into());
            ui.set_ac_setup_scan_warning(false);
            ui.invoke_ac_code_changed("".into());
            ui.set_voice_supported(false);
            show_ac(&ui, &d);
            idx.set(0);
            show_ac_setup(&ui, 0, false);
            ui.set_page(5);
        }
    });

    // The Add devices drawer: its lists, search, live address check and actions.
    add::wire(&ui, jobs.clone(), setup_index.clone());

    let pasted = Rc::new(RefCell::new(String::new()));
    let typed = pasted.clone();
    ui.on_ac_code_changed(move |text| {
        *typed.borrow_mut() = text.to_string();
    });

    let nec_scan = NecScan::default();
    let (tx, st, weak, idx, pasted, scan, pending) = (
        jobs.clone(),
        store.clone(),
        ui.as_weak(),
        setup_index.clone(),
        pasted,
        nec_scan.clone(),
        pending_ac.clone(),
    );
    // Saves the AC being set up, now that it has a code, and makes it current.
    let commit = move |s: &mut omacontrol_core::store::Store| {
        if let Some(d) = pending.borrow_mut().take() {
            s.current = Some(d.ip.clone());
            s.upsert(d);
        }
    };
    ui.on_ac_setup(move |step| {
        let Some(ui) = weak.upgrade() else { return };
        let protocol = AcProtocol::ALL[idx.get()];
        match step.as_str() {
            "test" => {
                let _ = tx.send(Job::Ac(protocol.test_frames()));
                show_ac_setup(&ui, idx.get(), true);
            }
            "next" => {
                idx.set((idx.get() + 1) % AcProtocol::ALL.len());
                show_ac_setup(&ui, idx.get(), false);
            }
            "code" => {
                ui.set_ac_setup_error("".into());
                let power = omacontrol_core::ir_import::ac_import(&pasted.borrow(), "power").and_then(|keys| {
                    let code = keys.get("power").cloned().ok_or_else(|| {
                        omacontrol_core::Error::Protocol("no power code in what was pasted".into())
                    })?;
                    omacontrol_core::ac::custom_frames(&code)
                });
                match power {
                    Ok(frames) => {
                        let _ = tx.send(Job::Ac(frames));
                        show_ac_setup(&ui, idx.get(), true);
                    }
                    Err(e) => ui.set_ac_setup_error(e.to_string().into()),
                }
            }
            "scan-confirm" => {
                ui.set_ac_learning("".into());
                scan.start(&ui, &tx, nec_codes(omacontrol_core::ac::nec_autotest_candidates()));
            }
            "scan-found" => {
                if ui.get_ac_scan_code().is_empty() {
                    return;
                }
                if let Some(cancel) = scan.cancel.borrow_mut().take() {
                    cancel.store(true, Ordering::Relaxed);
                }
                // People tap a beat after the AC reacts, by when the next code is often out:
                // step back one and play it again.
                let sent = ui.get_ac_scan_count().max(1) as usize;
                let selected = sent.saturating_sub(2);
                scan.selected.set(selected);
                ui.set_ac_scan_index(selected as i32);
                ui.set_ac_scan_review(true);
                ui.set_ac_scan_active(false);
                if let Some(code) = scan.candidates.borrow().get(selected) {
                    ui.set_ac_scan_code(code.as_str().into());
                    let _ = tx.send(Job::Ac(code_frames(code)));
                }
            }
            "scan-save" => {
                let code = ui.get_ac_scan_code().to_string();
                if code.is_empty() {
                    return;
                }
                let learning = ui.get_ac_learning().to_string();
                let mut s = st.lock().unwrap();
                if learning.is_empty() {
                    commit(&mut s);
                }
                let Some(ip) = s.current.clone() else { return };
                if learning == "magic" {
                    // An IR TV's magic key: kept with the TV, back on its remote.
                    if let Some(d) = s.devices.iter_mut().find(|d| d.ip == ip && !d.is_ac()) {
                        d.ac_keys.insert(learning, code);
                    }
                    let _ = s.save();
                    drop(s);
                    scan.close(&ui);
                    ui.set_tv_magic_learned(true);
                    return;
                }
                let Some(d) = s.devices.iter_mut().find(|d| d.ip == ip && d.is_ac()) else { return };
                if learning.is_empty() {
                    // A new power code: keys learned for an older one no longer apply.
                    d.ac_protocol = None;
                    d.ac_code = Some(code);
                    d.ac_keys.clear();
                    d.ac_state = omacontrol_core::ac::TEST_STATE;
                } else {
                    // The AC just reacted to this code, so count the key as pressed once.
                    d.ac_keys.insert(learning.clone(), code);
                    apply_ac_key(&mut d.ac_state, &learning, true);
                }
                let d = d.clone();
                let _ = s.save();
                ui.set_devices(rows(&s, ui.get_archived_view()));
                drop(s);
                scan.close(&ui);
                show_ac(&ui, &d);
                ui.set_page(4);
            }
            "scan-dismiss" => scan.close(&ui),
            _ => {
                let mut s = st.lock().unwrap();
                commit(&mut s);
                let Some(ip) = s.current.clone() else { return };
                // A pasted code (or a whole file of them) wins over the protocol being tried.
                let mut imported = omacontrol_core::ir_import::ac_import(&pasted.borrow(), "power")
                    .ok()
                    .filter(|keys| keys.get("power").is_some_and(|c| omacontrol_core::ac::custom_frames(c).is_ok()))
                    .unwrap_or_default();
                let pasted_code = imported.remove("power");
                if let Some(d) = s.devices.iter_mut().find(|d| d.ip == ip) {
                    d.ac_protocol = if pasted_code.is_some() {
                        None
                    } else {
                        Some(protocol)
                    };
                    if pasted_code.is_some() {
                        d.ac_keys = imported;
                    }
                    d.ac_code = pasted_code;
                    d.ac_state = omacontrol_core::ac::TEST_STATE;
                    let d = d.clone();
                    let _ = s.save();
                    ui.set_devices(rows(&s, ui.get_archived_view()));
                    show_ac(&ui, &d);
                    ui.set_page(4);
                }
            }
        }
    });
    let scan = nec_scan.clone();
    ui.on_ac_scan_cancel(move || {
        if let Some(cancel) = scan.cancel.borrow().as_ref() {
            cancel.store(true, Ordering::Relaxed);
        }
    });

    // An IR TV's magic key: plays its learned code, or sweeps the TV's address to learn one.
    let (tx, st, weak, scan) = (jobs.clone(), store.clone(), ui.as_weak(), nec_scan.clone());
    ui.on_tv_magic(move |relearn| {
        let Some(ui) = weak.upgrade() else { return };
        let s = st.lock().unwrap();
        let Some(d) = s.current.as_deref().and_then(|ip| s.device(ip)) else { return };
        if d.is_ac() || d.transport != omacontrol_core::tv::Transport::Infrared {
            return;
        }
        let (learned, brand) = (d.ac_keys.get("magic").cloned(), d.brand);
        drop(s);
        match learned {
            Some(code) if !relearn => {
                let _ = tx.send(Job::Ac(code_frames(&code)));
            }
            _ => {
                ui.set_ac_learning("magic".into());
                scan.start(&ui, &tx, omacontrol_core::ac::tv_learn_candidates(brand));
            }
        }
    });

    let (tx, scan, weak) = (jobs.clone(), nec_scan.clone(), ui.as_weak());
    ui.on_ac_scan_navigate(move |delta| {
        let all = scan.candidates.borrow();
        if all.is_empty() {
            return;
        }
        let next = (scan.selected.get() as isize + delta as isize).clamp(0, all.len() as isize - 1) as usize;
        scan.selected.set(next);
        let code = all[next].clone();
        if let Some(ui) = weak.upgrade() {
            ui.set_ac_scan_index(next as i32);
            ui.set_ac_scan_code(code.as_str().into());
            ui.set_ac_scan_result("".into());
        }
        if let Err(error) = tx.send(Job::Ac(code_frames(&code))) {
            if let Some(ui) = weak.upgrade() {
                ui.set_ac_scan_result(error.to_string().into());
            }
        }
    });

    let (tx, st, weak, scan, pending) =
        (jobs.clone(), store.clone(), ui.as_weak(), nec_scan.clone(), pending_ac.clone());
    ui.on_ac_action(move |action| {
        let Some(ui) = weak.upgrade() else { return };
        if pending.borrow().is_some() {
            // An AC still being set up has no code yet: finish setup first.
            show_ac_setup(&ui, ui.get_ac_setup_index().max(0) as usize, false);
            ui.set_page(5);
            return;
        }
        let mut s = st.lock().unwrap();
        let Some(ip) = s.current.clone() else { return };
        let Some(d) = s.devices.iter_mut().find(|d| d.ip == ip && d.is_ac()) else {
            return;
        };
        d.ac_state.settle_timer(omacontrol_core::ac::now_unix());
        // A code imported (or learned) for this key plays as it is.
        if let Some(frames) = d.ac_keys.get(action.as_str()).and_then(|c| omacontrol_core::ac::custom_frames(c).ok()) {
            let per_key = d.ac_protocol.is_none();
            apply_ac_key(&mut d.ac_state, &action, per_key);
            let d = d.clone();
            let _ = s.save();
            drop(s);
            show_ac(&ui, &d);
            let _ = tx.send(Job::Ac(frames));
            return;
        }
        if let Some(code) = d.ac_code.clone() {
            let frames = match omacontrol_core::ac::nec_parts(&code) {
                // A NEC power code: every key sends its own learned code.
                Some((address, power)) => {
                    let key_code = if action.as_str() == "power" { Some(code.clone()) } else { d.ac_keys.get(action.as_str()).cloned() };
                    let Some(key_code) = key_code else {
                        // Not learned yet: sweep this address until the AC reacts.
                        if !omacontrol_core::ac::NEC_LEARNABLE_KEYS.contains(&action.as_str()) {
                            return;
                        }
                        let known: Vec<u8> = d
                            .ac_keys
                            .values()
                            .filter_map(|c| omacontrol_core::ac::nec_parts(c))
                            .map(|(_, command)| command)
                            .collect();
                        drop(s);
                        ui.set_ac_learning(action.clone());
                        scan.start(&ui, &tx, nec_codes(omacontrol_core::ac::nec_learn_candidates(address, power, &known)));
                        return;
                    };
                    match omacontrol_core::ac::custom_frames(&key_code) {
                        Ok(frames) => frames,
                        Err(_) => return,
                    }
                }
                // A pasted Pronto code is one command (usually power); the other keys have nothing to send.
                None => {
                    if action.as_str() != "power" {
                        return;
                    }
                    let Ok(frames) = omacontrol_core::ac::custom_frames(&code) else { return };
                    frames
                }
            };
            apply_ac_key(&mut d.ac_state, &action, true);
            let d = d.clone();
            let _ = s.save();
            drop(s);
            show_ac(&ui, &d);
            let _ = tx.send(Job::Ac(frames));
            return;
        }
        let Some(protocol) = d.ac_protocol else {
            return;
        };
        let state = &mut d.ac_state;
        let Some(change) = apply_ac_key(state, &action, false) else { return };
        let frames = protocol.frames(state, change);
        let d = d.clone();
        let _ = s.save();
        drop(s);
        show_ac(&ui, &d);
        let _ = tx.send(Job::Ac(frames));
    });

    let database_browser = Arc::new(Mutex::new(IrDatabaseBrowser::default()));
    ui.set_ac_database_active(false);
    ui.set_ac_database_browse(false);
    ui.set_ac_database_loading(false);
    ui.set_ac_database_can_back(false);
    ui.set_ac_database_location("AC brands".into());
    ui.set_ac_database_query("".into());
    ui.set_ac_database_error("".into());
    ui.set_ac_database_copied("".into());
    ui.set_ac_database_copy_code("".into());
    ui.set_ac_database_copy_tick(0);
    ui.set_ac_database_items(ModelRc::default());
    let (browser, weak) = (database_browser.clone(), ui.as_weak());
    ui.on_ac_database_open(move || {
        let generation = {
            let mut state = browser.lock().unwrap();
            state.active = true;
            state.browse = false;
            state.loading = true;
            state.location = "AC brands".into();
            state.query.clear();
            state.error.clear();
            state.copied.clear();
            state.copy_code.clear();
            state.items.clear();
            state.history.clear();
            state.generation = state.generation.wrapping_add(1);
            state.refresh_visible();
            update_ir_database_ui(&weak, &state);
            state.generation
        };
        let browser = browser.clone();
        let weak = weak.clone();
        thread::spawn(move || {
            let result = omacontrol_core::ir_database::ac_brands()
                .map(|entries| entries.into_iter().map(IrDatabaseItem::Directory).collect())
                .map_err(|error| error.to_string());
            finish_ir_database_load(&weak, &browser, generation, result);
        });
    });
    let (browser, weak) = (database_browser.clone(), ui.as_weak());
    ui.on_ir_database_open(move || {
        let mut state = browser.lock().unwrap();
        state.active = true;
        state.browse = true;
        state.loading = false;
        state.location = "IR categories".into();
        state.query.clear();
        state.error.clear();
        state.copied.clear();
        state.copy_code.clear();
        state.items = omacontrol_core::ir_database::categories()
            .into_iter()
            .map(IrDatabaseItem::Directory)
            .collect();
        state.history.clear();
        state.generation = state.generation.wrapping_add(1);
        state.refresh_visible();
        update_ir_database_ui(&weak, &state);
    });
    let (browser, weak) = (database_browser.clone(), ui.as_weak());
    ui.on_ac_database_select(move |index| {
        let Ok(index) = usize::try_from(index) else { return };
        let item = {
            let state = browser.lock().unwrap();
            if !state.active || state.loading {
                return;
            }
            let Some(&actual_index) = state.visible.get(index) else { return };
            let Some(item) = state.items.get(actual_index) else { return };
            item.clone()
        };
        let (generation, request, signal) = {
            let mut state = browser.lock().unwrap();
            let browse = state.browse;
            match item {
                IrDatabaseItem::Directory(entry) => {
                    let old_location = std::mem::take(&mut state.location);
                    let old_items = std::mem::take(&mut state.items);
                    state.history.push((old_location, old_items));
                    state.location = entry.name.replace('_', " ");
                    state.query.clear();
                    state.error.clear();
                    state.copied.clear();
                    state.loading = true;
                    state.generation = state.generation.wrapping_add(1);
                    state.refresh_visible();
                    update_ir_database_ui(&weak, &state);
                    (state.generation, Some((true, entry)), None)
                }
                IrDatabaseItem::File(entry) => {
                    let old_location = std::mem::take(&mut state.location);
                    let old_items = std::mem::take(&mut state.items);
                    state.history.push((old_location, old_items));
                    state.location = entry.name.clone();
                    state.query.clear();
                    state.error.clear();
                    state.copied.clear();
                    state.loading = true;
                    state.generation = state.generation.wrapping_add(1);
                    state.refresh_visible();
                    update_ir_database_ui(&weak, &state);
                    (state.generation, Some((false, entry)), None)
                }
                IrDatabaseItem::Signal(signal) if browse => {
                    // The AV browser has no device profile yet: copy the playable code.
                    state.copy_code = signal.code.clone();
                    state.copied = signal.code.clone();
                    state.copy_tick = state.copy_tick.wrapping_add(1);
                    update_ir_database_ui(&weak, &state);
                    (state.generation, None, None)
                }
                IrDatabaseItem::Signal(signal) => {
                    state.active = false;
                    state.loading = false;
                    state.generation = state.generation.wrapping_add(1);
                    update_ir_database_ui(&weak, &state);
                    (state.generation, None, Some(signal.code))
                }
            }
        };
        if let Some(code) = signal {
            if let Some(ui) = weak.upgrade() {
                if ui.get_page() == 5 {
                    // An AC being set up (from the Add drawer): test the code; "It works"
                    // saves the AC with it, closing setup still forgets it.
                    ui.set_ac_database_active(false);
                    ui.set_ac_setup_code(code.clone().into());
                    ui.invoke_ac_code_changed(code.into());
                    ui.invoke_ac_setup("code".into());
                    return;
                }
                let key = ui.get_ac_import_key();
                ui.set_ac_database_active(false);
                ui.invoke_ac_import(key, code.into());
            }
            return;
        }
        let Some((is_directory, entry)) = request else { return };
        let browser = browser.clone();
        let weak = weak.clone();
        thread::spawn(move || {
            let result = if is_directory {
                match entry.path.split_once('/') {
                    Some((category, brand)) => omacontrol_core::ir_database::files(category, brand)
                        .map(|entries| entries.into_iter().map(IrDatabaseItem::File).collect()),
                    None => omacontrol_core::ir_database::brands(&entry.path)
                        .map(|entries| entries.into_iter().map(IrDatabaseItem::Directory).collect()),
                }
            } else {
                omacontrol_core::ir_database::signals(&entry.path)
                    .map(|signals| signals.into_iter().map(IrDatabaseItem::Signal).collect())
            }
            .map_err(|error| error.to_string());
            finish_ir_database_load(&weak, &browser, generation, result);
        });
    });
    let (browser, weak) = (database_browser.clone(), ui.as_weak());
    ui.on_ac_database_query_changed(move |query| {
        let mut state = browser.lock().unwrap();
        if !state.active {
            return;
        }
        state.query = query.to_string();
        state.refresh_visible();
        update_ir_database_ui(&weak, &state);
    });
    let (browser, weak) = (database_browser.clone(), ui.as_weak());
    ui.on_ac_database_back(move || {
        let mut state = browser.lock().unwrap();
        if !state.active || state.loading {
            return;
        }
        let Some((location, items)) = state.history.pop() else { return };
        state.location = location;
        state.items = items;
        state.query.clear();
        state.error.clear();
        state.refresh_visible();
        update_ir_database_ui(&weak, &state);
    });
    let (browser, weak) = (database_browser, ui.as_weak());
    ui.on_ac_database_close(move || {
        let mut state = browser.lock().unwrap();
        state.active = false;
        state.generation = state.generation.wrapping_add(1);
        update_ir_database_ui(&weak, &state);
    });

    // AC timers (protocols that carry one) and imported codes.
    let (tx, st, weak) = (jobs.clone(), store.clone(), ui.as_weak());
    ui.on_ac_set_timer(move |minutes| {
        let Some(ui) = weak.upgrade() else { return };
        let mut s = st.lock().unwrap();
        let Some(ip) = s.current.clone() else { return };
        let Some(d) = s.devices.iter_mut().find(|d| d.ip == ip && d.is_ac()) else { return };
        let Some(protocol) = d.ac_protocol.filter(|p| p.timer_spec().is_some()) else { return };
        let now = omacontrol_core::ac::now_unix();
        d.ac_state.settle_timer(now);
        d.ac_state.set_timer(minutes.clamp(0, i32::from(u16::MAX)) as u16, now);
        let frames = protocol.frames_at(&d.ac_state, AcChange::Timer, now);
        let d = d.clone();
        let _ = s.save();
        drop(s);
        show_ac(&ui, &d);
        let _ = tx.send(Job::Ac(frames));
    });
    let (st, weak) = (store.clone(), ui.as_weak());
    ui.on_ac_import(move |key, text| {
        let Some(ui) = weak.upgrade() else { return };
        let keys = match omacontrol_core::ir_import::ac_import(&text, &key) {
            Ok(keys) => keys,
            Err(e) => {
                ui.set_ac_import_error(e.to_string().into());
                return;
            }
        };
        let mut s = st.lock().unwrap();
        let Some(ip) = s.current.clone() else { return };
        let Some(d) = s.devices.iter_mut().find(|d| d.ip == ip && d.is_ac()) else { return };
        for (k, code) in keys {
            if k == "power" && d.ac_code.is_some() {
                // A per-key remote's power code is the device's own code.
                d.ac_code = Some(code);
            } else {
                d.ac_keys.insert(k, code);
            }
        }
        let d = d.clone();
        let _ = s.save();
        drop(s);
        ui.set_ac_import_error("".into());
        ui.set_ac_import_key("".into());
        show_ac(&ui, &d);
    });

    ui.global::<Feedback>().on_tap(haptic_tick);

    let tx = jobs.clone();
    ui.on_press(move |id| {
        if let Some(k) = Key::from_id(&id) {
            let _ = tx.send(Job::Press(k));
        }
    });
    let tx = jobs.clone();
    ui.on_long_press(move |id| {
        if let Some(k) = Key::from_id(&id) {
            let _ = tx.send(Job::LongPress(k));
        }
    });
    let tx = jobs.clone();
    ui.on_launch(move |label| {
        if let Some(a) = App::from_label(&label) {
            let _ = tx.send(Job::Launch(a));
        }
    });
    let tx = jobs.clone();
    ui.on_send_text(move |t| {
        let _ = tx.send(Job::Text(t.to_string()));
    });

    // Saved channels.
    let tx = jobs.clone();
    ui.on_tune(move |number| {
        let _ = tx.send(Job::Tune(number.to_string()));
    });
    let (st, weak) = (store.clone(), ui.as_weak());
    ui.on_save_channel(move |number, name| {
        let mut s = st.lock().unwrap();
        let Some(ip) = s.current.clone() else { return };
        let changed = s
            .devices
            .iter_mut()
            .find(|d| d.ip == ip)
            .is_some_and(|d| d.save_channel(&number, &name));
        if changed {
            let _ = s.save();
            if let Some(ui) = weak.upgrade() {
                ui.set_channels(channel_rows(&s));
            }
        }
    });
    let (st, weak) = (store.clone(), ui.as_weak());
    ui.on_remove_channel(move |number| {
        let mut s = st.lock().unwrap();
        let Some(ip) = s.current.clone() else { return };
        if s.devices
            .iter_mut()
            .find(|d| d.ip == ip)
            .is_some_and(|d| d.remove_channel(&number))
        {
            let _ = s.save();
            if let Some(ui) = weak.upgrade() {
                ui.set_channels(channel_rows(&s));
            }
        }
    });

    // Android TV pairing.
    let tx = jobs.clone();
    ui.on_pair(move |code| {
        let _ = tx.send(Job::Pair(code.to_string()));
    });
    let tx = jobs.clone();
    ui.on_cancel_pair(move || {
        let _ = tx.send(Job::CancelPair);
    });
    let tx = jobs.clone();
    let cancel = host_discovery_cancel.clone();
    ui.on_host_discover(move || {
        cancel.store(false, Ordering::Relaxed);
        let _ = tx.send(Job::HostDiscover);
    });
    let cancel = host_discovery_cancel.clone();
    ui.on_host_discover_cancel(move || {
        cancel.store(true, Ordering::Relaxed);
    });
    let tx = jobs.clone();
    ui.on_host_select(move |index| {
        let _ = tx.send(Job::HostSelect(index));
    });

    // The paired host's desktop.
    let tx = jobs.clone();
    ui.on_host_desktop_open(move || {
        let _ = tx.send(Job::HostDesktop(DesktopJob::Open));
    });
    let tx = jobs.clone();
    ui.on_host_desktop_close(move || {
        let _ = tx.send(Job::HostDesktop(DesktopJob::Close));
    });
    let tx = jobs.clone();
    ui.on_host_pointer_move(move |dx, dy| {
        let _ = tx.send(Job::HostDesktop(DesktopJob::PointerMove(
            dx.round() as i32,
            dy.round() as i32,
        )));
    });
    let tx = jobs.clone();
    ui.on_host_pointer_down(move || {
        let _ = tx.send(Job::HostDesktop(DesktopJob::PointerDown));
    });
    let tx = jobs.clone();
    ui.on_host_pointer_up(move |dragged| {
        let _ = tx.send(Job::HostDesktop(DesktopJob::PointerUp(dragged)));
    });
    let tx = jobs.clone();
    ui.on_host_scroll(move |dx, dy| {
        let _ = tx.send(Job::HostDesktop(DesktopJob::PointerScroll(dx, dy)));
    });
    let tx = jobs.clone();
    ui.on_host_audio_toggled(move |on| {
        let _ = tx.send(Job::HostDesktop(DesktopJob::Audio(on)));
    });
    let tx = jobs.clone();
    ui.on_host_mic_toggled(move |on| {
        let _ = tx.send(Job::HostDesktop(DesktopJob::Mic(on)));
    });
    #[cfg(target_os = "android")]
    let weak = ui.as_weak();
    ui.on_host_air_mouse_toggled(move |on| {
        #[cfg(target_os = "android")]
        if on {
            if let Err(error) = android_sensors::start() {
                if let Some(ui) = weak.upgrade() {
                    ui.set_host_air_mouse(false);
                    ui.set_host_status_detail(error.into());
                }
            } else {
                // Fresh start: no rotation from before the sensors ran may move the pointer.
                let mut air = AIR_MOUSE.lock().unwrap();
                *air = (0.0, 0.0, None);
                AIR_MOUSE_ON.store(true, Ordering::Relaxed);
            }
        }
        #[cfg(target_os = "android")]
        if !on {
            AIR_MOUSE_ON.store(false, Ordering::Relaxed);
            android_sensors::stop();
            let mut air = AIR_MOUSE.lock().unwrap();
            *air = (0.0, 0.0, None);
        }
        #[cfg(not(target_os = "android"))]
        let _ = on;
    });
    // Fullscreen on the desktop page. The bars follow the page's immersive state (the
    // fullscreen button, or the phone turned sideways); the button also lifts the
    // upright lock that leaving fullscreen sideways sets (Android only).
    ui.on_host_fullscreen_toggled(move |on| {
        #[cfg(target_os = "android")]
        if on {
            android_ui::set_rotation(android_ui::Rotation::Auto);
        }
        #[cfg(not(target_os = "android"))]
        let _ = on;
    });
    // The rotate button: landscape whatever the rotation lock says (the activity asks
    // for SENSOR_LANDSCAPE), and back upright when tapped again or left.
    ui.on_host_landscape_toggled(move |on| {
        #[cfg(target_os = "android")]
        android_ui::set_rotation(if on {
            android_ui::Rotation::Landscape
        } else {
            android_ui::Rotation::Dismissed
        });
        #[cfg(not(target_os = "android"))]
        let _ = on;
    });
    ui.on_host_immersive_changed(move |on| {
        #[cfg(target_os = "android")]
        android_ui::set_immersive(on);
        #[cfg(not(target_os = "android"))]
        let _ = on;
    });
    // Leaving fullscreen while sideways: stay upright until fullscreen is asked for
    // again, so the page doesn't drop straight back into it.
    ui.on_host_rotation_lock(move || {
        #[cfg(target_os = "android")]
        android_ui::set_rotation(android_ui::Rotation::Dismissed);
    });
    // The prompt bar's line count: explicit line breaks plus the mono font's wraps,
    // capped at the bar's four-line maximum.
    ui.on_host_count_lines(|text, width| {
        let per_line = ((width / 9.0).floor() as usize).max(8);
        let mut lines = 1usize;
        let mut column = 0usize;
        for ch in text.chars() {
            if ch == '\n' {
                lines += 1;
                column = 0;
            } else {
                column += 1;
                if column >= per_line {
                    lines += 1;
                    column = 0;
                }
            }
        }
        lines.min(4) as i32
    });
    let tx = jobs.clone();
    ui.on_host_send_text(move |text| {
        let _ = tx.send(Job::HostDesktop(DesktopJob::SendText(text.to_string())));
    });
    let tx = jobs.clone();
    ui.on_host_set_brightness(move |percent| {
        let _ = tx.send(Job::HostDesktop(DesktopJob::SetBrightness(
            percent.round() as i32,
        )));
    });
    let tx = jobs.clone();
    ui.on_host_focus_monitor(move |index| {
        let _ = tx.send(Job::HostDesktop(DesktopJob::FocusMonitor(index)));
    });

    #[cfg(target_os = "linux")]
    {
        let weak = ui.as_weak();
        ui.on_grant_network_access(move || grant_network_access(weak.clone()));
    }
    #[cfg(not(target_os = "linux"))]
    ui.on_grant_network_access(|| {});

    #[cfg(target_os = "linux")]
    let _host_phones_timer = wire_host_phones(&ui, host_server.as_ref().map(HostServer::controller));

    #[cfg(target_os = "linux")]
    let _host_approval_timer = if host_server.is_some() {
        let pending = Rc::new(RefCell::new(None::<PendingHostApproval>));
        // The prompt is a window of its own on top of everything else: a request that arrives
        // while OmaControl sits behind other windows still shows up where the user is looking.
        let prompt: Rc<RefCell<Option<PairRequestWindow>>> = Rc::new(RefCell::new(None));
        let answer = Rc::new(Cell::new(None::<bool>));

        let (pending_for_timer, prompt_for_timer) = (pending.clone(), prompt.clone());
        let answers = answer.clone();
        let approvals = host_approval_rx;
        let approval_timer = slint::Timer::default();
        approval_timer.start(
            slint::TimerMode::Repeated,
            Duration::from_millis(100),
            move || {
                if let Some(approved) = answers.take() {
                    if let Some(request) = pending_for_timer.borrow_mut().take() {
                        let _ = request.response.send(approved);
                    }
                    if let Some(window) = prompt_for_timer.borrow_mut().take() {
                        let _ = window.hide();
                    }
                }
                let expired = pending_for_timer
                    .borrow()
                    .as_ref()
                    .is_some_and(|request| request.deadline <= Instant::now());
                if expired {
                    if let Some(request) = pending_for_timer.borrow_mut().take() {
                        let _ = request.response.send(false);
                    }
                    if let Some(window) = prompt_for_timer.borrow_mut().take() {
                        let _ = window.hide();
                    }
                }

                if pending_for_timer.borrow().is_some() {
                    return;
                }
                match approvals.try_recv() {
                    Ok(request) => {
                        let Some(window) = ask_pair_request(&answers, &request.device_name) else {
                            let _ = request.response.send(false);
                            return;
                        };
                        *prompt_for_timer.borrow_mut() = Some(window);
                        *pending_for_timer.borrow_mut() = Some(PendingHostApproval {
                            response: request.response,
                            deadline: Instant::now() + Duration::from_secs(60),
                        });
                    }
                    Err(mpsc::TryRecvError::Empty) => {}
                    Err(mpsc::TryRecvError::Disconnected) => {}
                }
            },
        );
        Some(approval_timer)
    } else {
        None
    };

    // Settings.
    ui.on_open_url(|url| open_url(&url));
    let (tx, weak) = (jobs.clone(), ui.as_weak());
    ui.on_send_feedback(move || {
        let Some(ui) = weak.upgrade() else { return };
        let form = FeedbackForm {
            kind: FeedbackKind::from_label(&ui.get_fb_kind()),
            email: ui.get_fb_email().to_string(),
            title: ui.get_fb_title().to_string(),
            message: ui.get_fb_message().to_string(),
            version: version_line(),
        };
        if let Err(why) = form.validate() {
            let code = match why {
                "that email doesn't look right" => "email-invalid",
                "add a title" => "title-required",
                "write a few more words" => "message-short",
                _ => "invalid",
            };
            ui.set_fb_status_code(code.into());
            ui.set_fb_status_detail("".into());
            return;
        }
        ui.set_fb_sending(true);
        ui.set_fb_status_code("sending".into());
        ui.set_fb_status_detail("".into());
        let _ = tx.send(Job::Feedback(form));
    });

    let (st, weak) = (store.clone(), ui.as_weak());
    ui.on_pick_theme(move |name| {
        let theme = match selected_theme(&name) {
            Ok(theme) => theme,
            Err(error) => {
                log::warn!("could not select theme {name}: {error}");
                return;
            }
        };
        if let Some(ui) = weak.upgrade() {
            apply_theme(&ui, &theme);
        }
        let mut s = st.lock().unwrap();
        s.theme = Some(name.to_string());
        let _ = s.save();
    });

    let (st, weak) = (store.clone(), ui.as_weak());
    ui.on_pick_language(move |name| {
        if !valid_language(&name) {
            log::warn!("ignoring unsupported language selection: {name}");
            return;
        }
        select_translation(&name);
        let mut s = st.lock().unwrap();
        s.language = (name != "system").then(|| name.to_string());
        if let Err(error) = s.save() {
            log::warn!("could not save language preference: {error}");
        }
        if let Some(ui) = weak.upgrade() {
            ui.set_language(name);
        }
    });

    // Settings › Updates, the update prompt and the check every minute.
    let _update_timer = updates::wire(&ui, store.clone(), data_dir.clone());

    #[cfg(target_os = "linux")]
    let _omarchy_theme_timer = live_theme
        .as_ref()
        .map(|(_, source)| watch_omarchy_theme(ui.as_weak(), store.clone(), source.clone()));

    let ip_address_weak = ui.as_weak();
    let ip_address_timer = slint::Timer::default();
    ip_address_timer.start(
        slint::TimerMode::Repeated,
        Duration::from_secs(5),
        move || {
            let address = local_ip_address().unwrap_or_default();
            if let Some(ui) = ip_address_weak.upgrade() {
                if ui.get_ip_address() != address {
                    ui.set_ip_address(address.into());
                }
            }
        },
    );
    let _ip_address_timer = ip_address_timer;

    ui.run().expect("the event loop runs");
    #[cfg(target_os = "linux")]
    if let Some(server) = host_server {
        server.stop();
    }
}

/// Pairs with a laptop (or reuses its pairing) and checks the session answers. Runs on
/// its own thread: approving on the laptop can take a while.
fn pair_and_check(weak: &slint::Weak<AppWindow>, store: &Arc<Mutex<Store>>, host: HostAnnouncement) {
    let store = store.clone();
    let weak = weak.clone();
    let identity = match host_identity(&store) {
        Ok(identity) => identity,
        Err(error) => {
            update_host_status(&weak, "error", &error.to_string());
            return;
        }
    };
    let existing = store
        .lock()
        .unwrap()
        .paired_host
        .clone()
        // A laptop typed in by address has no id yet: its address finds its pairing.
        .filter(|pairing| {
            pairing.accepted.host_id == host.id
                || (host.id.is_empty() && pairing.announcement.host == host.host)
        });
    if existing.is_some() {
        update_host_status(&weak, "paired", "Connecting to the paired host.");
    } else {
        update_host_status(&weak, "pairing", "Approve this phone on the host.");
    }
    let pairing = match existing {
        Some(mut pairing) => {
            if host.id.is_empty() {
                pairing.announcement.host = host.host.clone();
                pairing.announcement.port = host.port;
                pairing.announcement.session_port = host.session_port;
            } else {
                pairing.announcement = host.clone();
            }
            let mut s = store.lock().unwrap();
            s.paired_host = Some(pairing.clone());
            if let Err(error) = s.save() {
                update_host_status(&weak, "error", &error.to_string());
                return;
            }
            pairing
        }
        None => match pair_host(&host, "OmaControl Phone", &identity) {
            Ok(accepted) => {
                let mut announcement = host.clone();
                if announcement.id.is_empty() {
                    announcement.id = accepted.host_id.clone();
                    announcement.name = accepted.host_name.clone();
                }
                let pairing = PairedHost {
                    announcement,
                    accepted,
                };
                let mut s = store.lock().unwrap();
                s.paired_host = Some(pairing.clone());
                if let Err(error) = s.save() {
                    update_host_status(&weak, "error", &error.to_string());
                    return;
                }
                pairing
            }
            Err(error) => {
                update_host_status(&weak, "error", &error.to_string());
                return;
            }
        },
    };
    let connected = match open_host_session(
        &pairing.announcement,
        &identity,
        &pairing.accepted.host_cert_pem,
        &identity.id,
    ) {
        Ok(mut session) => match session.ping() {
            Ok(()) => session.close(),
            Err(error) => Err(error),
        },
        Err(error) => Err(error),
    };
    match connected {
        Ok(()) => update_host_status(
            &weak,
            "connected",
            &pairing.accepted.host_name,
        ),
        Err(error) if host_refused(&error) => forget_paired_host(&weak, &store),
        Err(error) => update_host_status(
            &weak,
            "paired",
            &format!("{} · {}", pairing.accepted.host_name, error),
        ),
    }
}

/// Guesses the brand of a TV added by IP from the ports it answers on.
fn probe_brand(ip: &str) -> Brand {
    use std::net::{SocketAddr, TcpStream};
    let open = |port: u16| {
        format!("{ip}:{port}")
            .parse::<SocketAddr>()
            .map(|a| TcpStream::connect_timeout(&a, Duration::from_millis(600)).is_ok())
            .unwrap_or(false)
    };
    if open(8060) {
        Brand::Roku
    } else if open(8002) {
        Brand::Samsung
    } else if open(3001) || open(3000) {
        Brand::Lg
    } else if open(6466) {
        Brand::AndroidTv
    } else if open(4352) {
        Brand::PjLink
    } else if open(1400) {
        Brand::Sonos
    } else {
        Brand::Unknown
    }
}

/// The worker thread: owns the connection to the current TV.
fn spawn_worker(
    weak: slint::Weak<AppWindow>,
    store: Arc<Mutex<Store>>,
    ir: Option<Arc<dyn IrTransmitter>>,
    host_discovery_cancel: Arc<AtomicBool>,
) -> Sender<Job> {
    let (tx, rx) = mpsc::channel::<Job>();
    let status = |weak: &slint::Weak<AppWindow>, state: TvStatus, online: bool| {
        update_tv_status(weak, state, online)
    };
    thread::spawn(move || {
        let mut remote: Option<Box<dyn Remote>> = None;
        // The paired host's desktop session, on its own thread; `None` when not open.
        let mut desktop: Option<Sender<DesktopJob>> = None;
        let mut label = String::new();
        #[cfg(target_os = "android")]
        let mut voice_ready = false;
        #[cfg(target_os = "android")]
        let mut voice_error = false;
        // An Android TV showing its pairing code, waiting for the user to type it.
        let mut pending: Option<(Device, Pairing)> = None;
        for job in rx {
            match job {
                Job::HostDiscover => {
                    let keep_status = store.lock().unwrap().paired_host.is_some();
                    if !keep_status {
                        update_host_status(&weak, "discovering", "Looking for an OmaControl host…");
                    }
                    let weak = weak.clone();
                    let cancel = host_discovery_cancel.clone();
                    thread::spawn(move || {
                        let hosts =
                            match discover_omacontrol_hosts(
                                Duration::from_secs(60),
                                &cancel,
                                local_ip_address().as_deref(),
                            ) {
                            Ok(hosts) => hosts,
                            Err(error) => {
                                DISCOVERED_HOSTS.lock().unwrap().clear();
                                let _ = weak.upgrade_in_event_loop(|ui| {
                                    ui.set_hosts(ModelRc::default());
                                    refresh_laptop_rows(&ui, &ui.get_host_status_code());
                                });
                                if !keep_status {
                                    update_host_status(&weak, "error", &error.to_string());
                                }
                                return;
                            }
                        };
                        *DISCOVERED_HOSTS.lock().unwrap() = hosts;
                        let host_rows = DISCOVERED_HOSTS
                            .lock()
                            .unwrap()
                            .iter()
                            .map(|host| format!("{} ({})", host.name, host.host).into())
                            .collect::<Vec<SharedString>>();
                        let has_hosts = !host_rows.is_empty();
                        let cancelled = cancel.load(Ordering::Relaxed);
                        let _ = weak.upgrade_in_event_loop(move |ui| {
                            ui.set_hosts(ModelRc::from(Rc::new(VecModel::from(host_rows))));
                            refresh_laptop_rows(&ui, &ui.get_host_status_code());
                        });
                        if keep_status {
                            return;
                        }
                        if !has_hosts && cancelled {
                            update_host_status(&weak, "unpaired", "");
                        } else if !has_hosts {
                            update_host_status(&weak, "error", "No OmaControl host found on this network.");
                        } else {
                            update_host_status(&weak, "unpaired", "Select a host to pair.");
                        }
                    });
                }
                Job::HostSelect(index) => {
                    let Ok(index) = usize::try_from(index) else {
                        update_host_status(&weak, "error", "Invalid host selection.");
                        continue;
                    };
                    let Some(host) = DISCOVERED_HOSTS.lock().unwrap().get(index).cloned() else {
                        update_host_status(
                            &weak,
                            "error",
                            "That host is no longer available. Discover again.",
                        );
                        continue;
                    };
                    let (weak, store) = (weak.clone(), store.clone());
                    thread::spawn(move || pair_and_check(&weak, &store, host));
                }
                // A laptop the Add drawer found nearby, or typed in by address.
                Job::HostPair(host) => {
                    let (weak, store) = (weak.clone(), store.clone());
                    thread::spawn(move || pair_and_check(&weak, &store, host));
                }
                Job::HostAddress(address, port) => {
                    let (weak, store) = (weak.clone(), store.clone());
                    thread::spawn(move || {
                        update_host_status(&weak, "discovering", "Reaching the laptop…");
                        match omacontrol_core::probe::resolve(&address) {
                            Ok(ip) => {
                                let host = omacontrol_core::probe::host_announcement(&ip.to_string(), port);
                                pair_and_check(&weak, &store, host);
                            }
                            Err(error) => update_host_status(&weak, "error", &error.to_string()),
                        }
                    });
                }
                Job::HostDesktop(DesktopJob::Open) => {
                    // DESKTOP_JOBS is cleared when the session thread exits, so it is
                    // Some only while a session is actually alive.
                    if DESKTOP_JOBS.lock().unwrap().is_some() {
                        omacontrol_gestures::set_enabled(true);
                        let _ = weak.upgrade_in_event_loop(|ui| ui.set_page(7));
                        // Back on the desktop page: it turns with the phone again.
                        #[cfg(target_os = "android")]
                        android_ui::set_rotation(android_ui::Rotation::Auto);
                        continue;
                    }
                    if let Err(error) = host_identity(&store) {
                        update_host_status(&weak, "error", &error.to_string());
                        continue;
                    }
                    let (sender, jobs) = mpsc::channel::<DesktopJob>();
                    *DESKTOP_JOBS.lock().unwrap() = Some(sender.clone());
                    let weak = weak.clone();
                    let store = store.clone();
                    thread::spawn(move || run_desktop_session(weak, store, jobs));
                    omacontrol_gestures::set_enabled(true);
                    desktop = Some(sender);
                }
                // Dropping the sender ends the session thread, which closes the session.
                Job::HostDesktop(DesktopJob::Close) => {
                    *DESKTOP_JOBS.lock().unwrap() = None;
                    desktop = None;
                    // The two-finger gestures mean nothing without the desktop page.
                    omacontrol_gestures::set_enabled(false);
                    // The page must leave even when no session thread is alive to hear
                    // the Close, and the air mouse never outlives the desktop page.
                    #[cfg(target_os = "android")]
                    {
                        AIR_MOUSE_ON.store(false, Ordering::Relaxed);
                        android_sensors::stop();
                        *AIR_MOUSE.lock().unwrap() = (0.0, 0.0, None);
                        android_ui::reset();
                    }
                    let _ = weak.upgrade_in_event_loop(|ui| {
                        ui.set_host_air_mouse(false);
                        ui.set_host_fullscreen(false);
                        ui.set_host_landscape(false);
                        ui.set_page(0);
                    });
                }
                Job::HostDesktop(job) => {
                    if let Some(sender) = desktop.as_ref() {
                        let _ = sender.send(job);
                    }
                }
                Job::Scan => {
                    let _ = weak.upgrade_in_event_loop(|ui| ui.set_scanning(true));
                    // Laptops answer on their own mDNS service: asked at the same time.
                    let hosts = thread::spawn(|| add::discover_nearby_hosts(Duration::from_secs(3)));
                    let found = discover(Duration::from_secs(3)).unwrap_or_default();
                    let hosts = hosts.join().unwrap_or_default();
                    add::publish_nearby(&weak, hosts, found.clone());
                    let mut s = store.lock().unwrap();
                    for d in found {
                        s.upsert(d);
                    }
                    let _ = s.save();
                    let snapshot = s.clone();
                    drop(s);
                    let _ = weak.upgrade_in_event_loop(move |ui| {
                        ui.set_devices(rows(&snapshot, ui.get_archived_view()));
                        ui.set_scanning(false);
                    });
                }
                Job::Connect(device) => {
                    pending = None;
                    let (r, l) = connect_device(&weak, &store, &ir, &device, &status, &mut pending);
                    remote = r;
                    label = l;
                }
                Job::Pair(code) => {
                    let Some((device, pairing)) = pending.take() else {
                        continue;
                    };
                    // A typo is caught before anything is sent, and the TV keeps its code up.
                    if let Err(e) = pairing.check(&code) {
                        status(&weak, TvStatus::Error(e.to_string()), false);
                        pending = Some((device, pairing));
                        continue;
                    }
                    status(&weak, TvStatus::Pairing, false);
                    match pairing.finish(&code) {
                        Ok(()) => {
                            let mut paired = device.clone();
                            paired.token = Some("paired".into());
                            {
                                let mut s = store.lock().unwrap();
                                s.upsert(paired.clone());
                                let _ = s.save();
                            }
                            let _ = weak.upgrade_in_event_loop(|ui| ui.set_pairing(false));
                            let (r, l) =
                                connect_device(&weak, &store, &ir, &paired, &status, &mut pending);
                            remote = r;
                            label = l;
                        }
                        Err(e) => {
                            let _ = weak.upgrade_in_event_loop(|ui| ui.set_pairing(false));
                            status(&weak, TvStatus::PairError(e.to_string()), false);
                        }
                    }
                }
                Job::CancelPair => {
                    pending = None;
                    let _ = weak.upgrade_in_event_loop(|ui| ui.set_pairing(false));
                    status(&weak, TvStatus::NotPaired, false);
                }
                #[cfg(target_os = "android")]
                Job::VoiceStart => {
                    voice_error = false;
                    let result = remote
                        .as_mut()
                        .ok_or_else(|| omacontrol_core::Error::Protocol("pick a TV first".into()))
                        .and_then(|remote| remote.voice_start());
                    match result {
                        Ok(()) => {
                            voice_ready = true;
                            voice_report(&weak, VoiceSource::Stream, "active", String::new(), true);
                        }
                        Err(omacontrol_core::Error::Unsupported(what))
                            if what == omacontrol_core::tv::VOICE_ON_PHONE =>
                        {
                            // The TV won't take the phone's audio: listen on the phone instead.
                            voice_error = true;
                            let _ = weak.upgrade_in_event_loop(|ui| voice::fallback(&ui));
                        }
                        Err(error) => {
                            voice_error = true;
                            voice_report(&weak, VoiceSource::Stream, "error", error.to_string(), false);
                        }
                    }
                }
                #[cfg(target_os = "android")]
                Job::VoiceAudio(samples) => {
                    if voice_ready {
                        if let Some(remote) = remote.as_mut() {
                            if let Err(error) = remote.voice_audio(&samples) {
                                voice_ready = false;
                                voice_error = true;
                                voice_report(&weak, VoiceSource::Stream, "error", error.to_string(), false);
                            }
                        }
                    }
                }
                #[cfg(target_os = "android")]
                Job::VoiceStop => {
                    let mut sent = false;
                    if voice_ready {
                        if let Some(remote) = remote.as_mut() {
                            match remote.voice_stop() {
                                Ok(()) => sent = true,
                                Err(error) => {
                                    voice_error = true;
                                    voice_report(&weak, VoiceSource::Stream, "error", error.to_string(), false);
                                }
                            }
                        }
                    }
                    voice_ready = false;
                    if sent {
                        voice_report(&weak, VoiceSource::Stream, "sent", String::new(), false);
                    } else if !voice_error {
                        voice_report(&weak, VoiceSource::Stream, "", String::new(), false);
                    }
                }
                #[cfg(target_os = "android")]
                Job::VoiceError(error) => {
                    voice_error = true;
                    voice_report(&weak, VoiceSource::Stream, "error", error, false);
                }
                Job::VoiceText(text) => {
                    let result = remote
                        .as_mut()
                        .ok_or_else(|| "pick a TV first".to_string())
                        .and_then(|r| r.search_text(&text).map_err(|e| e.to_string()));
                    match result {
                        Ok(()) => voice_report(&weak, VoiceSource::Phone, "sent", text, false),
                        Err(error) => voice_report(&weak, VoiceSource::Phone, "error", error, false),
                    }
                }
                Job::Tune(number) => {
                    let Some(r) = remote.as_mut() else {
                        status(&weak, TvStatus::PickTv, false);
                        continue;
                    };
                    let mut result = Ok(());
                    for c in number.chars() {
                        let key = if c == '-' {
                            Key::Dash
                        } else if let Some(d) = c.to_digit(10) {
                            Key::Digit(d as u8)
                        } else {
                            continue;
                        };
                        result = r.press(key);
                        if result.is_err() {
                            break;
                        }
                        // TVs and set-top boxes drop digits sent back to back (4002 showed up as 402 or 42
                        // on a Freebox), so give each one a beat, like a thumb on a remote would.
                        thread::sleep(Duration::from_millis(TUNE_DIGIT_GAP_MS));
                    }
                    report(&weak, &label, result, &status);
                }
                Job::Feedback(form) => {
                    let result = form.send();
                    let _ = weak.upgrade_in_event_loop(move |ui| {
                        ui.set_fb_sending(false);
                        match result {
                            Ok(()) => {
                                ui.set_fb_status_code("sent".into());
                                ui.set_fb_status_detail("".into());
                                ui.set_fb_title("".into());
                                ui.set_fb_message("".into());
                            }
                            Err(e) => {
                                ui.set_fb_status_code("failed".into());
                                ui.set_fb_status_detail(e.to_string().into());
                            }
                        }
                    });
                }
                Job::Probe(ip, known, password) => {
                    // A TV or soundbar added by hand: try the brands one by one, Roku first (it needs no pairing).
                    let brand = known.unwrap_or_else(|| probe_brand(&ip));
                    let name = match brand {
                        Brand::Sonos => format!("Sonos {ip}"),
                        Brand::MusicCast => format!("MusicCast {ip}"),
                        _ => format!("TV {ip}"),
                    };
                    let shown = name.clone();
                    status(&weak, TvStatus::Looking, false);
                    let _ = weak.upgrade_in_event_loop(move |ui| {
                        ui.set_current_is_ac(false);
                        ui.set_tv_name(shown.into());
                        ui.set_online(false);
                        ui.set_page(1);
                    });
                    let mut device = Device::new(&name, "", brand, &ip);
                    if brand == Brand::PjLink {
                        device.token = password;
                    }
                    {
                        let mut s = store.lock().unwrap();
                        s.upsert(device.clone());
                        let _ = s.save();
                        let snapshot = s.clone();
                        drop(s);
                        let _ = weak.upgrade_in_event_loop(move |ui| {
                            ui.set_devices(rows(&snapshot, ui.get_archived_view()))
                        });
                    }
                    let (r, l) = connect_device(&weak, &store, &ir, &device, &status, &mut pending);
                    remote = r;
                    label = l;
                }
                Job::Ac(frames) => {
                    let result = match &ir {
                        None => Err("this phone has no IR blaster".to_string()),
                        Some(ir) => frames.iter().enumerate().try_for_each(|(i, f)| {
                            if i > 0 {
                                thread::sleep(Duration::from_millis(80));
                            }
                            ir.transmit(f).map_err(|e| e.to_string())
                        }),
                    };
                    if let Err(e) = result {
                        let _ = weak.upgrade_in_event_loop(move |ui| {
                            ui.set_ac_status(e.into());
                            ui.set_ac_status_error(true);
                        });
                    }
                }
                Job::AcScan {
                    candidates,
                    cancel,
                    dismissed,
                } => {
                    let mut sent = 0usize;
                    let mut failure = None;
                    match &ir {
                        None => failure = Some("this phone has no IR blaster".to_string()),
                        Some(ir) if !ir.has_emitter() => {
                            failure = Some("this phone has no IR blaster".to_string())
                        }
                        Some(ir) => {
                            'codes: for code in candidates.iter() {
                                if cancel.load(Ordering::Relaxed) {
                                    break;
                                }
                                for frame in code_frames(code) {
                                    if let Err(e) = ir.transmit(&frame) {
                                        failure = Some(e.to_string());
                                        break 'codes;
                                    }
                                }
                                sent += 1;
                                let code = code.clone();
                                let count = sent as i32;
                                let _ = weak.upgrade_in_event_loop(move |ui| {
                                    ui.set_ac_scan_count(count);
                                    ui.set_ac_scan_code(code.into());
                                });
                                if sent < candidates.len() {
                                    thread::sleep(Duration::from_millis(NEC_SCAN_STEP_GAP_MS));
                                }
                            }
                        }
                    }
                    let stopped = failure.is_none() && cancel.load(Ordering::Relaxed);
                    let result = failure.unwrap_or_default();
                    let completion_dismissed = dismissed.clone();
                    let _ = weak.upgrade_in_event_loop(move |ui| {
                        if completion_dismissed.load(Ordering::Relaxed) {
                            return;
                        }
                        ui.set_ac_scan_active(false);
                        ui.set_ac_scan_finished(true);
                        ui.set_ac_scan_cancelled(stopped);
                        ui.set_ac_scan_result(result.into());
                    });
                }
                Job::Press(_) | Job::LongPress(_) | Job::Text(_) | Job::Launch(_)
                    if remote.is_none() =>
                {
                    status(&weak, TvStatus::PickTv, false);
                }
                Job::Press(k) => report(&weak, &label, remote.as_mut().unwrap().press(k), &status),
                Job::LongPress(k) => report(
                    &weak,
                    &label,
                    remote.as_mut().unwrap().long_press(k),
                    &status,
                ),
                Job::Text(t) => report(
                    &weak,
                    &label,
                    remote.as_mut().unwrap().type_text(&t),
                    &status,
                ),
                Job::Launch(a) => {
                    report(&weak, &label, remote.as_mut().unwrap().launch(a), &status)
                }
            }
        }
    });
    tx
}

/// Connects to a device, saves its pairing token and refreshes the list and the header.
fn connect_device(
    weak: &slint::Weak<AppWindow>,
    store: &Arc<Mutex<Store>>,
    ir: &Option<Arc<dyn IrTransmitter>>,
    device: &Device,
    status: &impl Fn(&slint::Weak<AppWindow>, TvStatus, bool),
    pending: &mut Option<(Device, Pairing)>,
) -> (Option<Box<dyn Remote>>, String) {
    let label = if device.transport == Transport::Infrared {
        format!("{} · IR", device.brand.label())
    } else {
        device.brand.label().to_string()
    };
    status(weak, TvStatus::Connecting(label.clone()), false);
    if device.transport == Transport::Network
        && matches!(device.brand, Brand::Samsung | Brand::Lg)
        && device.token.is_none()
    {
        status(weak, TvStatus::Approval, false);
    }
    let android_tv = device.transport == Transport::Network && device.brand == Brand::AndroidTv;
    let connected = if android_tv {
        match android_identity(store) {
            Ok(id) => match connect_android_tv(&device.ip, &id) {
                Err(Error::NotPaired) => {
                    // The TV doesn't know our certificate: ask it for a code.
                    status(weak, TvStatus::AskingCode, false);
                    match Pairing::start(&device.ip, &id, "OmaControl") {
                        Ok(p) => {
                            *pending = Some((device.clone(), p));
                            let _ = weak.upgrade_in_event_loop(|ui| ui.set_pairing(true));
                            status(weak, TvStatus::TypeCode, false);
                            return (None, label);
                        }
                        Err(e) => Err(e),
                    }
                }
                other => other,
            },
            Err(e) => Err(e),
        }
    } else {
        connect(device, ir.clone())
    };
    match connected {
        Ok(r) => {
            let voice_supported = cfg!(target_os = "android") && r.supports_voice();
            let voice_streams = r.voice_streams();
            let mut s = store.lock().unwrap();
            let mut d = device.clone();
            d.token = r.token().or(d.token);
            if d.name == format!("TV {}", d.ip) || d.name == format!("Sonos {}", d.ip) || d.name == format!("MusicCast {}", d.ip) {
                if let Some(name) = r.device_name() {
                    d.name = name;
                }
            }
            if d.model.is_empty() {
                if let Some(model) = r.device_model() {
                    d.model = model;
                }
            }
            s.upsert(d);
            s.current = Some(device.ip.clone());
            let _ = s.save();
            let snapshot = s.clone();
            drop(s);
            let _ = weak.upgrade_in_event_loop(move |ui| {
                ui.set_devices(rows(&snapshot, ui.get_archived_view()));
                ui.set_channels(channel_rows(&snapshot));
                ui.set_voice_supported(voice_supported);
                ui.set_voice_streams(voice_streams);
                voice::connected();
            });
            status(weak, TvStatus::Connected(label.clone()), true);
            let ir_mode = device.transport == Transport::Infrared;
            let _ = weak.upgrade_in_event_loop(move |ui| ui.global::<Feedback>().set_ir(ir_mode));
            (Some(r), label)
        }
        Err(e) => {
            let _ = weak.upgrade_in_event_loop(|ui| ui.global::<Feedback>().set_ir(false));
            status(weak, TvStatus::Error(e.to_string()), false);
            (None, label)
        }
    }
}

/// Our Android TV certificate: made once (on the first pairing), then kept in the store.
fn android_identity(store: &Arc<Mutex<Store>>) -> omacontrol_core::Result<Identity> {
    if let Some(id) = store.lock().unwrap().android_tv_identity.clone() {
        return Ok(id);
    }
    let id = Identity::generate()?;
    let mut s = store.lock().unwrap();
    s.android_tv_identity = Some(id.clone());
    let _ = s.save();
    Ok(id)
}

fn host_identity(store: &Arc<Mutex<Store>>) -> omacontrol_core::Result<HostIdentity> {
    if let Some(id) = store.lock().unwrap().host_identity.clone() {
        return Ok(id);
    }
    let id = HostIdentity::generate("OmaControl Phone")?;
    let mut s = store.lock().unwrap();
    s.host_identity = Some(id.clone());
    s.save()?;
    Ok(id)
}

/// The paired host's desktop session, on its own thread: opens the session, answers the
/// controls the desktop page sends, and closes it when the job channel goes away.
/// The desktop page's trackpad state, kept on the session thread. `std::time::Instant`
/// spelled out because this file's `use` of it is Linux-only.
#[derive(Default)]
struct PadGestures {
    down_at: Option<std::time::Instant>,
    moved: bool,
    last_tap: Option<std::time::Instant>,
    dragging: bool,
    /// A two-finger gesture is running: the pad's own clicks and drags are swallowed.
    multitouch: bool,
    /// A short grace after a multi-finger gesture ends, so Slint's synthetic
    /// release and press of the remaining finger never clicks.
    swallow_until: Option<std::time::Instant>,
}

/// How long the pad stays deaf after a two-finger gesture ends.
const SWALLOW_AFTER_MULTITOUCH: Duration = Duration::from_millis(150);

impl PadGestures {
    fn multi_touch(&mut self, on: bool) {
        if on {
            self.multitouch = true;
            self.swallow_until = None;
            self.down_at = None;
            self.last_tap = None;
        } else {
            self.multitouch = false;
            self.swallow_until = Some(std::time::Instant::now() + SWALLOW_AFTER_MULTITOUCH);
        }
    }

    /// Whether the pad's clicks and drags must be swallowed right now.
    fn swallowed(&self) -> bool {
        self.multitouch
            || self.swallow_until.is_some_and(|t| std::time::Instant::now() < t)
    }

    fn down(&mut self, session: &mut omacontrol_core::host::HostSession) -> omacontrol_core::Result<()> {
        if self.last_tap.is_some_and(|t| t.elapsed() < TAP_GAP) {
            self.dragging = true;
            session.pointer_button("left", true)?;
        }
        self.down_at = Some(std::time::Instant::now());
        self.moved = false;
        Ok(())
    }

    fn up(
        &mut self,
        dragged: bool,
        session: &mut omacontrol_core::host::HostSession,
    ) -> omacontrol_core::Result<()> {
        self.moved = self.moved || dragged;
        if self.dragging {
            self.dragging = false;
            return session.pointer_button("left", false);
        }
        if !self.moved {
            let held = self.down_at.map_or(Duration::ZERO, |t| t.elapsed());
            if held >= HOLD_FOR_RIGHT_CLICK {
                session.pointer_button("right", true)?;
                session.pointer_button("right", false)?;
            } else {
                session.pointer_button("left", true)?;
                session.pointer_button("left", false)?;
                self.last_tap = Some(std::time::Instant::now());
            }
        }
        self.down_at = None;
        Ok(())
    }
}

fn run_desktop_session(
    weak: slint::Weak<AppWindow>,
    store: Arc<Mutex<Store>>,
    jobs: mpsc::Receiver<DesktopJob>,
) {
    let Some(pairing) = store.lock().unwrap().paired_host.clone() else {
        update_host_status(&weak, "error", "No host is paired yet. Discover one first.");
        return;
    };
    let identity = match host_identity(&store) {
        Ok(identity) => identity,
        Err(error) => {
            update_host_status(&weak, "error", &error.to_string());
            return;
        }
    };
    let host_name = pairing.accepted.host_name.clone();
    let name = host_name.clone();
    let _ = weak.upgrade_in_event_loop(move |ui| {
        ui.set_host_name(name.into());
    });
    update_host_status(&weak, "opening", "Opening the desktop…");
    let mut session = match open_host_session(
        &pairing.announcement,
        &identity,
        &pairing.accepted.host_cert_pem,
        &identity.id,
    ) {
        Ok(session) => session,
        Err(error) => {
            if host_refused(&error) {
                forget_paired_host(&weak, &store);
            } else {
                update_host_status(&weak, "error", &error.to_string());
            }
            *DESKTOP_JOBS.lock().unwrap() = None;
            omacontrol_gestures::set_enabled(false);
            return;
        }
    };
    update_host_status(&weak, "open", &host_name);
    let _ = weak.upgrade_in_event_loop(|ui| {
        ui.set_host_rotation_dismissed(false);
        ui.set_host_link_lost(false);
        ui.set_host_fps(0);
        ui.set_page(7);
    });
    // The desktop page turns with the phone: sideways, the laptop fills it.
    #[cfg(target_os = "android")]
    android_ui::set_rotation(android_ui::Rotation::Auto);

    // The monitors and the backlight before the first control arrives.
    refresh_displays(&mut session, &weak);

    // The frames come on a connection and a thread of their own, so a capture on the
    // host (and the JPEG on the wire) never holds up a click or a key.
    let feed_stop = Arc::new(AtomicBool::new(false));
    {
        let announcement = pairing.announcement.clone();
        let cert = pairing.accepted.host_cert_pem.clone();
        let identity = identity.clone();
        let weak = weak.clone();
        let host_name = host_name.clone();
        let stop = feed_stop.clone();
        thread::spawn(move || run_frame_feed(&announcement, &identity, &cert, &weak, &host_name, &stop));
    }

    // The pad's gestures: a quick unmoved press is a left click, a press held still is a
    // right click, and a second tap within TAP_GAP holds the left button down until the
    // finger lifts, so a drag starts with tap-tap-move.
    let mut pad = PadGestures::default();
    // How the session ended, when the host ended it: `revoked`, `disconnected` or an error.
    let mut ended: Option<(&str, String)> = None;
    // The backlight slider: sends throttled to one level per 100 ms, the host's real
    // level read every 2 s (and ignored while the phone's own change settles).
    let mut brightness = BrightnessSync::new();
    brightness.poll_due(std::time::Instant::now());
    let mut shown_monitors = monitor_snapshot(&mut session);
    // The heartbeat: a quiet session is pinged every 500 ms and every reply must come
    // within 1.5 s, so a dropped link shows within ~2 s; then it redials every second
    // and gives up after 8 silent seconds.
    let mut live = omacontrol_core::host::Liveness::new(std::time::Instant::now());
    loop {
        let mut error_seen = None;
        let now = std::time::Instant::now();
        match jobs.recv_timeout(brightness.next_wake(now, live.next_wake(now))) {
            Ok(DesktopJob::Close | DesktopJob::Open) => break,
            Ok(job) => {
                let result = match job {
                    // A lost session takes no input: each command would only wait out
                    // its timeout on a dead socket. The toggles still apply.
                    DesktopJob::PointerMove(..)
                    | DesktopJob::PointerDown
                    | DesktopJob::PointerUp(..)
                    | DesktopJob::PointerScroll(..)
                    | DesktopJob::MiddleClick
                    | DesktopJob::WorkspaceSwitch(..)
                    | DesktopJob::Shortcut(..)
                    | DesktopJob::SendText(..)
                    | DesktopJob::FocusMonitor(..)
                        if live.is_lost() =>
                    {
                        Ok(())
                    }
                    DesktopJob::Close | DesktopJob::Open => Ok(()),
                    DesktopJob::PadMultiTouch(on) => {
                        if on && pad.dragging {
                            // The second finger landed mid-drag: the drag is over.
                            pad.dragging = false;
                            let released = session.pointer_button("left", false);
                            pad.multi_touch(true);
                            released
                        } else {
                            pad.multi_touch(on);
                            Ok(())
                        }
                    }
                    DesktopJob::PointerMove(dx, dy) if !pad.swallowed() => {
                        pad.moved = true;
                        session.pointer_move(dx, dy)
                    }
                    DesktopJob::PointerDown if !pad.swallowed() => pad.down(&mut session),
                    DesktopJob::PointerUp(dragged) if !pad.swallowed() => {
                        pad.up(dragged, &mut session)
                    }
                    DesktopJob::PointerMove(..) | DesktopJob::PointerDown | DesktopJob::PointerUp(..) => Ok(()),
                    DesktopJob::PointerScroll(dx, dy) => session.pointer_scroll(dx, dy),
                    DesktopJob::MiddleClick => session
                        .pointer_button("middle", true)
                        .and_then(|_| session.pointer_button("middle", false)),
                    // Omarchy switches workspaces with Super+Tab (next) and
                    // Super+Shift+Tab (previous); the swipe plays those keys.
                    DesktopJob::WorkspaceSwitch(step) => session
                        .key("super", true)
                        .and_then(|_| {
                            if step >= 0 {
                                session.key("tab", true).and_then(|_| session.key("tab", false))
                            } else {
                                session
                                    .key("leftshift", true)
                                    .and_then(|_| session.key("tab", true))
                                    .and_then(|_| session.key("tab", false))
                                    .and_then(|_| session.key("leftshift", false))
                            }
                        })
                        .and_then(|_| session.key("super", false)),
                    DesktopJob::Shortcut(keys) => {
                        let mut pressed: Vec<&str> = Vec::with_capacity(keys.len());
                        let mut res = Ok(());
                        for key in keys {
                            match session.key(key, true) {
                                Ok(()) => pressed.push(key),
                                Err(err) => {
                                    res = Err(err);
                                    break;
                                }
                            }
                        }
                        for key in pressed.into_iter().rev() {
                            if let Err(err) = session.key(key, false) {
                                if res.is_ok() {
                                    res = Err(err);
                                }
                            }
                        }
                        res
                    }
                    DesktopJob::Audio(on) => {
                        if on {
                            // A fresh player thread per toggle; the old one died with
                            // its stop flag or its stream.
                            AUDIO_STOP.store(false, Ordering::Relaxed);
                            let announcement = pairing.announcement.clone();
                            let cert = pairing.accepted.host_cert_pem.clone();
                            let identity = identity.clone();
                            let device_id = identity.id.clone();
                            let weak = weak.clone();
                            let host_name = host_name.clone();
                            #[cfg(target_os = "android")]
                            thread::spawn(move || {
                                run_audio_stream(&announcement, &identity, &cert, &device_id, &weak, &host_name)
                            });
                            #[cfg(not(target_os = "android"))]
                            let _ = (&announcement, &cert, &device_id, &weak, &host_name);
                            Ok(())
                        } else {
                            AUDIO_STOP.store(true, Ordering::Relaxed);
                            Ok(())
                        }
                    }
                    DesktopJob::Mic(on) => {
                        if on {
                            MIC_STOP.store(false, Ordering::Relaxed);
                            let announcement = pairing.announcement.clone();
                            let cert = pairing.accepted.host_cert_pem.clone();
                            let identity = identity.clone();
                            let device_id = identity.id.clone();
                            let weak = weak.clone();
                            let host_name = host_name.clone();
                            #[cfg(target_os = "android")]
                            thread::spawn(move || {
                                run_mic_stream(&announcement, &identity, &cert, &device_id, &weak, &host_name)
                            });
                            #[cfg(not(target_os = "android"))]
                            let _ = (&announcement, &cert, &device_id, &weak, &host_name);
                            Ok(())
                        } else {
                            MIC_STOP.store(true, Ordering::Relaxed);
                            Ok(())
                        }
                    }
                    DesktopJob::SendText(text) => session.text(&text),
                    DesktopJob::SetBrightness(percent) => {
                        brightness.request(percent.clamp(0, 100) as u8, std::time::Instant::now());
                        Ok(())
                    }
                    DesktopJob::FocusMonitor(index) => focus_monitor(&mut session, &weak, index),
                };
                match result {
                    Err(error) => error_seen = Some(error),
                    Ok(()) if !live.is_lost() => live.ok(std::time::Instant::now()),
                    Ok(()) => {}
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
        if !live.is_lost() {
            // The slider's newest level, once the throttle lets it out; the host answers
            // with the level the panel reads afterwards, which the slider settles on.
            if error_seen.is_none() {
                if let Some(level) = brightness.due(std::time::Instant::now()) {
                    match session.set_brightness(level) {
                        Ok(reply) => {
                            live.ok(std::time::Instant::now());
                            let level = omacontrol_core::host::brightness::level_from_reply(&reply).unwrap_or(level);
                            let _ = weak.upgrade_in_event_loop(move |ui| ui.set_host_brightness(i32::from(level)));
                        }
                        Err(error) => error_seen = Some(error),
                    }
                }
            }
            // The host's own changes: the backlight (keys, brightnessctl on the laptop)
            // and monitors plugged in or focused there. The backlight is read on its own,
            // so a `hyprctl` that can't list the monitors right now no longer hides it.
            if error_seen.is_none() && brightness.poll_due(std::time::Instant::now()) {
                if let Err(error) = poll_host(&mut session, &weak, &brightness, &mut shown_monitors) {
                    error_seen = Some(error);
                } else {
                    live.ok(std::time::Instant::now());
                }
            }
            // The heartbeat.
            if error_seen.is_none() && live.ping_due(std::time::Instant::now()) {
                match session.ping() {
                    Ok(()) => live.ok(std::time::Instant::now()),
                    Err(error) => error_seen = Some(error),
                }
            }
        }
        if let Some(error) = error_seen {
            // The host said why it ended the session: revoked or disconnected.
            if host_refused(&error) {
                ended = Some(("revoked", String::new()));
                break;
            }
            if host_ended_session(&error) {
                ended = Some(("disconnected", String::new()));
                break;
            }
            if matches!(error, omacontrol_core::Error::Io(_)) {
                // A timeout or a broken connection: the link is lost.
                match live.failed(std::time::Instant::now()) {
                    omacontrol_core::host::Link::GiveUp => {
                        ended = Some(("error", format!("{host_name} · the session stopped responding")));
                        break;
                    }
                    omacontrol_core::host::Link::Lost { first } => {
                        if first {
                            pad = PadGestures::default();
                            let _ = weak.upgrade_in_event_loop(|ui| ui.set_host_link_lost(true));
                        }
                    }
                }
            } else {
                // The host answered with an error (a missing tool): say so, keep going.
                update_host_status(&weak, "open", &format!("{host_name} · {error}"));
            }
        }
        // A lost link redials once a second (still over mutual TLS, with a short connect
        // timeout). The host's answer tells a revoked phone apart from a flaky network,
        // and a healthy host simply takes the session back.
        if live.retry_due(std::time::Instant::now()) {
            match open_host_session_within(
                &pairing.announcement,
                &identity,
                &pairing.accepted.host_cert_pem,
                &identity.id,
                omacontrol_core::host::Liveness::REPLY_WITHIN,
            ) {
                Ok(fresh) => {
                    session = fresh;
                    live.ok(std::time::Instant::now());
                    update_host_status(&weak, "open", &host_name);
                    let _ = weak.upgrade_in_event_loop(|ui| ui.set_host_link_lost(false));
                }
                Err(error) if host_refused(&error) => {
                    ended = Some(("revoked", String::new()));
                    break;
                }
                Err(_) => {}
            }
        }
        if live.gave_up(std::time::Instant::now()) {
            ended = Some(("error", format!("{host_name} · the session stopped responding")));
            break;
        }
    }
    feed_stop.store(true, Ordering::Relaxed);
    let _ = weak.upgrade_in_event_loop(|ui| ui.set_host_link_lost(false));
    let _ = session.close();
    // Say the session thread is gone, so re-opening the desktop starts a fresh one
    // instead of talking to a channel nobody listens on.
    *DESKTOP_JOBS.lock().unwrap() = None;
    omacontrol_gestures::set_enabled(false);
    // Nor do the host's audio and the phone's mic.
    AUDIO_STOP.store(true, Ordering::Relaxed);
    MIC_STOP.store(true, Ordering::Relaxed);
    // The air mouse and the fullscreen never outlive the desktop page.
    #[cfg(target_os = "android")]
    {
        AIR_MOUSE_ON.store(false, Ordering::Relaxed);
        android_sensors::stop();
        *AIR_MOUSE.lock().unwrap() = (0.0, 0.0, None);
        android_ui::reset();
    }
    match ended {
        Some(("revoked", _)) => forget_paired_host(&weak, &store),
        Some((code, detail)) if !detail.is_empty() => update_host_status(&weak, code, &detail),
        Some((code, _)) => update_host_status(&weak, code, &host_name),
        None => update_host_status(&weak, "paired", &host_name),
    }
    let _ = weak.upgrade_in_event_loop(|ui| {
        ui.set_host_air_mouse(false);
        ui.set_host_fullscreen(false);
        ui.set_host_landscape(false);
        ui.set_page(0);
        ui.set_host_frame(slint::Image::default());
    });
}

/// The host's audio on the phone, on its own connection: open the stream, play
/// every chunk as it arrives, stop on the toggle or when the stream breaks. The
/// AudioTrack's blocking write is the pacing, so no manual buffering lives here.
#[cfg(target_os = "android")]
fn run_audio_stream(
    announcement: &omacontrol_core::host::HostAnnouncement,
    identity: &HostIdentity,
    host_cert_pem: &str,
    device_id: &str,
    weak: &slint::Weak<AppWindow>,
    host_name: &str,
) {
    let mut stream = match open_audio_stream(announcement, identity, host_cert_pem, device_id) {
        Ok(stream) => stream,
        Err(error) => {
            update_host_status(weak, "open", &format!("{host_name} · audio: {error}"));
            return;
        }
    };
    let (rate, channels) = (stream.started.sample_rate, stream.started.channels);
    let mut player = match android_audio::Player::start(rate, channels) {
        Ok(player) => player,
        Err(error) => {
            update_host_status(weak, "open", &format!("{host_name} · audio: {error}"));
            return;
        }
    };
    while !AUDIO_STOP.load(Ordering::Relaxed) {
        match stream.next_chunk() {
            Ok(pcm) => {
                if let Err(error) = player.write(&pcm) {
                    update_host_status(weak, "open", &format!("{host_name} · audio: {error}"));
                    break;
                }
            }
            Err(error) => {
                if !AUDIO_STOP.load(Ordering::Relaxed) {
                    update_host_status(weak, "open", &format!("{host_name} · audio: {error}"));
                }
                break;
            }
        }
    }
    player.stop();
}

/// The phone's microphone on the host, on its own connection: record mono 48 kHz
/// from the phone's mic and send each bufferful to the host's virtual source, so
/// host apps can pick `omacontrol_mic` as an input. Stops on the toggle, on a
/// broken stream, and with the desktop session.
#[cfg(target_os = "android")]
fn run_mic_stream(
    announcement: &omacontrol_core::host::HostAnnouncement,
    identity: &HostIdentity,
    host_cert_pem: &str,
    device_id: &str,
    weak: &slint::Weak<AppWindow>,
    host_name: &str,
) {
    const RATE: u32 = 48_000;
    // The mic first: the permission dialog belongs to the toggle, not the stream.
    let mut recorder = match android_audio::MicRecorder::start(RATE) {
        Ok(recorder) => recorder,
        Err(error) => {
            update_host_status(weak, "open", &format!("{host_name} · mic: {error}"));
            return;
        }
    };
    let mut stream = match open_mic_stream(announcement, identity, host_cert_pem, device_id, RATE, 1)
    {
        Ok(stream) => stream,
        Err(error) => {
            update_host_status(weak, "open", &format!("{host_name} · mic: {error}"));
            return;
        }
    };
    // 20 ms of 48 kHz mono s16 per read: small enough to keep the source fed,
    // big enough that the base64 framing costs nothing.
    let mut pcm = vec![0u8; 1_920];
    while !MIC_STOP.load(Ordering::Relaxed) {
        match recorder.read(&mut pcm) {
            Ok(n) if n > 0 => {
                if stream.send_chunk(&pcm[..n]).is_err() {
                    if !MIC_STOP.load(Ordering::Relaxed) {
                        update_host_status(weak, "open", &format!("{host_name} · mic stream lost"));
                    }
                    break;
                }
            }
            Ok(_) => break,
            Err(error) => {
                if !MIC_STOP.load(Ordering::Relaxed) {
                    update_host_status(weak, "open", &format!("{host_name} · mic: {error}"));
                }
                break;
            }
        }
    }
    drop(stream);
    recorder.stop();
}

/// The desktop's frames, on their own connection: dial it, read frames (pushed by a
/// 0.13+ host, asked for every 100 ms on an older one), draw each on the page, and dial
/// again when it breaks, until `stop`. A frame that arrives while the page is still
/// taking the last one is skipped rather than queued, so the picture never lags behind.
/// Each frame also says how big the monitor really is, which the pointer's scale uses.
fn run_frame_feed(
    announcement: &omacontrol_core::host::HostAnnouncement,
    identity: &HostIdentity,
    host_cert_pem: &str,
    weak: &slint::Weak<AppWindow>,
    host_name: &str,
    stop: &AtomicBool,
) {
    let drawing = Arc::new(AtomicBool::new(false));
    let mut fps = FpsCounter::default();
    let mut source = (0u32, 0u32);
    let mut shown_error: Option<String> = None;
    while !stop.load(Ordering::Relaxed) {
        let mut feed = match open_frame_feed(
            announcement,
            identity,
            host_cert_pem,
            &identity.id,
            FEED_FPS,
            omacontrol_core::host::Liveness::REPLY_WITHIN,
        ) {
            Ok(feed) => feed,
            Err(_) => {
                thread::sleep(Duration::from_millis(500));
                continue;
            }
        };
        let mut next_ask = std::time::Instant::now();
        while !stop.load(Ordering::Relaxed) {
            if !feed.streaming() {
                // An older host: ask at the feed's pace.
                let now = std::time::Instant::now();
                if next_ask > now {
                    thread::sleep(next_ask - now);
                }
                next_ask = std::time::Instant::now() + FEED_INTERVAL;
            }
            let frame = match feed.next_frame() {
                Ok(frame) => frame,
                // The host couldn't capture (a missing tool): it says so and keeps the
                // stream going; an older host answers the next ask. The control session
                // handles a refusal or a closed session.
                Err(error @ omacontrol_core::Error::Protocol(_))
                    if !host_refused(&error) && !host_ended_session(&error) =>
                {
                    let message = error.to_string();
                    if shown_error.as_deref() != Some(message.as_str()) {
                        update_host_status(weak, "open", &format!("{host_name} · {message}"));
                        shown_error = Some(message);
                    }
                    continue;
                }
                Err(_) => break,
            };
            if shown_error.take().is_some() {
                update_host_status(weak, "open", host_name);
            }
            if frame.source_width > 0 && (frame.source_width, frame.source_height) != source {
                source = (frame.source_width, frame.source_height);
                let (width, height) = (source.0 as i32, source.1 as i32);
                let _ = weak.upgrade_in_event_loop(move |ui| {
                    ui.set_host_width(width);
                    ui.set_host_height(height);
                });
            }
            if drawing.load(Ordering::Acquire) {
                continue;
            }
            let Some((rgba, width, height)) = decode_frame(&frame.image) else {
                continue;
            };
            drawing.store(true, Ordering::Release);
            let done = drawing.clone();
            let _ = weak.upgrade_in_event_loop(move |ui| {
                let buffer = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(
                    &rgba,
                    width,
                    height,
                );
                ui.set_host_frame(slint::Image::from_rgba8(buffer));
                done.store(false, Ordering::Release);
            });
            if let Some(rate) = fps.frame(std::time::Instant::now()) {
                let _ = weak.upgrade_in_event_loop(move |ui| ui.set_host_fps(rate as i32));
            }
        }
        drop(feed);
        if !stop.load(Ordering::Relaxed) {
            thread::sleep(Duration::from_millis(300));
        }
    }
}

/// The host's monitors and backlight, shown as the monitor buttons and the slider. The
/// backlight is asked for on its own, so it shows even when the monitors can't be read.
fn refresh_displays(session: &mut omacontrol_core::host::HostSession, weak: &slint::Weak<AppWindow>) {
    match session.displays() {
        Ok((monitors, level)) if !session.welcome.capabilities.brightness => {
            show_monitors(weak, &monitors, Some(level.map(i32::from).unwrap_or(-1)));
            return;
        }
        Ok((monitors, _)) => show_monitors(weak, &monitors, None),
        Err(_) => {}
    }
    if let Ok(level) = session.brightness() {
        let level = level.map(i32::from).unwrap_or(-1);
        let _ = weak.upgrade_in_event_loop(move |ui| ui.set_host_brightness(level));
    }
}

/// The 2-second poll of the host's own changes: the backlight (on its own on a 0.13+
/// host) and the monitor list. A host that can't run `hyprctl` right now is not a broken
/// session, only a network error is.
fn poll_host(
    session: &mut omacontrol_core::host::HostSession,
    weak: &slint::Weak<AppWindow>,
    brightness: &BrightnessSync,
    shown_monitors: &mut Vec<(String, u32, u32, bool)>,
) -> omacontrol_core::Result<()> {
    let own_brightness = session.welcome.capabilities.brightness;
    let mut level = None;
    if own_brightness {
        match session.brightness() {
            Ok(read) => level = Some(read),
            Err(omacontrol_core::Error::Protocol(_)) => {}
            Err(error) => return Err(error),
        }
    }
    match session.displays() {
        Ok((monitors, listed)) => {
            if !own_brightness {
                level = Some(listed);
            }
            let snapshot = snapshot_of(&monitors);
            if snapshot != *shown_monitors {
                *shown_monitors = snapshot;
                show_monitors(weak, &monitors, None);
            }
        }
        Err(omacontrol_core::Error::Protocol(_)) => {}
        Err(error) => return Err(error),
    }
    if let Some(level) = level {
        if brightness.accept_remote(std::time::Instant::now()) {
            let level = level.map(i32::from).unwrap_or(-1);
            let _ = weak.upgrade_in_event_loop(move |ui| {
                if ui.get_host_brightness() != level {
                    ui.set_host_brightness(level);
                }
            });
        }
    }
    Ok(())
}

/// The monitor picker (names, sizes, the focused one) and, when given, the backlight.
fn show_monitors(weak: &slint::Weak<AppWindow>, monitors: &[MonitorInfo], brightness: Option<i32>) {
    let index = monitors.iter().position(|m| m.focused).unwrap_or(0);
    let focused = monitors.get(index).cloned();
    let names: Vec<SharedString> = monitors
        .iter()
        .map(|m: &MonitorInfo| m.name.clone().into())
        .collect();
    let details: Vec<SharedString> = monitors
        .iter()
        .map(|m: &MonitorInfo| monitor_detail(m).into())
        .collect();
    let _ = weak.upgrade_in_event_loop(move |ui| {
        ui.set_host_monitors(ModelRc::from(Rc::new(VecModel::from(names))));
        ui.set_host_monitor_details(ModelRc::from(Rc::new(VecModel::from(details))));
        ui.set_host_monitor_index(index as i32);
        if let Some(brightness) = brightness {
            ui.set_host_brightness(brightness);
        }
        // The pointer's scale: the monitor's layout size (what the pointer moves
        // across), never the downscaled frame's. Frames from a 0.13+ host refine it.
        if let Some(monitor) = focused {
            let (width, height) = monitor.pointer_size();
            ui.set_host_width(width as i32);
            ui.set_host_height(height as i32);
        }
    });
}

/// A monitor's size under its name in the picker, `2880×1800`.
fn monitor_detail(monitor: &MonitorInfo) -> String {
    if monitor.width > 0 && monitor.height > 0 {
        format!("{}×{}", monitor.width, monitor.height)
    } else {
        String::new()
    }
}

/// What the monitor picker shows, to tell whether a poll changed anything.
fn snapshot_of(monitors: &[MonitorInfo]) -> Vec<(String, u32, u32, bool)> {
    monitors
        .iter()
        .map(|m| (m.name.clone(), m.width, m.height, m.focused))
        .collect()
}

fn monitor_snapshot(session: &mut omacontrol_core::host::HostSession) -> Vec<(String, u32, u32, bool)> {
    session.displays().map(|(m, _)| snapshot_of(&m)).unwrap_or_default()
}

/// Frames shown over the last second, reported once a second.
#[derive(Default)]
struct FpsCounter {
    since: Option<std::time::Instant>,
    frames: u32,
}

impl FpsCounter {
    fn frame(&mut self, now: std::time::Instant) -> Option<u32> {
        let since = *self.since.get_or_insert(now);
        self.frames += 1;
        let elapsed = now.duration_since(since);
        if elapsed >= Duration::from_secs(1) {
            let rate = (self.frames as f32 / elapsed.as_secs_f32()).round() as u32;
            self.since = Some(now);
            self.frames = 0;
            Some(rate)
        } else {
            None
        }
    }
}

/// Focus a monitor by its index in the list, then show what it looks like.
fn focus_monitor(
    session: &mut omacontrol_core::host::HostSession,
    weak: &slint::Weak<AppWindow>,
    index: i32,
) -> omacontrol_core::Result<()> {
    let Ok((monitors, _)) = session.displays() else {
        return Ok(());
    };
    let Some(name) = monitors.get(index.max(0) as usize).map(|m| m.name.clone()) else {
        return Ok(());
    };
    session.focus_display(&name)?;
    // The frame feed follows the focused monitor by itself.
    refresh_displays(session, weak);
    Ok(())
}

/// Base64 JPEG from the host into RGBA bytes, with the size it should be drawn at.
fn decode_frame(image: &str) -> Option<(Vec<u8>, u32, u32)> {
    use base64::Engine;
    let jpeg = base64::engine::general_purpose::STANDARD.decode(image).ok()?;
    let mut decoder = zune_jpeg::JpegDecoder::new(&jpeg);
    let rgb = decoder.decode().ok()?;
    let (width, height) = decoder.dimensions()?;
    let (width, height) = (width as u32, height as u32);
    // The host sends RGB; a grayscale frame is one byte per pixel.
    let rgba: Vec<u8> = match rgb.len() {
        len if len == (width as usize) * (height as usize) * 3 => rgb
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[1], p[2], 255])
            .collect(),
        len if len == (width as usize) * (height as usize) => rgb
            .iter()
            .flat_map(|p| [*p, *p, *p, 255])
            .collect(),
        _ => return None,
    };
    Some((rgba, width, height))
}

fn report(
    weak: &slint::Weak<AppWindow>,
    label: &str,
    result: omacontrol_core::Result<()>,
    status: &impl Fn(&slint::Weak<AppWindow>, TvStatus, bool),
) {
    match result {
        Ok(()) => status(weak, TvStatus::Connected(label.to_string()), true),
        Err(e) => status(weak, TvStatus::Error(e.to_string()), false),
    }
}

/// iOS entry point (called from `main.rs`): Slint's winit backend owns the UIKit app.
#[cfg(target_os = "ios")]
pub fn run_ios() {
    // The UI keeps clear of the notch and the home indicator through Slint's safe-area insets.
    run(ios::data_dir(), 0.0, 0.0);
}

/// Android entry point.
#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(app: slint::android::AndroidApp) {
    android_logger::init_once(
        android_logger::Config::default().with_max_level(log::LevelFilter::Info),
    );
    let dir = app.internal_data_path().unwrap_or_else(std::env::temp_dir);
    slint::android::init(app).expect("Slint starts on Android");
    // Room for the status bar and the gesture bar until Slint reports the real insets.
    run(dir, 36.0, 16.0);
}

#[cfg(test)]
mod host_filter_tests {
    use super::is_own_host;
    use omacontrol_core::host::HostAnnouncement;

    fn host(address: &str) -> HostAnnouncement {
        HostAnnouncement {
            name: "Omarchy".into(),
            host: address.into(),
            port: 8765,
            session_port: 8766,
            id: "host".into(),
            version: "0.9.16-beta".into(),
            capabilities: Default::default(),
        }
    }

    #[test]
    fn hides_the_host_on_this_device() {
        assert!(is_own_host(&host("192.168.1.110"), Some("192.168.1.110")));
        assert!(!is_own_host(&host("192.168.1.42"), Some("192.168.1.110")));
        assert!(!is_own_host(&host("192.168.1.42"), None));
    }

    #[test]
    fn hides_unusable_addresses() {
        assert!(is_own_host(&host(""), None));
        assert!(is_own_host(&host("0.0.0.0"), Some("192.168.1.110")));
        assert!(is_own_host(&host("::"), None));
    }
}

#[cfg(test)]
mod localization_tests {
    use super::language_for_locale;
    use std::collections::{HashMap, HashSet};

    #[test]
    fn selects_supported_system_languages_and_falls_back_to_english() {
        for (locale, expected) in [
            ("de-DE", "de"),
            ("es_MX.UTF-8", "es"),
            ("fr_CA", "fr"),
            ("hi-IN", "hi"),
            ("it-IT", "it"),
            ("ja-JP", "ja"),
            ("pt-BR", "pt"),
            ("ru-RU", "ru"),
            ("tr-TR", "tr"),
            ("zh-Hans-CN", "zh_CN"),
            ("zh-CN.UTF-8", "zh_CN"),
            ("zh-Hant-TW", "en"),
            ("en-GB", "en"),
            ("ar-SA", "en"),
        ] {
            assert_eq!(language_for_locale(locale), expected, "{locale}");
        }
    }

    fn quoted_content(source: &str, quote_at: usize) -> Option<(&str, usize)> {
        let content_start = quote_at + 1;
        let mut escaped = false;
        for (offset, character) in source[content_start..].char_indices() {
            if character == '"' && !escaped {
                let end = content_start + offset;
                return Some((&source[content_start..end], end + 1));
            }
            escaped = character == '\\' && !escaped;
        }
        None
    }

    fn slint_messages(source: &str) -> HashSet<String> {
        let mut messages = HashSet::new();
        let mut cursor = 0;
        while let Some(start) = source[cursor..].find("@tr(\"") {
            let quote_at = cursor + start + 4;
            let (message, end) =
                quoted_content(source, quote_at).expect("translation string closes");
            messages.insert(message.to_string());
            cursor = end;
        }
        messages
    }

    fn po_messages(source: &str) -> HashMap<String, String> {
        let mut messages = HashMap::new();
        let mut msgid = None;
        for line in source.lines() {
            if let Some(value) = line.strip_prefix("msgid ") {
                let (message, _) = quoted_content(value, 0).expect("PO msgid is quoted");
                msgid = Some(message.to_string());
            } else if let Some(value) = line.strip_prefix("msgstr ") {
                let (translation, _) = quoted_content(value, 0).expect("PO msgstr is quoted");
                if let Some(message) = msgid.take() {
                    messages.insert(message, translation.to_string());
                }
            }
        }
        messages
    }

    #[test]
    fn every_screen_message_is_translated_in_each_bundled_locale() {
        let ui_sources = [
            include_str!("../ui/ac.slint"),
            include_str!("../ui/app.slint"),
            include_str!("../ui/devices.slint"),
            include_str!("../ui/keypad.slint"),
            include_str!("../ui/remote.slint"),
            include_str!("../ui/scanner.slint"),
            include_str!("../ui/settings.slint"),
            include_str!("../ui/widgets.slint"),
        ];
        let messages: HashSet<_> = ui_sources
            .iter()
            .flat_map(|source| slint_messages(source))
            .collect();
        let catalogs = [
            (
                "de",
                include_str!("../translations/de/LC_MESSAGES/omacontrol.po"),
            ),
            (
                "es",
                include_str!("../translations/es/LC_MESSAGES/omacontrol.po"),
            ),
            (
                "fr",
                include_str!("../translations/fr/LC_MESSAGES/omacontrol.po"),
            ),
            (
                "hi",
                include_str!("../translations/hi/LC_MESSAGES/omacontrol.po"),
            ),
            (
                "it",
                include_str!("../translations/it/LC_MESSAGES/omacontrol.po"),
            ),
            (
                "ja",
                include_str!("../translations/ja/LC_MESSAGES/omacontrol.po"),
            ),
            (
                "pt",
                include_str!("../translations/pt/LC_MESSAGES/omacontrol.po"),
            ),
            (
                "ru",
                include_str!("../translations/ru/LC_MESSAGES/omacontrol.po"),
            ),
            (
                "tr",
                include_str!("../translations/tr/LC_MESSAGES/omacontrol.po"),
            ),
            (
                "zh_CN",
                include_str!("../translations/zh_CN/LC_MESSAGES/omacontrol.po"),
            ),
        ];
        for (locale, source) in catalogs {
            let catalog = po_messages(source);
            for message in &messages {
                let translation = catalog
                    .get(message)
                    .unwrap_or_else(|| panic!("{locale} is missing {message:?}"));
                assert!(
                    !translation.is_empty(),
                    "{locale} has an empty translation for {message:?}"
                );
                assert_eq!(
                    message.matches("{}").count(),
                    translation.matches("{}").count(),
                    "{locale} has mismatched placeholders for {message:?}"
                );
            }
        }
    }
}
