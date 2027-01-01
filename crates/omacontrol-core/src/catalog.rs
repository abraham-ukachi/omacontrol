//! What the Add drawer offers: six categories, the brands and platforms inside each, and
//! whether OmaControl drives them today (supported), partly (beta) or not yet (soon).
//!
//! Nothing here pretends: a "soon" item is listed so people can find it, and the app only
//! shows a short message when it is tapped. Titles that are proper nouns (`Samsung`) are
//! shown as they are; titles and details starting with `@` are codes the screens translate.

use crate::ac::AcProtocol;

/// A tile of the drawer's grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Category {
    Laptops,
    Tvs,
    Projectors,
    Acs,
    Ir,
    SmartHome,
    Media,
}

impl Category {
    pub const ALL: [Category; 7] = [
        Category::Laptops,
        Category::Tvs,
        Category::Projectors,
        Category::Acs,
        Category::Ir,
        Category::SmartHome,
        Category::Media,
    ];

    /// The code the screens translate and the app routes on.
    pub fn code(self) -> &'static str {
        match self {
            Category::Laptops => "laptops",
            Category::Tvs => "tvs",
            Category::Projectors => "projectors",
            Category::Acs => "acs",
            Category::Ir => "ir",
            Category::SmartHome => "smart",
            Category::Media => "media",
        }
    }

    pub fn from_code(code: &str) -> Option<Category> {
        Category::ALL.into_iter().find(|c| c.code() == code)
    }

    /// Whole categories that are not here yet.
    pub fn soon(self) -> bool {
        matches!(self, Category::SmartHome)
    }

    /// Words that find every item of the category (`tv`, `ac`, `clim`…).
    fn words(self) -> &'static [&'static str] {
        match self {
            Category::Laptops => &["laptop", "computer", "pc", "desktop", "host"],
            Category::Tvs => &["tv", "television", "tele"],
            Category::Projectors => &["projector", "projectors", "beam", "pjlink", "cinema"],
            Category::Acs => &["ac", "air conditioner", "aircon", "clim", "climatiseur", "aire"],
            Category::Ir => &["ir", "infrared", "remote", "fan", "soundbar"],
            Category::SmartHome => &["smart home", "light", "plug", "lamp"],
            Category::Media => &["media", "speaker", "music", "cast"],
        }
    }
}

/// How far along OmaControl is with an item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Supported,
    Beta,
    Soon,
}

impl Status {
    pub fn code(self) -> &'static str {
        match self {
            Status::Supported => "",
            Status::Beta => "beta",
            Status::Soon => "soon",
        }
    }
}

/// One brand, platform or way in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub id: String,
    pub category: Category,
    /// A proper noun, or an `@code` the screens translate.
    pub title: String,
    /// The few letters on a brand's round badge (`SAM`), or an icon name after `#`.
    pub badge: String,
    /// An `@code` the screens translate (`@tizen`, `@protocol`).
    pub detail: String,
    pub keywords: Vec<String>,
    pub status: Status,
    /// What a tap does, routed by the app:
    /// `host:omarchy`, `host:linux`, `tv:<brand>`, `irtv:<brand>`, `ac:wizard`,
    /// `ac:protocol:<index>`, `ac:irdb`, `ir:irdb`, `ir:paste`, `ir:auto`, `open:<view>`, `manual`, `soon`.
    pub action: String,
    /// The network brand found-nearby devices are matched on (`samsung`, `androidtv`…).
    pub nearby: String,
}

#[allow(clippy::too_many_arguments)]
fn item(
    id: &str,
    category: Category,
    title: &str,
    badge: &str,
    detail: &str,
    keywords: &[&str],
    status: Status,
    action: &str,
    nearby: &str,
) -> Item {
    Item {
        id: id.into(),
        category,
        title: title.into(),
        badge: badge.into(),
        detail: detail.into(),
        keywords: keywords.iter().map(|k| k.to_string()).collect(),
        status,
        action: if status == Status::Soon { "soon".into() } else { action.into() },
        nearby: nearby.into(),
    }
}

/// Brands sold with each built-in AC protocol, for search only; the list shows the protocol.
/// Kept to the pairings the protocols are documented for (IRremoteESP8266's notes).
fn ac_aliases(protocol: AcProtocol) -> &'static [&'static str] {
    match protocol {
        AcProtocol::Midea => &["comfee", "mrcool", "pioneer"],
        AcProtocol::Coolix => &["beko", "bosch", "toshiba", "airwell"],
        AcProtocol::Gree => &["tosot"],
        AcProtocol::Tcl112 => &["tcl"],
        AcProtocol::Electra => &["aux", "frigidaire"],
        _ => &[],
    }
}

