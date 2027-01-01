//! The Add devices drawer (`app/ui/add.slint`): its lists, its search and smart input,
//! the live address check and where each tap goes.
//!
//! What it offers comes from [`omacontrol_core::catalog`]; what the search bar holds is read
//! by [`omacontrol_core::probe::classify`]; an address is checked by
//! [`omacontrol_core::probe::probe`] on its own thread, a few hundred milliseconds after the
//! last keystroke, and only the newest check reaches the screen (a generation counter).

use std::cell::Cell;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Mutex;
use std::thread;
use std::time::Duration;

use omacontrol_core::catalog::{self, Hit, Item};
use omacontrol_core::host::HostAnnouncement;
use omacontrol_core::probe::{self, Kind, Report, Smart, Target};
use omacontrol_core::{Brand, Device};
use slint::{ComponentHandle, ModelRc, VecModel};

use crate::{is_own_host, local_ip_address, show_ac_setup, AddChip, AddItem, AddNearby, AddProbeRow, AppWindow, Job};

/// Where the laptop's setup is explained.
const HOST_HELP_URL: &str = "https://github.com/abraham-ukachi/omacontrol#set-up-the-laptop";
/// How long typing must pause before an address is checked.
const PROBE_DEBOUNCE: Duration = Duration::from_millis(350);

/// What the last scan saw: laptops (their announcements, to pair with) and TVs.
struct Nearby {
    hosts: Vec<HostAnnouncement>,
    tvs: Vec<Device>,
}

static NEARBY: Mutex<Nearby> = Mutex::new(Nearby { hosts: Vec::new(), tvs: Vec::new() });
/// Bumped by every keystroke in an address field; a check publishes only if still current.
static PROBE_GENERATION: AtomicU64 = AtomicU64::new(0);
/// The newest finished check, so "Add" uses the address the name resolved to.
static LAST_REPORT: Mutex<Option<Report>> = Mutex::new(None);

/// Laptops announcing the OmaControl host on this network, this device's own host left out.
pub(crate) fn discover_nearby_hosts(wait: Duration) -> Vec<HostAnnouncement> {
    let cancel = AtomicBool::new(false);
    #[cfg(target_os = "android")]
    let found = crate::android_multicast::with_multicast_lock(|| {
        omacontrol_core::host::discover_cancellable(wait, &cancel)
    })
    .unwrap_or_else(|error| Err(omacontrol_core::Error::Protocol(error)));
    #[cfg(not(target_os = "android"))]
    let found = omacontrol_core::host::discover_cancellable(wait, &cancel);
    let own = local_ip_address();
    let mut hosts: Vec<HostAnnouncement> = found
        .unwrap_or_default()
        .into_iter()
        .filter(|h| !is_own_host(h, own.as_deref()))
        .collect();
    hosts.sort_by(|a, b| a.name.cmp(&b.name));
    hosts
}

/// `.20` for `192.168.1.20`: the drawer's cards are narrow.
fn short_address(address: &str) -> String {
    match address.rsplit_once('.') {
        Some((_, last)) if address.parse::<std::net::Ipv4Addr>().is_ok() => format!(".{last}"),
        _ => address.to_string(),
    }
}

fn brand_name(brand: Brand) -> &'static str {
    match brand {
        Brand::Samsung => "Samsung",
        Brand::Lg => "LG",
        Brand::Roku => "Roku",
        Brand::AndroidTv => "Google TV",
        Brand::Sony => "Sony",
        Brand::PjLink => "PJLink",
        Brand::Sonos => "Sonos",
        Brand::MusicCast => "MusicCast",
        Brand::Unknown => "TV",
    }
}

/// The catalog's `nearby` code of a TV brand (`samsung`, `androidtv`…).
fn nearby_code(brand: Brand) -> &'static str {
    match brand {
        Brand::Samsung => "samsung",
        Brand::Lg => "lg",
        Brand::Roku => "roku",
        Brand::AndroidTv | Brand::Sony => "androidtv",
        Brand::Sonos => "sonos",
        Brand::MusicCast | Brand::PjLink | Brand::Unknown => "",
    }
}

fn nearby_rows(n: &Nearby) -> Vec<AddNearby> {
    let hosts = n.hosts.iter().map(|h| AddNearby {
        id: host_key(h).into(),
        name: h.name.clone().into(),
        detail: format!("Omarchy · {}", short_address(&h.host)).into(),
        kind: "host".into(),
    });
    let tvs = n.tvs.iter().map(|d| AddNearby {
        id: d.ip.clone().into(),
        name: d.name.clone().into(),
        detail: format!("{} · {}", brand_name(d.brand), short_address(&d.ip)).into(),
        kind: "tv".into(),
    });
    hosts.chain(tvs).collect()
}

