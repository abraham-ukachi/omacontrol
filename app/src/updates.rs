//! Settings › Updates and the update prompt, on every platform.
//!
//! The check itself lives in `omacontrol_core::update`; this wires it to the UI: a check a few
//! seconds after launch and every minute while the app is open (a conditional request: an
//! unchanged release list is a free `304`, and a rate limit is waited out), an immediate check
//! when the channel changes, "Check now", the channel picker (saved in the store, and on Linux
//! also in `~/.config/omacontrol/update-channel` for `omacontrol-update`), and the Update /
//! Later prompt (once per version; never again for a version snoozed with Later, right away for
//! a newer one). Update does what the platform allows:
//!
//! - Android downloads the release APK, verifies it against `SHA256SUMS` and hands it to the
//!   system installer (`android_updates`); a notification says when a newer version is out.
//! - Linux runs the installed `omacontrol-update --now`; a restart applies the update.
//! - iOS (and anything else) opens the release page: an unsigned `.ipa` can't install itself.
//!
//! Automatic checks fail silently; only "Check now" says it couldn't reach GitHub.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use omacontrol_core::update::{self, Channel, Checker, Release};
use omacontrol_core::Store;
use slint::ComponentHandle;

use super::AppWindow;

const CURRENT: &str = env!("CARGO_PKG_VERSION");
const FIRST_CHECK: Duration = Duration::from_secs(5);
const CHECK_EVERY: Duration = Duration::from_secs(update::CHECK_EVERY_SECS);

const PLATFORM: &str = if cfg!(target_os = "android") {
    "android"
} else if cfg!(target_os = "ios") {
    "ios"
} else if cfg!(target_os = "linux") {
    "linux"
} else {
    "other"
};

#[derive(Default)]
struct State {
    /// The newer release the last check found.
    offered: Option<Release>,
    /// The version already prompted (and notified) about in this run.
    prompted: Option<String>,
    checking: bool,
    /// A check was asked for while one ran (a channel switch): run it when that one ends.
    again: Option<bool>,
}

#[derive(Clone)]
struct Updates {
    weak: slint::Weak<AppWindow>,
    store: Arc<Mutex<Store>>,
    state: Arc<Mutex<State>>,
    /// The last release list, its ETag and any rate limit, shared by every check of this run.
    checker: Arc<Mutex<Checker>>,
    #[cfg_attr(not(any(target_os = "android", target_os = "linux")), allow(dead_code))]
    data_dir: PathBuf,
}

/// Statuses an automatic check may replace; the others belong to a running or finished update.
fn idle(code: &str) -> bool {
    matches!(code, "" | "up-to-date" | "available" | "failed" | "checking")
}

fn set_status(ui: &AppWindow, code: &str, detail: &str) {
    ui.set_update_status_code(code.into());
    ui.set_update_status_detail(detail.into());
}

impl Updates {
    fn channel(&self) -> Channel {
        self.weak
            .upgrade()
            .and_then(|ui| Channel::parse(&ui.get_update_channel()))
            .unwrap_or_else(|| Channel::default_for(CURRENT))
    }

    /// Asks GitHub for a newer release; `manual` (Check now) shows progress and failures.
    fn check(&self, manual: bool) {
        {
            let mut state = self.state.lock().unwrap();
            if state.checking {
                state.again = Some(state.again.unwrap_or(false) || manual);
                return;
            }
            state.checking = true;
        }
        let channel = self.channel();
        if manual {
            if let Some(ui) = self.weak.upgrade() {
                set_status(&ui, "checking", "");
            }
        }
        let this = self.clone();
        std::thread::spawn(move || {
            let result = this.checker.lock().unwrap().poll(CURRENT, channel);
            let weak = this.weak.clone();
            let _ = weak.upgrade_in_event_loop(move |ui| {
                let again = {
                    let mut state = this.state.lock().unwrap();
                    state.checking = false;
                    state.again.take()
                };
                if let Some(manual) = again {
                    // The channel changed (or Check now was tapped) mid-check: answer that.
                    this.check(manual);
                    return;
                }
                match result {
                    Ok(Some(release)) => this.found(&ui, release, manual),
                    Ok(None) => {
                        this.state.lock().unwrap().offered = None;
                        if idle(&ui.get_update_status_code()) {
                            set_status(&ui, "up-to-date", "");
                        }
                    }
                    Err(error) => {
                        log::info!("update check failed: {error}");
                        if manual || ui.get_update_status_code() == "checking" {
                            set_status(&ui, "failed", &error.to_string());
                        }
                    }
                }
            });
        });
    }