/// Everything the drawer offers, in the order each drill-in lists it.
pub fn catalog() -> Vec<Item> {
    use Category::*;
    use Status::*;
    let mut items = vec![
        // Laptops: the OmaControl host (pairing, keys, trackpad; the screen needs Hyprland).
        item("omarchy", Laptops, "Omarchy", "#omarchy", "@omarchy", &["hyprland", "arch", "linux"], Supported, "host:omarchy", "host"),
        item("linux", Laptops, "@other-linux", "#linux", "@linux", &["linux", "wayland", "sway", "gnome", "kde", "ubuntu", "fedora"], Beta, "host:linux", "host"),
        item("windows", Laptops, "Windows", "#windows", "@laptop-soon", &["windows", "pc"], Soon, "", ""),
        item("mac", Laptops, "Mac", "#mac", "@laptop-soon", &["mac", "macbook", "apple", "macos"], Soon, "", ""),
        // TVs on the network.
        item("samsung", Tvs, "Samsung", "SAM", "@tizen", &["tizen"], Supported, "tv:samsung", "samsung"),
        item("lg", Tvs, "LG", "LG", "@webos", &["webos"], Supported, "tv:lg", "lg"),
        item("roku", Tvs, "Roku", "ROKU", "@roku", &["roku tv"], Supported, "tv:roku", "roku"),
        item("googletv", Tvs, "Google TV", "G TV", "@chromecast", &["chromecast", "android tv", "google", "nvidia", "shield"], Supported, "tv:androidtv", "androidtv"),
        item("sony", Tvs, "Sony", "SONY", "@googletv", &["bravia"], Supported, "tv:androidtv", "androidtv"),
        item("philips", Tvs, "Philips", "PHI", "@androidtv", &["ambilight"], Supported, "tv:androidtv", "androidtv"),
        item("tcl", Tvs, "TCL", "TCL", "@googletv", &[], Supported, "tv:androidtv", "androidtv"),
        item("hisense", Tvs, "Hisense", "HIS", "@googletv", &[], Supported, "tv:androidtv", "androidtv"),
        item("xiaomi", Tvs, "Xiaomi", "MI", "@androidtv", &["mi box", "mi tv"], Supported, "tv:androidtv", "androidtv"),
        item("freebox", Tvs, "Freebox", "FBX", "@androidtv", &["free", "pop", "player", "mini 4k"], Supported, "tv:androidtv", "androidtv"),
        item("irtv", Tvs, "@irtv", "#ir", "@irtv-brands", &["infrared", "ir"], Supported, "open:irtv", ""),
        item("firetv", Tvs, "Fire TV", "FIRE", "@soon", &["amazon", "fire stick", "firestick"], Soon, "", ""),
        item("panasonic", Tvs, "Panasonic", "PAN", "@soon", &["viera"], Soon, "", ""),
        item("vizio", Tvs, "Vizio", "VIZ", "@soon", &["smartcast"], Soon, "", ""),
        item("vidaa", Tvs, "VIDAA", "VDA", "@hisense", &["hisense"], Soon, "", ""),
        item("othertv", Tvs, "@other", "#more", "@ip-or-code", &[], Supported, "manual", ""),
        // IR TVs: the codes built in.
        item("irtv-samsung", Tvs, "Samsung", "SAM", "@infrared", &["infrared", "ir"], Supported, "irtv:Samsung", ""),
        item("irtv-lg", Tvs, "LG", "LG", "@infrared", &["infrared", "ir"], Supported, "irtv:LG", ""),
        item("irtv-sony", Tvs, "Sony", "SONY", "@infrared", &["infrared", "ir", "bravia"], Supported, "irtv:Sony", ""),
        // Projectors: network control with PJLink, or infrared codes.
        item("pjlink", Projectors, "PJLink", "PJL", "@pjlink", &["pjlink", "projector", "projectors", "beam", "jbmia"], Beta, "tv:pjlink", ""),
        item("projector-irdb", Projectors, "@irdb", "#search", "@irdb-detail", &["flipper", "irdb", "database", "online", "projector", "projectors", "ir", "infrared"], Beta, "ir:irdb", ""),
        // Air conditioners.
        item("ac-wizard", Acs, "@ac-wizard", "#magic", "@ac-wizard-detail", &["auto", "unknown", "test", "beep"], Supported, "ac:wizard", ""),
    ];
    for (index, protocol) in AcProtocol::ALL.into_iter().enumerate() {
        items.push(item(
            &format!("ac-{}", protocol.label().to_ascii_lowercase()),
            Acs,
            protocol.label(),
            "",
            "@protocol",
            ac_aliases(protocol),
            Supported,
            &format!("ac:protocol:{index}"),
            "",
        ));
    }
    items.extend([
        item("ac-irdb", Acs, "@irdb", "#search", "@irdb-detail", &["flipper", "irdb", "database", "online"], Supported, "ac:irdb", ""),
        // Any IR remote: paste or scan codes.
        item("ir-paste", Ir, "@ir-paste", "#paste", "@ir-paste-detail", &["pronto", "raw", "flipper", "lirc", "paste", "code"], Supported, "ir:paste", ""),
        item("ir-auto", Ir, "@ir-auto", "#magic", "@ir-auto-detail", &["auto", "nec", "scan"], Supported, "ir:auto", ""),
        item("ir-tv", Ir, "@irtv", "#ir", "@irtv-brands", &["tv"], Supported, "open:irtv", ""),
        item("ir-irdb", Ir, "@irdb", "#search", "@irdb-detail", &["flipper", "irdb", "database", "projector", "soundbar"], Beta, "ir:irdb", ""),
        // Not here yet.
        item("hue", SmartHome, "Philips Hue", "HUE", "@soon", &["hue", "lights"], Soon, "", ""),
        item("tuya", SmartHome, "Tuya", "TUYA", "@soon", &["smart life", "plugs"], Soon, "", ""),
        item("matter", SmartHome, "Matter", "MAT", "@soon", &["thread"], Soon, "", ""),
        // Media: soundbars and speakers on the local network (Beta / untested).
        item("sonos", Media, "Sonos", "SON", "@sonos", &["speaker", "speakers", "soundbar", "music"], Beta, "tv:sonos", "sonos"),
        item("musiccast", Media, "MusicCast", "YAM", "@musiccast", &["yamaha", "speaker", "speakers", "soundbar", "music"], Beta, "tv:musiccast", ""),
        item("kodi", Media, "Kodi", "KODI", "@soon", &["xbmc"], Soon, "", ""),
        item("cast", Media, "Google Cast", "CAST", "@soon", &["chromecast audio", "cast"], Soon, "", ""),
    ]);
    items
}

