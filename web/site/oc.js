/* OmaControl demo store, license math, icons and app-shell helpers.
   Everything is saved in localStorage under one key. No network calls. */
(function (global) {
  "use strict";

  var KEY = "omacontrol.demo.v1";
  var GOAL = 24;
  var DAY = 86400000;
  var IN_APP = /\/app\//.test(location.pathname);
  var DEFAULT_THEME = "ristretto";

  /* The 23 Omarchy themes OmaControl ships, with the colors from
     omacom/omarchy themes/<name>/colors.toml. Ristretto is the default. */
  var THEMES = [
    { id: "ristretto", name: "Ristretto", dark: true, bg: "#2c2525", accent: "#f38d70", fg: "#e6d9db", green: "#adda78" },
    { id: "catppuccin", name: "Catppuccin", dark: true, bg: "#1e1e2e", accent: "#89b4fa", fg: "#cdd6f4", green: "#a6e3a1" },
    { id: "catppuccin-latte", name: "Catppuccin Latte", dark: false, bg: "#eff1f5", accent: "#1e66f5", fg: "#4c4f69", green: "#429632" },
    { id: "ethereal", name: "Ethereal", dark: true, bg: "#060b1e", accent: "#7d82d9", fg: "#ffcead", green: "#92a593" },
    { id: "everforest", name: "Everforest", dark: true, bg: "#2d353b", accent: "#7fbbb3", fg: "#d3c6aa", green: "#a7c080" },
    { id: "flexoki-light", name: "Flexoki Light", dark: false, bg: "#fffcf0", accent: "#205ea6", fg: "#100f0f", green: "#809236" },
    { id: "gruvbox", name: "Gruvbox", dark: true, bg: "#282828", accent: "#7daea3", fg: "#d4be98", green: "#a9b665" },
    { id: "hackerman", name: "Hackerman", dark: true, bg: "#0b0c16", accent: "#82fb9c", fg: "#ddf7ff", green: "#4fe88f" },
    { id: "jade-horse", name: "Jade Horse", dark: true, bg: "#142620", accent: "#8bcbb1", fg: "#dfede5", green: "#8bcbb1" },
    { id: "kanagawa", name: "Kanagawa", dark: true, bg: "#1f1f28", accent: "#7e9cd8", fg: "#dcd7ba", green: "#76946a" },
    { id: "last-horizon", name: "Last Horizon", dark: true, bg: "#0c0b0c", accent: "#b59790", fg: "#fafcfb", green: "#87a9b0" },
    { id: "lumon", name: "Lumon", dark: true, bg: "#16242d", accent: "#8bc9eb", fg: "#d6e2ee", green: "#5e95bc" },
    { id: "lupine", name: "Lupine", dark: false, bg: "#fafafa", accent: "#3264eb", fg: "#212121", green: "#4a2fd0" },
    { id: "matte-black", name: "Matte Black", dark: true, bg: "#121212", accent: "#e68e0d", fg: "#bebebe", green: "#ffc107" },
    { id: "miasma", name: "Miasma", dark: true, bg: "#222222", accent: "#78824b", fg: "#c2c2b0", green: "#5f875f" },
    { id: "nord", name: "Nord", dark: true, bg: "#2e3440", accent: "#81a1c1", fg: "#d8dee9", green: "#a3be8c" },
    { id: "retro-82", name: "Retro 82", dark: true, bg: "#05182e", accent: "#faa968", fg: "#f6dcac", green: "#028391" },
    { id: "rose-pine", name: "Rose Pine", dark: false, bg: "#faf4ed", accent: "#56949f", fg: "#575279", green: "#286983" },
    { id: "solitude", name: "Solitude", dark: true, bg: "#101315", accent: "#798186", fg: "#cacccc", green: "#9fa5a9" },
    { id: "starship", name: "Starship", dark: true, bg: "#1c1c1e", accent: "#ff9f0a", fg: "#f5f5f7", green: "#ff9f0a" },
    { id: "tokyo-night", name: "Tokyo Night", dark: true, bg: "#1a1b26", accent: "#7aa2f7", fg: "#a9b1d6", green: "#9ece6a" },
    { id: "vantablack", name: "Vantablack", dark: true, bg: "#000000", accent: "#8d8d8d", fg: "#ffffff", green: "#b6b6b6" },
    { id: "white", name: "White", dark: false, bg: "#ffffff", accent: "#6e6e6e", fg: "#000000", green: "#3a3a3a" }
  ];

  var DEFAULT_DEVICES = [
    { id: "laptop", name: "Oomarchy", kind: "laptop", brand: "Omarchy", detail: "192.168.1.110", sub: "Paired · open desktop", hint: "192.168.1.110", proto: "Omarchy host", status: "online" },
    { id: "tv-living", name: "Samsung TV", kind: "tv", brand: "Samsung", detail: "Tizen · IR", sub: "Samsung · Tizen · IR", hint: "", proto: "Tizen · IR", status: "online" },
    { id: "tv-freebox", name: "Freebox Player POP", kind: "tv", brand: "Freebox", detail: "Android TV", sub: "Android TV", hint: "180", proto: "Android TV", status: "online" },
    { id: "ac-bedroom", name: "Cecotec AC", kind: "ac", brand: "Cecotec", detail: "NEC 00FF02FD · IR", sub: "Code · IR", hint: "IR", proto: "NEC 00FF02FD · IR", status: "online" }
  ];

  function iso(d) { return new Date(d).toISOString(); }

  function addMonths(date, n) {
    var d = new Date(date);
    var day = d.getDate();
    var t = new Date(d.getFullYear(), d.getMonth() + n, 1);
    var last = new Date(t.getFullYear(), t.getMonth() + 1, 0).getDate();
    t.setDate(Math.min(day, last));
    return t;
  }

  function newKey() {
    var hex = "0123456789ABCDEF";
    var groups = [];
    for (var g = 0; g < 4; g++) {
      var s = "";
      for (var i = 0; i < 4; i++) s += hex[Math.floor(Math.random() * 16)];
      groups.push(s);
    }
    return "OC-" + groups.join("-");
  }

  function schedule(monthly) {
    var months = Math.ceil(GOAL / monthly);
    var last = GOAL - monthly * (months - 1);
    var arr = [];
    for (var i = 0; i < months - 1; i++) arr.push(monthly);
    arr.push(last);
    return arr;
  }

  function seed() {
    var now = new Date();
    var twoAgo = addMonths(now, -2);
    var oneAgo = addMonths(now, -1);
    return {
      account: { name: "Alex Rivera", email: "alex@omacontrol.app" },
      signedOut: false,
      license: {
        plan: "monthly",
        monthly: 10,
        startedAt: iso(twoAgo),
        key: newKey(),
        payments: [
          { amount: 10, at: iso(twoAgo) },
          { amount: 10, at: iso(oneAgo) }
        ]
      },
      devices: DEFAULT_DEVICES.slice(),
      theme: "ristretto",
      language: "English",
      channel: "stable",
      tv: {},
      ac: {},
      laptop: {}
    };
  }

  function load() {
    var s = null;
    try { s = JSON.parse(localStorage.getItem(KEY) || "null"); } catch (e) { s = null; }
    if (!s || typeof s !== "object") {
      s = seed();
      save(s);
      return s;
    }
    var d = seed();
    for (var k in d) {
      if (!(k in s)) s[k] = d[k];
    }
    if (Array.isArray(s.devices)) {
      s.devices.forEach(function (dev) {
        if (typeof dev.archived !== "boolean") dev.archived = false;
      });
    }
    return s;
  }

  function save(s) {
    try { localStorage.setItem(KEY, JSON.stringify(s)); } catch (e) { /* private mode */ }
  }

  function info(state) {
    var lic = (state && state.license) || { plan: "ads" };

    if (lic.plan === "lifetime") {
      return { status: "lifetime", label: "Own it forever", ads: false, key: lic.key || newKey(), paid: GOAL, percent: 100 };
    }

    if (lic.plan === "monthly") {
      var monthly = lic.monthly || 2;
      var pays = lic.payments || [];
      var paid = 0;
      for (var i = 0; i < pays.length; i++) paid += pays[i].amount;

      if (paid >= GOAL) {
        return { status: "lifetime", label: "Own it forever", ads: false, key: lic.key || newKey(), paid: GOAL, percent: 100 };
      }

      var sched = schedule(monthly);
      var paidCount = pays.length;
      var base = paidCount ? new Date(pays[paidCount - 1].at) : new Date(lic.startedAt);
      return {
        status: "monthly",
        label: "Pay at your pace",
        ads: false,
        key: lic.key || null,
        monthly: monthly,
        paid: paid,
        remaining: GOAL - paid,
        paidCount: paidCount,
        schedule: sched,
        monthsLeft: Math.max(0, sched.length - paidCount),
        nextAmount: Math.min(monthly, GOAL - paid),
        nextDate: addMonths(base, 1),
        percent: Math.round((paid / GOAL) * 100)
      };
    }

    if (lic.plan === "trial") {
      var start = new Date(lic.startedAt).getTime();
      var left = Math.ceil((start + 30 * DAY - Date.now()) / DAY);
      if (left <= 0) {
        return { status: "ads", label: "Free with ads", ads: true, key: null, daysLeft: 0, percent: 100 };
      }
      return {
        status: "trial",
        label: "Free trial",
        ads: false,
        key: null,
        daysLeft: Math.min(30, left),
        percent: Math.round(((30 - left) / 30) * 100)
      };
    }

    return { status: "ads", label: "Free with ads", ads: true, key: null, daysLeft: 0, percent: 0 };
  }

  /* Start a new plan from checkout. Returns what was charged today. */
  function activate(state, plan, monthly) {
    var now = iso(new Date());
    var prevKey = state.license && state.license.key ? state.license.key : newKey();

    if (plan === "lifetime" || Number(monthly) >= GOAL) {
      state.license = { plan: "lifetime", startedAt: now, key: prevKey, payments: [{ amount: GOAL, at: now }] };
      return { plan: "lifetime", first: GOAL };
    }

    var m = Number(monthly);
    state.license = { plan: "monthly", monthly: m, startedAt: now, key: prevKey, payments: [{ amount: Math.min(m, GOAL), at: now }] };
    return { plan: "monthly", first: Math.min(m, GOAL) };
  }

  /* Pay what is left on a monthly plan; the license becomes lifetime. */
  function payRemaining(state) {
    var i = info(state);
    if (i.status !== "monthly" || !i.remaining) return i;
    var lic = state.license;
    lic.payments.push({ amount: i.remaining, at: iso(new Date()) });
    lic.plan = "lifetime";
    lic.key = lic.key || newKey();
    return info(state);
  }

  function euro(n) {
    return "€" + (Number.isInteger(n) ? n : Number(n).toFixed(2));
  }

  var dateFmt = new Intl.DateTimeFormat("en-GB", { day: "numeric", month: "short", year: "numeric" });
  function date(d) { return dateFmt.format(new Date(d)); }

  function esc(s) {
    return String(s == null ? "" : s)
      .replace(/&/g, "&amp;")
      .replace(/</g, "&lt;")
      .replace(/>/g, "&gt;")
      .replace(/"/g, "&quot;")
      .replace(/'/g, "&#39;");
  }

  function initials(name) {
    var parts = String(name || "?").trim().split(/\s+/);
    var out = (parts[0] ? parts[0][0] : "?") + (parts[1] ? parts[1][0] : "");
    return out.toUpperCase();
  }

  /* ---------- Icons (16x16, stroke = currentColor) ---------- */

  var ICONS = {
    devices: '<rect x="1.5" y="3" width="8.5" height="6.5" rx="1.5"/><rect x="8" y="7.5" width="6.5" height="6" rx="1.5"/>',
    remote: '<rect x="4.5" y="1.5" width="7" height="13" rx="2"/><circle cx="8" cy="5" r="1"/><path d="M6 8.5h4M6 11h4"/>',
    channels: '<rect x="1.5" y="2.5" width="13" height="9.5" rx="2"/><path d="M4.5 6h7M4.5 8.5h4.5M5.5 14h5M8 12v2"/>',
    settings: '<path d="M2 4.5h7M12 4.5h2M2 11.5h2M7 11.5h7"/><circle cx="10.5" cy="4.5" r="1.6"/><circle cx="5.5" cy="11.5" r="1.6"/>',
    tv: '<rect x="1.5" y="2.5" width="13" height="8.5" rx="1.6"/><path d="M5.5 14h5M8 11v3"/>',
    ac: '<rect x="2" y="2.5" width="12" height="5" rx="1.6"/><path d="M4 10.5c1 1 1 2 .5 3M8 10.5c1 1 1 2 .5 3M12 10.5c1 1 1 2 .5 3"/>',
    laptop: '<rect x="2.5" y="3" width="11" height="7.5" rx="1.2"/><path d="M1 13.5h14"/>',
    account: '<circle cx="8" cy="5.5" r="2.75"/><path d="M2.5 14c.6-2.7 2.8-4.2 5.5-4.2s4.9 1.5 5.5 4.2"/>',
    ir: '<circle cx="8" cy="8" r="1.6"/><path d="M4.8 4.8a4.5 4.5 0 0 0 0 6.4M11.2 4.8a4.5 4.5 0 0 1 0 6.4M2.4 2.4a7.9 7.9 0 0 0 0 11.2M13.6 2.4a7.9 7.9 0 0 1 0 11.2"/>',
    plus: '<path d="M8 2v12M2 8h12"/>',
    minus: '<path d="M2.5 8h11"/>',
    close: '<path d="M3 3l10 10M13 3L3 13"/>',
    copy: '<rect x="5" y="5" width="9" height="9" rx="1.4"/><path d="M11 5V2.5H3.5V11H5"/>',
    check: '<path d="M2.5 8.5l3.5 3.5 7.5-8"/>',
    "arrow-right": '<path d="M2 8h12M9 3l5 5-5 5"/>',
    "arrow-up": '<path d="M8 13V3M3 8l5-5 5 5"/>',
    "arrow-down": '<path d="M8 3v10M3 8l5 5 5-5"/>',
    "arrow-left": '<path d="M14 8H2M7 3L2 8l5 5"/>',
    "chevron-up": '<path d="M3.5 10L8 5.5l4.5 4.5"/>',
    "chevron-down": '<path d="M3.5 6L8 10.5 12.5 6"/>',
    "chevron-left": '<path d="M10 3.5L5.5 8l4.5 4.5"/>',
    "chevron-right": '<path d="M6 3.5L10.5 8 6 12.5"/>',
    power: '<path d="M8 1.5v6"/><path d="M4.4 4.2a5.2 5.2 0 1 0 7.2 0"/>',
    input: '<rect x="1.5" y="2.5" width="13" height="8.5" rx="1.6"/><path d="M5.5 14h5M8 11v3"/>',
    mute: '<path d="M2.5 6H5l3-2.5v9L5 10H2.5z"/><path d="M10.5 6l3.5 4M14 6l-3.5 4"/>',
    apps: '<rect x="2" y="2" width="5" height="5" rx="1.3"/><rect x="9" y="2" width="5" height="5" rx="1.3"/><rect x="2" y="9" width="5" height="5" rx="1.3"/><rect x="9" y="9" width="5" height="5" rx="1.3"/>',
    back: '<path d="M6 2.5L2.5 6 6 9.5"/><path d="M2.5 6h6.5a4 4 0 0 1 4 4v3.5"/>',
    home: '<path d="M2.5 7.5L8 2.5l5.5 5V13.5h-4v-3.5h-3v3.5h-4z"/>',
    menu: '<path d="M2.5 4h11M2.5 8h11M2.5 12h11"/>',
    prev: '<path d="M7.5 4L3 8l4.5 4zM13 4L8.5 8 13 12z"/>',
    play: '<path d="M5 3.5l6 4.5-6 4.5zM12.5 3.5v9"/>',
    next: '<path d="M3 4l4.5 4L3 12zM8.5 4L13 8l-4.5 4z"/>',
    subs: '<rect x="1.5" y="3" width="13" height="10" rx="2"/><path d="M4.5 10h3M8.5 10h3"/>',
    wand: '<path d="M3 13l7-7"/><path d="M11 2.5l.6 1.7 1.7.6-1.7.6-.6 1.7-.6-1.7-1.7-.6 1.7-.6z"/><path d="M4 2.5l.4 1 1 .4-1 .4-.4 1-.4-1-1-.4 1-.4z"/>',
    search: '<circle cx="7" cy="7" r="4.5"/><path d="M10.5 10.5L14 14"/>',
    backspace: '<path d="M5.5 3.5H14v9H5.5L1.5 8z"/><path d="M8.5 6l3.5 4M12 6l-3.5 4"/>',
    timer: '<circle cx="8" cy="9" r="5"/><path d="M8 9V6.5M6 1.5h4M8 1.5V4"/>',
    moon: '<path d="M13.5 9.8A5.8 5.8 0 0 1 6.2 2.5a5.8 5.8 0 1 0 7.3 7.3z"/>',
    fan: '<path d="M2 5h8a2 2 0 1 0-2-2M2 8h11a2 2 0 1 1-2 2M2 11h6a2 2 0 1 1-2 2"/>',
    swing: '<path d="M3 12.5l10-9M9.5 3.5h3.5V7"/><path d="M3 8.5l3-2.7M7.5 13.5l3-2.7"/>',
    keyboard: '<rect x="1.5" y="4" width="13" height="8" rx="1.8"/><path d="M4 7h.5M6.5 7h.5M9 7h.5M11.5 7h.5M5 9.5h6"/>',
    speaker: '<path d="M2.5 6H5l3-2.5v9L5 10H2.5z"/><path d="M10.5 5.5a3.5 3.5 0 0 1 0 5M12.5 3.5a6 6 0 0 1 0 9"/>',
    mic: '<rect x="6" y="1.5" width="4" height="7.5" rx="2"/><path d="M3.5 7.5a4.5 4.5 0 0 0 9 0M8 12v2.5M5.5 14.5h5"/>',
    air: '<rect x="5.5" y="3" width="5" height="9" rx="1.5"/><path d="M2.2 5.5c1-1 2-1 3 0M13.8 5.5c-1-1-2-1-3 0M2.2 9.5c1 1 2 1 3 0M13.8 9.5c-1 1-2 1-3 0"/>',
    cast: '<rect x="1.5" y="2.5" width="13" height="9" rx="1.8"/><path d="M2.5 8.5a3.5 3.5 0 0 1 3.5 3.5M2.5 11.5a.6.6 0 0 1 .6.6"/>',
    expand: '<path d="M9.5 2.5h4v4M13.5 2.5L9 7M6.5 13.5h-4v-4M2.5 13.5L7 9"/>',
    sun: '<circle cx="8" cy="8" r="3"/><path d="M8 1.5v1.6M8 12.9v1.6M1.5 8h1.6M12.9 8h1.6M3.4 3.4l1.1 1.1M11.5 11.5l1.1 1.1M12.6 3.4l-1.1 1.1M4.5 11.5l-1.1 1.1"/>',
    monitor: '<rect x="2" y="2.5" width="12" height="8.5" rx="1.6"/><path d="M8 11v2.5M5.5 13.5h5"/>',
    archive: '<path d="M2.5 4.5h11M6 4.5V3h4v1.5M4 4.5l.6 9h6.8l.6-9"/>',
    restore: '<path d="M3 8a5 5 0 1 1 1.5 3.6"/><path d="M3 12.5V8.5h4"/>',
    signout: '<path d="M6 2H2v12h4M6.5 8H14M11 4.5L14.5 8 11 11.5"/>'
  };

  function icon(name) {
    return '<svg viewBox="0 0 16 16" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">' + (ICONS[name] || "") + "</svg>";
  }

  var KIND = {
    tv: { label: "TV", group: "TVs", icon: "tv" },
    ac: { label: "Air conditioner", group: "Air conditioners", icon: "ac" },
    laptop: { label: "Laptop", group: "Laptops", icon: "laptop" },
    ir: { label: "IR remote", group: "IR remotes", icon: "ir" }
  };

  function subFor(dev) {
    if (dev.sub) return dev.sub;
    return [dev.brand, dev.detail].filter(Boolean).join(" · ") || "Ready";
  }

  function hintFor(dev) {
    if (dev.hint) return dev.hint;
    return "";
  }

  /* ---------- Toast ---------- */

  function toast(msg) {
    var el = document.querySelector(".toast");
    if (!el) {
      el = document.createElement("div");
      el.className = "toast";
      el.setAttribute("role", "status");
      el.setAttribute("aria-live", "polite");
      document.body.appendChild(el);
    }
    el.textContent = msg;
    el.classList.add("is-on");
    clearTimeout(el._t);
    el._t = setTimeout(function () { el.classList.remove("is-on"); }, 2600);
  }

  /* ---------- Themes ---------- */

  function themeInfo(id) {
    for (var i = 0; i < THEMES.length; i++) {
      if (THEMES[i].id === id) return THEMES[i];
    }
    return THEMES[0];
  }

  function syncThemeColor(t) {
    var meta = document.querySelector('meta[name="theme-color"]');
    if (meta) meta.setAttribute("content", t.bg);
  }

  function applyTheme(theme) {
    var root = document.documentElement;
    var t = themeInfo(theme);
    root.classList.add("theme-swap");
    if (t.id !== DEFAULT_THEME) root.setAttribute("data-theme", t.id);
    else root.removeAttribute("data-theme");
    syncThemeColor(t);
    var state = load();
    state.theme = t.id;
    save(state);
    requestAnimationFrame(function () {
      requestAnimationFrame(function () { root.classList.remove("theme-swap"); });
    });
  }

  /* Keep the browser bar color in step with a saved theme on page load. */
  (function () {
    try { syncThemeColor(themeInfo(load().theme)); } catch (e) { /* ignore */ }
  })();

  /* ---------- Shell ---------- */

  function fillShell(state) {
    var i = info(state);
    var planEl = document.getElementById("planMini");
    if (planEl) {
      var detail = "";
      if (i.status === "monthly") {
        detail = '<div class="meter"><span style="width:' + i.percent + '%"></span></div>' +
          '<p class="plan-mini__sub">' + euro(i.paid) + " of €24 paid · " + euro(i.remaining) + " left</p>";
      } else if (i.status === "trial") {
        detail = '<div class="meter"><span style="width:' + i.percent + '%"></span></div>' +
          '<p class="plan-mini__sub">' + i.daysLeft + " days left</p>";
      } else if (i.status === "lifetime") {
        detail = '<p class="plan-mini__sub">Lifetime license · no ads</p>';
      } else {
        detail = '<p class="plan-mini__sub">Ads are on</p>';
      }
      planEl.innerHTML =
        '<p class="plan-mini__label">Your license</p>' +
        '<p class="plan-mini__name">' + i.label + "</p>" + detail;
    }

    var userEl = document.getElementById("userMini");
    if (userEl && state.account) {
      userEl.innerHTML =
        '<span class="avatar" aria-hidden="true">' + esc(initials(state.account.name)) + "</span>" +
        '<span class="user-mini__id"><strong>' + esc(state.account.name) + "</strong><small>" + esc(state.account.email) + "</small></span>" +
        '<button class="icon-btn" type="button" data-signout aria-label="Sign out" title="Sign out">' + icon("signout") + "</button>";
    }
  }

  function signOut() {
    var state = load();
    state.account = null;
    state.signedOut = true;
    save(state);
    location.href = IN_APP ? "../signin.html" : "signin.html";
  }

  /* Call at the top of every app page script. Returns the state, or null if redirecting. */
  function initApp(page) {
    var state = load();
    if (!state.account) {
      location.replace("../signin.html");
      return null;
    }
    document.querySelectorAll("[data-icon]").forEach(function (el) {
      el.innerHTML = icon(el.getAttribute("data-icon"));
      el.setAttribute("aria-hidden", "true");
    });
    document.querySelectorAll(".app-nav a, .app-tabs a").forEach(function (a) {
      if (a.getAttribute("data-page") === page) a.setAttribute("aria-current", "page");
      else a.removeAttribute("aria-current");
    });
    fillShell(state);
    document.querySelectorAll("[data-signout]").forEach(function (b) {
      b.addEventListener("click", signOut);
    });
    return state;
  }

  function reset() {
    try { localStorage.removeItem(KEY); } catch (e) { /* ignore */ }
    location.reload();
  }

  global.OC = {
    GOAL: GOAL,
    KEY: KEY,
    IN_APP: IN_APP,
    THEMES: THEMES,
    DEFAULT_THEME: DEFAULT_THEME,
    themeInfo: themeInfo,
    load: load,
    save: save,
    seed: seed,
    info: info,
    schedule: schedule,
    activate: activate,
    payRemaining: payRemaining,
    euro: euro,
    date: date,
    addMonths: addMonths,
    esc: esc,
    initials: initials,
    icon: icon,
    iconNames: ICONS,
    kind: KIND,
    subFor: subFor,
    hintFor: hintFor,
    toast: toast,
    applyTheme: applyTheme,
    initApp: initApp,
    fillShell: fillShell,
    signOut: signOut,
    reset: reset,
    newKey: newKey
  };
})(window);