fn host_key(h: &HostAnnouncement) -> String {
    if h.id.is_empty() {
        h.host.clone()
    } else {
        h.id.clone()
    }
}

/// Shows what a scan found in the drawer's "Found nearby" row and on the category tiles.
pub(crate) fn publish_nearby(weak: &slint::Weak<AppWindow>, hosts: Vec<HostAnnouncement>, tvs: Vec<Device>) {
    let mut n = NEARBY.lock().unwrap();
    n.hosts = hosts;
    n.tvs = tvs;
    let rows = nearby_rows(&n);
    let (laptops, televisions) = (n.hosts.len() as i32, n.tvs.len() as i32);
    drop(n);
    let _ = weak.upgrade_in_event_loop(move |ui| {
        ui.set_add_nearby(ModelRc::from(Rc::new(VecModel::from(rows))));
        ui.set_add_count_laptops(laptops);
        ui.set_add_count_tvs(televisions);
    });
}

/// Which catalog `nearby` codes the last scan saw (`host`, `samsung`…).
fn seen_codes() -> Vec<&'static str> {
    let n = NEARBY.lock().unwrap();
    let mut codes: Vec<&'static str> = n.tvs.iter().map(|d| nearby_code(d.brand)).collect();
    if !n.hosts.is_empty() {
        codes.push("host");
    }
    codes
}

/// One catalog entry as the drawer shows it. Only the first entry of a network brand gets
/// the "found nearby" dot (Sony, Philips… all pair as Android TV).
fn row(item: &Item, hit: Option<&Hit>, seen: &mut Vec<&'static str>) -> AddItem {
    let nearby = match seen.iter().position(|c| !item.nearby.is_empty() && *c == item.nearby) {
        Some(at) => {
            seen.remove(at);
            true
        }
        None => false,
    };
    let (pre, matched, post) = match hit.and_then(|h| h.title_match) {
        Some((from, to)) if !item.title.starts_with('@') => (
            item.title[..from].to_string(),
            item.title[from..to].to_string(),
            item.title[to..].to_string(),
        ),
        _ => Default::default(),
    };
    AddItem {
        id: item.id.clone().into(),
        title: item.title.clone().into(),
        pre: pre.into(),
        hit: matched.into(),
        post: post.into(),
        badge: item.badge.clone().into(),
        detail: item.detail.clone().into(),
        status: item.status.code().into(),
        action: item.action.clone().into(),
        group: item.category.code().into(),
        group_start: false,
        group_count: 0,
        via: hit.map(|h| h.via.clone()).unwrap_or_default().into(),
        nearby,
    }
}

/// What a drill-in lists.
fn view_rows(view: &str) -> Vec<AddItem> {
    let mut seen = seen_codes();
    catalog::view(view).iter().map(|i| row(i, None, &mut seen)).collect()
}

/// The search: devices the scan saw first, then the catalog grouped by category, with a
/// chip per group that has hits.
fn search_rows(query: &str) -> (Vec<AddItem>, Vec<AddChip>) {
    let q = query.trim().to_lowercase();
    let mut rows: Vec<AddItem> = Vec::new();
    {
        let n = NEARBY.lock().unwrap();
        let matches = |text: &str| !q.is_empty() && text.to_lowercase().contains(&q);
        for h in &n.hosts {
            if matches(&h.name) || matches(&h.host) || matches("omarchy laptop") {
                rows.push(AddItem {
                    id: host_key(h).into(),
                    title: h.name.clone().into(),
                    badge: "#omarchy".into(),
                    detail: format!("Omarchy · {}", h.host).into(),
                    action: "nearby".into(),
                    group: "nearby".into(),
                    ..Default::default()
                });
            }
        }
        for d in &n.tvs {
            if matches(&d.name) || matches(&d.ip) || matches(brand_name(d.brand)) || matches(d.brand.label()) {
                rows.push(AddItem {
                    id: d.ip.clone().into(),
                    title: d.name.clone().into(),
                    detail: format!("{} · {}", d.brand.label(), d.ip).into(),
                    action: "nearby".into(),
                    group: "nearby".into(),
                    ..Default::default()
                });
            }
        }
    }
    let mut seen = seen_codes();
    for hit in catalog::search(query, |_| None) {
        rows.push(row(&hit.item, Some(&hit), &mut seen));
    }
    // Group headers and counts.
    let mut chips = vec![AddChip { code: "all".into(), count: rows.len() as i32 }];
    let mut i = 0;
    while i < rows.len() {
        let group = rows[i].group.clone();
        let count = rows[i..].iter().take_while(|r| r.group == group).count();
        rows[i].group_start = true;
        rows[i].group_count = count as i32;
        chips.push(AddChip { code: group, count: count as i32 });
        i += count;
    }
    (rows, chips)
}