/// What a drill-in lists: the TVs grid, the AC list, the IR TV brands…
pub fn view(name: &str) -> Vec<Item> {
    let all = catalog();
    let keep = |i: &Item| match name {
        "laptops" => i.category == Category::Laptops,
        "tvs" => i.category == Category::Tvs && !i.id.starts_with("irtv-"),
        "projectors" => i.category == Category::Projectors,
        "irtv" => i.id.starts_with("irtv-"),
        "acs" => i.category == Category::Acs,
        "ir" => i.category == Category::Ir,
        "smart" => i.category == Category::SmartHome,
        "media" => i.category == Category::Media,
        _ => false,
    };
    all.into_iter().filter(keep).collect()
}

/// One search result: the item, where the query sits in its title (a byte range, for the
/// highlight), or the keyword that found it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    pub item: Item,
    pub title_match: Option<(usize, usize)>,
    pub via: String,
    score: u8,
}

/// Searches every item by title, keywords and category words. `translated` gives a
/// translated title for `@code` titles so they are found in the user's language too.
/// Results come grouped by category, best match first inside each.
pub fn search(query: &str, translated: impl Fn(&str) -> Option<String>) -> Vec<Hit> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return Vec::new();
    }
    let mut hits: Vec<Hit> = catalog()
        .into_iter()
        .filter_map(|item| {
            let title = if item.title.starts_with('@') {
                translated(&item.title).unwrap_or_else(|| item.title.trim_start_matches('@').replace('-', " "))
            } else {
                item.title.clone()
            };
            let lower = title.to_lowercase();
            if let Some(at) = lower.find(&q) {
                // `to_lowercase` keeps ASCII byte offsets; other scripts skip the highlight.
                let range = (lower.len() == title.len()).then_some((at, at + q.len()));
                let score = if at == 0 { 0 } else { 1 };
                return Some(Hit { item, title_match: range, via: String::new(), score });
            }
            if let Some(word) = item.keywords.iter().find(|k| k.contains(&q) || (q.len() > 2 && q.contains(k.as_str()))) {
                let via = word.clone();
                return Some(Hit { item, title_match: None, via, score: 2 });
            }
            if item.category.words().iter().any(|w| w.starts_with(&q) || (q.len() > 2 && q.starts_with(w))) {
                return Some(Hit { item, title_match: None, via: String::new(), score: 3 });
            }
            None
        })
        .collect();
    let order = |c: Category| Category::ALL.iter().position(|&x| x == c).unwrap_or(0);
    hits.sort_by_key(|h| (order(h.item.category), h.score));
    hits
}

#[cfg(test)]
mod tests {
    use super::*;

    fn titles(hits: &[Hit]) -> Vec<String> {
        hits.iter().map(|h| h.item.id.clone()).collect()
    }

    #[test]
    fn soon_items_do_nothing_but_say_so() {
        for i in catalog() {
            if i.status == Status::Soon {
                assert_eq!(i.action, "soon", "{}", i.id);
            } else {
                assert_ne!(i.action, "soon", "{}", i.id);
                assert!(!i.action.is_empty(), "{}", i.id);
            }
        }
    }