    fn found(&self, ui: &AppWindow, release: Release, manual: bool) {
        let Some(version) = release.version().map(|v| v.to_string()) else { return };
        if idle(&ui.get_update_status_code()) {
            ui.set_update_version(version.clone().into());
            set_status(ui, "available", "");
        }
        let prompt = {
            let snoozed = self.store.lock().unwrap().update_snoozed.clone();
            let mut state = self.state.lock().unwrap();
            state.offered = Some(release);
            let prompt = update::should_prompt(&version, state.prompted.as_deref(), snoozed.as_deref());
            state.prompted = Some(version.clone());
            prompt
        };
        if !manual && prompt {
            ui.set_update_prompt(true);
            #[cfg(target_os = "android")]
            self.notify(ui);
        }
    }

    /// The system notification, once per version; asks for the permission once (Android 13+)
    /// and stays quiet when it is denied.
    #[cfg(target_os = "android")]
    fn notify(&self, ui: &AppWindow) {
        if crate::android_updates::can_notify() {
            crate::android_updates::notify(
                &ui.get_update_notice_title(),
                &ui.get_update_notice_text(),
                &ui.get_update_notice_channel(),
            );
            return;
        }
        let mut store = self.store.lock().unwrap();
        if !store.notifications_asked {
            store.notifications_asked = true;
            let _ = store.save();
            crate::android_updates::ask_notifications();
        }
    }

    fn later(&self) {
        let Some(version) = self.weak.upgrade().map(|ui| ui.get_update_version().to_string()) else { return };
        if version.is_empty() {
            return;
        }
        let mut store = self.store.lock().unwrap();
        store.update_snoozed = Some(version);
        if let Err(error) = store.save() {
            log::warn!("could not save the snoozed update: {error}");
        }
    }

    fn pick_channel(&self, name: &str) {
        let Some(channel) = Channel::parse(name) else { return };
        {
            let mut store = self.store.lock().unwrap();
            store.update_channel = Some(channel.as_str().to_string());
            if let Err(error) = store.save() {
                log::warn!("could not save the update channel: {error}");
            }
        }
        self.write_channel_file(channel);
        if let Some(ui) = self.weak.upgrade() {
            ui.set_update_channel(channel.as_str().into());
            if idle(&ui.get_update_status_code()) {
                set_status(&ui, "", "");
            }
        }
        self.state.lock().unwrap().offered = None;
        self.check(true);
    }

    /// `omacontrol-update` reads the same channel from here.
    #[cfg(target_os = "linux")]
    fn write_channel_file(&self, channel: Channel) {
        let path = self.data_dir.join("update-channel");
        if std::fs::read_to_string(&path).is_ok_and(|s| s.trim() == channel.as_str()) {
            return;
        }
        let _ = std::fs::create_dir_all(&self.data_dir);
        if let Err(error) = std::fs::write(&path, format!("{}\n", channel.as_str())) {
            log::warn!("could not write {}: {error}", path.display());
        }
    }

    #[cfg(not(target_os = "linux"))]
    fn write_channel_file(&self, _channel: Channel) {}

    /// The Update button: install what the last check found, the platform's way.
    fn update_now(&self) {
        let Some(ui) = self.weak.upgrade() else { return };
        let Some(release) = self.state.lock().unwrap().offered.clone() else {
            self.check(true);
            return;
        };
        self.install(&ui, release);
    }

    #[cfg(target_os = "android")]
    fn install(&self, ui: &AppWindow, release: Release) {
        if !crate::android_updates::can_install() {
            crate::android_updates::open_install_settings();
            set_status(ui, "allow-installs", "");
            return;
        }
        set_status(ui, "downloading", "");
        let (weak, dir) = (self.weak.clone(), self.data_dir.join("updates"));
        std::thread::spawn(move || {
            let result = (|| -> Result<PathBuf, String> {
                let asset = release.apk().ok_or_else(|| format!("{} has no APK", release.tag))?;
                let bytes = update::download_verified(&release, asset).map_err(|e| e.to_string())?;
                let _ = std::fs::remove_dir_all(&dir);
                std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
                let path = dir.join("omacontrol-update.apk");
                std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
                Ok(path)
            })();
            let path = match result {
                Ok(path) => path,
                Err(error) => {
                    let _ = weak.upgrade_in_event_loop(move |ui| set_status(&ui, "update-failed", &error));
                    return;
                }
            };
            let _ = weak.upgrade_in_event_loop(|ui| set_status(&ui, "installing", ""));
            if let Err(error) = crate::android_updates::install(&path) {
                let _ = weak.upgrade_in_event_loop(move |ui| set_status(&ui, "update-failed", &error));
            }
        });
    }