fn set_rows(ui: &AppWindow, rows: Vec<AddItem>) {
    ui.set_add_items(ModelRc::from(Rc::new(VecModel::from(rows))));
}

/// One line per device type, each with the ports that answered.
fn probe_rows(report: Option<&Report>, target: &Target) -> Vec<AddProbeRow> {
    Kind::ALL
        .into_iter()
        .map(|kind| {
            let open = report.map(|r| r.open_ports(kind)).unwrap_or_default();
            let ports = if open.is_empty() {
                let mut all: Vec<u16> = probe::plan(target).into_iter().filter(|(k, _)| *k == kind).map(|(_, p)| p).collect();
                all.dedup();
                all
            } else {
                open.clone()
            };
            AddProbeRow {
                kind: kind.code().into(),
                ports: ports.iter().map(|p| p.to_string()).collect::<Vec<_>>().join(" · ").into(),
                open: !open.is_empty(),
            }
        })
        .collect()
}

/// Checks what was typed, after a pause; only the newest check shows.
fn start_probe(ui: &AppWindow, text: &str) {
    let generation = PROBE_GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    let Some(target) = probe::parse_target(text) else {
        ui.set_add_probe_state("".into());
        ui.set_add_probe_target("".into());
        ui.set_add_probe_address("".into());
        ui.set_add_probe_best("".into());
        ui.set_add_probe_rows(ModelRc::default());
        return;
    };
    let shown = target.display();
    if ui.get_add_probe_target() != shown.as_str() || ui.get_add_probe_state() != "done" {
        ui.set_add_probe_state("checking".into());
        ui.set_add_probe_target(shown.clone().into());
        ui.set_add_probe_best("".into());
        ui.set_add_probe_address("".into());
        ui.set_add_probe_rows(ModelRc::from(Rc::new(VecModel::from(probe_rows(None, &target)))));
    } else {
        // The same address again (back on the manual screen): the answer still stands.
        return;
    }
    let weak = ui.as_weak();
    thread::spawn(move || {
        thread::sleep(PROBE_DEBOUNCE);
        if PROBE_GENERATION.load(Ordering::SeqCst) != generation {
            return;
        }
        let run = || probe::probe(&target, probe::PORT_TIMEOUT);
        #[cfg(target_os = "android")]
        let result = if target.host.ends_with(".local") {
            crate::android_multicast::with_multicast_lock(run)
                .unwrap_or_else(|error| Err(omacontrol_core::Error::Protocol(error)))
        } else {
            run()
        };
        #[cfg(not(target_os = "android"))]
        let result = run();
        if PROBE_GENERATION.load(Ordering::SeqCst) != generation {
            return;
        }
        let (state, address, best, rows) = match &result {
            Ok(report) => (
                "done",
                report.address.to_string(),
                report.best().map(|k| k.code()).unwrap_or(""),
                probe_rows(Some(report), &target),
            ),
            Err(error) => {
                log::info!("add drawer: {} unreachable: {error}", target.display());
                ("unreachable", String::new(), "", probe_rows(None, &target))
            }
        };
        *LAST_REPORT.lock().unwrap() = result.ok();
        let _ = weak.upgrade_in_event_loop(move |ui| {
            if PROBE_GENERATION.load(Ordering::SeqCst) != generation {
                return;
            }
            ui.set_add_probe_state(state.into());
            ui.set_add_probe_address(address.into());
            ui.set_add_probe_best(best.into());
            ui.set_add_probe_rows(ModelRc::from(Rc::new(VecModel::from(rows))));
        });
    });
}

/// The address to add for what was typed: what the name resolved to when the newest check
/// was for it, else the host as typed.
fn resolved(text: &str) -> Option<(String, Option<Report>)> {
    let target = probe::parse_target(text)?;
    let report = LAST_REPORT.lock().unwrap().clone().filter(|r| r.target == target);
    let address = report.as_ref().map(|r| r.address.to_string()).unwrap_or_else(|| target.host.clone());
    Some((address, report))
}