    #[test]
    fn ids_are_unique() {
        let all = catalog();
        let mut ids: Vec<_> = all.iter().map(|i| i.id.clone()).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), all.len());
    }

    #[test]
    fn freebox_and_android_tv_brands_pair_as_android_tv() {
        for id in ["freebox", "sony", "philips", "tcl", "hisense", "xiaomi", "googletv"] {
            let item = catalog().into_iter().find(|i| i.id == id).unwrap();
            assert_eq!((item.status, item.action.as_str()), (Status::Supported, "tv:androidtv"), "{id}");
        }
        for id in ["firetv", "panasonic", "vizio", "vidaa", "windows", "mac", "hue"] {
            assert_eq!(catalog().into_iter().find(|i| i.id == id).unwrap().status, Status::Soon, "{id}");
        }
        let sonos = catalog().into_iter().find(|i| i.id == "sonos").unwrap();
        assert_eq!((sonos.category, sonos.status, sonos.action.as_str()), (Category::Media, Status::Beta, "tv:sonos"));
        let musiccast = catalog().into_iter().find(|i| i.id == "musiccast").unwrap();
        assert_eq!((musiccast.category, musiccast.status, musiccast.action.as_str()), (Category::Media, Status::Beta, "tv:musiccast"));
        assert_eq!(view("media").len(), 4);
        assert_eq!(catalog().into_iter().find(|i| i.id == "linux").unwrap().status, Status::Beta);
    }

    #[test]
    fn views_list_their_items() {
        assert_eq!(view("laptops").len(), 4);
        assert_eq!(view("tvs").len(), 16);
        assert_eq!(view("projectors").iter().map(|i| i.id.as_str()).collect::<Vec<_>>(), ["pjlink", "projector-irdb"]);
        assert_eq!(view("irtv").iter().map(|i| i.id.as_str()).collect::<Vec<_>>(), ["irtv-samsung", "irtv-lg", "irtv-sony"]);
        let acs = view("acs");
        assert_eq!(acs.first().unwrap().id, "ac-wizard");
        assert_eq!(acs.last().unwrap().id, "ac-irdb");
        assert_eq!(acs.len(), AcProtocol::ALL.len() + 2);
        assert_eq!(acs[1].action, "ac:protocol:0");
        assert!(view("nope").is_empty());
    }

    #[test]
    fn searches_titles_keywords_and_categories() {
        let lg = search("lg", |_| None);
        assert_eq!(titles(&lg), ["lg", "irtv-lg", "ac-lg"]);
        assert_eq!(lg[0].title_match, Some((0, 2)));
        let beko = search("Beko", |_| None);
        assert_eq!(titles(&beko), ["ac-coolix"]);
        assert_eq!(beko[0].via, "beko");
        let freebox = search("free", |_| None);
        assert_eq!(titles(&freebox), ["freebox"]);
        assert!(search("tv", |_| None).len() > 10);
        assert!(search("", |_| None).is_empty());
        // Translated titles are found in the user's language.
        let fr = search("autre", |code| (code == "@other-linux").then(|| "Autre Linux".to_string()));
        assert_eq!(titles(&fr), ["linux"]);
        let projector = search("projector", |_| None);
        assert_eq!(titles(&projector)[0], "pjlink");
        let pjlink = catalog().into_iter().find(|i| i.id == "pjlink").unwrap();
        assert_eq!((pjlink.category, pjlink.status, pjlink.action.as_str()), (Category::Projectors, Status::Beta, "tv:pjlink"));
        let yamaha = search("yamaha", |_| None);
        assert_eq!(titles(&yamaha), ["musiccast"]);
        assert_eq!(yamaha[0].via, "yamaha");
        let projector_irdb = catalog().into_iter().find(|i| i.id == "projector-irdb").unwrap();
        assert_eq!((projector_irdb.category, projector_irdb.status, projector_irdb.action.as_str()), (Category::Projectors, Status::Beta, "ir:irdb"));
        let irdb = catalog().into_iter().find(|i| i.id == "ir-irdb").unwrap();
        assert_eq!((irdb.status, irdb.action.as_str()), (Status::Beta, "ir:irdb"));
    }

    #[test]
    fn results_come_grouped_by_category() {
        let hits = search("samsung", |_| None);
        let cats: Vec<_> = hits.iter().map(|h| h.item.category).collect();
        let mut sorted = cats.clone();
        sorted.sort_by_key(|c| Category::ALL.iter().position(|x| x == c));
        assert_eq!(cats, sorted);
        assert_eq!(Category::from_code("acs"), Some(Category::Acs));
        assert_eq!(Category::from_code("projectors"), Some(Category::Projectors));
        assert!(Category::SmartHome.soon() && !Category::Media.soon() && !Category::Tvs.soon() && !Category::Projectors.soon());
    }
}