    #[cfg(target_os = "linux")]
    fn install(&self, ui: &AppWindow, release: Release) {
        let Some(updater) = find_updater() else {
            set_status(
                ui,
                "update-failed",
                "omacontrol-update is not installed: run scripts/install_release.sh once",
            );
            return;
        };
        set_status(ui, "installing", "");
        let channel = self.channel();
        let weak = self.weak.clone();
        std::thread::spawn(move || {
            let output = std::process::Command::new(&updater)
                .arg("--now")
                .env("OMACONTROL_UPDATE_CHANNEL", channel.as_str())
                .output();
            let _ = weak.upgrade_in_event_loop(move |ui| match output {
                Ok(out) if out.status.success() => {
                    let text = String::from_utf8_lossy(&out.stdout);
                    let version = text
                        .lines()
                        .rev()
                        .find_map(|l| l.split("updated to ").nth(1))
                        .map(|v| v.trim().to_string())
                        .unwrap_or_else(|| release.version().map(|v| v.to_string()).unwrap_or_default());
                    if text.contains("up to date") {
                        set_status(&ui, "up-to-date", "");
                    } else {
                        ui.set_update_version(version.into());
                        set_status(&ui, "installed", "");
                    }
                }
                Ok(out) => {
                    let line = last_line(&out.stderr).or_else(|| last_line(&out.stdout)).unwrap_or_else(|| out.status.to_string());
                    set_status(&ui, "update-failed", &line);
                }
                Err(error) => set_status(&ui, "update-failed", &error.to_string()),
            });
        });
    }

    #[cfg(not(any(target_os = "android", target_os = "linux")))]
    fn install(&self, _ui: &AppWindow, release: Release) {
        super::open_url(&release.page());
    }
}

/// `~/.local/bin/omacontrol-update` (where install_release.sh puts it), else on `PATH`.
#[cfg(target_os = "linux")]
fn find_updater() -> Option<PathBuf> {
    let local = std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/bin/omacontrol-update"));
    let on_path = std::env::var_os("PATH")
        .into_iter()
        .flat_map(|p| std::env::split_paths(&p).collect::<Vec<_>>())
        .map(|dir| dir.join("omacontrol-update"));
    local.into_iter().chain(on_path).find(|p| p.is_file())
}

#[cfg(target_os = "linux")]
fn last_line(bytes: &[u8]) -> Option<String> {
    String::from_utf8_lossy(bytes)
        .lines()
        .rev()
        .map(|l| l.trim().trim_start_matches("omacontrol-update: ").to_string())
        .find(|l| !l.is_empty())
}

/// Wires Settings › Updates and the prompt, and starts the checks. Keep the returned timer
/// alive for as long as the window: it runs the check every minute.
pub(crate) fn wire(ui: &AppWindow, store: Arc<Mutex<Store>>, data_dir: PathBuf) -> slint::Timer {
    let channel = store
        .lock()
        .unwrap()
        .update_channel
        .as_deref()
        .and_then(Channel::parse)
        .unwrap_or_else(|| Channel::default_for(CURRENT));
    let updates = Updates {
        weak: ui.as_weak(),
        store,
        state: Arc::new(Mutex::new(State::default())),
        checker: Arc::new(Mutex::new(Checker::new())),
        data_dir,
    };
    ui.set_update_channel(channel.as_str().into());
    ui.set_update_platform(PLATFORM.into());
    updates.write_channel_file(channel);

    #[cfg(target_os = "android")]
    {
        let weak = ui.as_weak();
        crate::android_updates::set_status_sink(move |status, message| {
            let _ = weak.upgrade_in_event_loop(move |ui| match status {
                crate::android_updates::Status::Cancelled => set_status(&ui, "available", ""),
                crate::android_updates::Status::Failed => set_status(&ui, "update-failed", &message),
                crate::android_updates::Status::Done => {}
            });
        });
    }

    let u = updates.clone();
    ui.on_update_check(move || u.check(true));
    let u = updates.clone();
    ui.on_update_now(move || u.update_now());
    let u = updates.clone();
    ui.on_update_later(move || u.later());
    let u = updates.clone();
    ui.on_pick_update_channel(move |name| u.pick_channel(&name));

    let u = updates.clone();
    slint::Timer::single_shot(FIRST_CHECK, move || u.check(false));
    let timer = slint::Timer::default();
    timer.start(slint::TimerMode::Repeated, CHECK_EVERY, move || updates.check(false));
    timer
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn automatic_checks_leave_a_running_update_alone() {
        for code in ["", "up-to-date", "available", "failed", "checking"] {
            assert!(idle(code), "{code}");
        }
        for code in ["downloading", "installing", "installed", "allow-installs", "update-failed"] {
            assert!(!idle(code), "{code}");
        }
    }
}