fn tv_brand(code: &str) -> Option<Brand> {
    match code {
        "samsung" => Some(Brand::Samsung),
        "lg" => Some(Brand::Lg),
        "roku" => Some(Brand::Roku),
        "androidtv" => Some(Brand::AndroidTv),
        "pjlink" => Some(Brand::PjLink),
        "sonos" => Some(Brand::Sonos),
        "musiccast" => Some(Brand::MusicCast),
        _ => None,
    }
}

/// Starts pairing with a laptop the scan saw.
fn pair_nearby_host(ui: &AppWindow, jobs: &Sender<Job>, id: &str) {
    if !ui.get_can_add_host() {
        ui.set_add_notice("host-here".into());
        return;
    }
    let host = NEARBY.lock().unwrap().hosts.iter().find(|h| host_key(h) == id).cloned();
    let Some(host) = host else { return };
    ui.set_add_address(host.host.clone().into());
    ui.set_add_view("host".into());
    start_probe(ui, &host.host);
    let _ = jobs.send(Job::HostPair(host));
}

pub(crate) fn wire(ui: &AppWindow, jobs: Sender<Job>, setup_index: Rc<Cell<usize>>) {
    let weak = ui.as_weak();
    ui.on_add_show(move |view| {
        let Some(ui) = weak.upgrade() else { return };
        match view.as_str() {
            "" => {
                ui.set_add_smart("".into());
                ui.set_add_password("".into());
                set_rows(&ui, Vec::new());
            }
            "manual" | "host" | "search" => {}
            other => set_rows(&ui, view_rows(other)),
        }
    });

    let weak = ui.as_weak();
    ui.on_add_search(move |query| {
        let Some(ui) = weak.upgrade() else { return };
        let (smart, target) = match probe::classify(&query) {
            Smart::Address(target) => ("address", target.display()),
            Smart::IrCode => ("ir", String::new()),
            Smart::AutoTest => ("auto", String::new()),
            Smart::Text => ("", String::new()),
        };
        ui.set_add_smart(smart.into());
        ui.set_add_smart_target(target.clone().into());
        if smart == "address" {
            start_probe(&ui, &target);
        }
        let (rows, chips) = if smart == "ir" { (Vec::new(), Vec::new()) } else { search_rows(&query) };
        set_rows(&ui, rows);
        ui.set_add_chips(ModelRc::from(Rc::new(VecModel::from(chips))));
    });

    let weak = ui.as_weak();
    ui.on_add_probe(move |text| {
        if let Some(ui) = weak.upgrade() {
            start_probe(&ui, &text);
        }
    });

    let (weak, tx) = (ui.as_weak(), jobs.clone());
    ui.on_add_pick_nearby(move |n| {
        let Some(ui) = weak.upgrade() else { return };
        if n.kind == "host" {
            pair_nearby_host(&ui, &tx, &n.id);
        } else {
            ui.set_add_open(false);
            ui.invoke_pick(n.id);
        }
    });

    let (weak, tx) = (ui.as_weak(), jobs);
    ui.on_add_action(move |action, arg| {
        let Some(ui) = weak.upgrade() else { return };
        let action = action.to_string();
        let arg = arg.to_string();
        // A new AC, set up from the drawer: unsaved until a code is found (`pending_ac`).
        let new_ac = |ui: &AppWindow| {
            ui.set_add_open(false);
            ui.invoke_add_ac();
        };
        if let Some(brand) = action.strip_prefix("irtv:") {
            ui.set_add_open(false);
            ui.invoke_add_ir(brand.into());
        } else if action == "ac:wizard" {
            new_ac(&ui);
        } else if let Some(index) = action.strip_prefix("ac:protocol:") {
            let index = index.parse::<usize>().unwrap_or(0).min(omacontrol_core::AcProtocol::ALL.len() - 1);
            new_ac(&ui);
            setup_index.set(index);
            show_ac_setup(&ui, index, false);
        } else if action == "ac:irdb" {
            new_ac(&ui);
            ui.invoke_ac_database_open();
        } else if action == "ir:irdb" {
            ui.set_add_open(false);
            ui.invoke_ir_database_open();
        } else if action == "ir:auto" {
            new_ac(&ui);
            ui.set_ac_setup_scan_warning(true);
        } else if action == "ir:import" {
            // Checked here first, so a bad paste stays in the drawer with its message.
            let readable = omacontrol_core::ir_import::ac_import(&arg, "power")
                .ok()
                .and_then(|keys| keys.get("power").cloned())
                .is_some_and(|code| omacontrol_core::ac::custom_frames(&code).is_ok());
            if !readable {
                ui.set_add_notice("bad-code".into());
                return;
            }
            new_ac(&ui);
            ui.set_ac_setup_code(arg.clone().into());
            ui.invoke_ac_code_changed(arg.into());
        } else if action == "help:host" {
            ui.invoke_open_url(HOST_HELP_URL.into());
        } else if action == "host:address" {
            let Some((address, report)) = resolved(&arg) else {
                ui.set_add_notice("bad-address".into());
                return;
            };
            let port = report
                .as_ref()
                .map(Report::host_port)
                .or(probe::parse_target(&arg).and_then(|t| t.port))
                .unwrap_or(omacontrol_core::host::DEFAULT_PORT);
            let _ = tx.send(Job::HostAddress(address, port));
        } else if let Some(code) = action.strip_prefix("add:tv:") {
            let Some((address, _)) = resolved(&arg) else {
                ui.set_add_notice("bad-address".into());
                return;
            };
            ui.set_add_open(false);
            ui.set_add_address("".into());
            let password = (code == "pjlink")
                .then(|| ui.get_add_password().to_string())
                .filter(|password| !password.is_empty());
            ui.set_add_password("".into());
            let _ = tx.send(Job::Probe(address, tv_brand(code), password));
        } else if action == "nearby" {
            let is_host = NEARBY.lock().unwrap().hosts.iter().any(|h| host_key(h) == arg);
            if is_host {
                pair_nearby_host(&ui, &tx, &arg);
            } else {
                ui.set_add_open(false);
                ui.invoke_pick(arg.into());
            }
        } else {
            log::warn!("add drawer: unknown action {action}");
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use omacontrol_core::catalog::Status;

    #[test]
    fn cards_show_the_last_part_of_an_address() {
        assert_eq!(short_address("192.168.1.20"), ".20");
        assert_eq!(short_address("omarchy-x1.local"), "omarchy-x1.local");
    }

    #[test]
    fn searches_are_grouped_with_counts_and_chips() {
        let (rows, chips) = search_rows("lg");
        assert!(rows.iter().all(|r| !r.title.is_empty()));
        assert_eq!(chips[0].code, "all");
        assert_eq!(chips[0].count as usize, rows.len());
        let starts: i32 = rows.iter().filter(|r| r.group_start).map(|r| r.group_count).sum();
        assert_eq!(starts as usize, rows.len());
        let lg = rows.iter().find(|r| r.id == "lg").unwrap();
        assert_eq!((lg.pre.as_str(), lg.hit.as_str(), lg.post.as_str()), ("", "LG", ""));
        assert!(rows.iter().any(|r| r.status == Status::Supported.code() && r.action == "tv:lg"));
    }

    #[test]
    fn drill_ins_list_the_catalog() {
        assert_eq!(view_rows("irtv").len(), 3);
        assert_eq!(
            view_rows("projectors").iter().map(|r| (r.id.as_str(), r.status.as_str(), r.action.as_str())).collect::<Vec<_>>(),
            [("pjlink", "beta", "tv:pjlink"), ("projector-irdb", "beta", "ir:irdb")]
        );
        assert!(view_rows("laptops").iter().any(|r| r.status == "beta"));
        assert!(view_rows("nothing").is_empty());
    }

    #[test]
    fn probe_rows_list_every_type_and_its_ports() {
        let target = Target { host: "10.0.0.2".into(), port: None };
        let rows = probe_rows(None, &target);
        assert_eq!(rows.len(), Kind::ALL.len());
        assert!(rows.iter().all(|r| !r.open));
        assert_eq!(rows.iter().find(|r| r.kind == "samsung").unwrap().ports, "8002 · 8001");
    }

    #[test]
    fn tv_codes_map_to_brands() {
        assert_eq!(tv_brand("androidtv"), Some(Brand::AndroidTv));
        assert_eq!(tv_brand("pjlink"), Some(Brand::PjLink));
        assert_eq!(tv_brand("sonos"), Some(Brand::Sonos));
        assert_eq!(tv_brand("musiccast"), Some(Brand::MusicCast));
        assert_eq!(tv_brand("host"), None);
    }

    #[test]
    fn pjlink_probe_row_lists_its_port() {
        let target = Target { host: "10.0.0.2".into(), port: None };
        let rows = probe_rows(None, &target);
        let row = rows.iter().find(|r| r.kind == "pjlink").unwrap();
        assert_eq!(row.ports, "4352");
    }
}
