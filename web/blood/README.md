# OmaControl — Blood version

This folder holds the OmaControl site built with the [Blood](https://bloodlang.io) language.
The plain HTML/CSS/JS site is in [`../site`](../site). The Blood site has 15 pages (home,
pricing, download, support, about, legal, sign-in, checkout and seven demo app screens),
the 23 Omarchy themes (Ristretto is the default), and the demo flows: pricing, checkout,
sign in, devices (with archive/restore and the Add-a-device sheet), TV remote, channels,
AC, laptop, account and settings (theme, language, host, updates and about sheets).

## Layout

| Path | Package | What it does |
| --- | --- | --- |
| `core/` | `oc_core` | Theme list, dates, JSON state, license math and helpers. |
| `island/` | `omacontrol_island` | Shared WASM UI module for the pricing, checkout, sign-in and console islands. |
| `build/` | `omacontrol_web` | Native static site builder. It renders the pages, hashes the CSS/JS/WASM, and adds each island's server-rendered state. |
| `vendor/` | — | Vendored [blood-web](vendor/web) builder and `web_build` helper, with its license. |
| `js/blood-dom.min.js` | — | blood-web browser runtime. |
| `public/` | — | Icon and fonts copied into `dist/assets/`. |
| `fx/` | — | ASCII sky art (`far.txt`, `mid.txt`, `near.txt`) that `build/` puts into the marketing pages. |
| `site-controls.js`, `site-controls.css` | — | Quick controls under the site header (or at the top of the sign-in page): account / sign in, 10 languages, 23 themes. Shared state with the demo app. `site-controls.js` also translates every marketing page, its title and meta description into the 10 languages. |
| `app-i18n.js` | — | Translates all seven demo app screens (labels, dialogs, toasts, aria labels) into the same 10 languages. Language is shared with the quick bar. It also updates the demo About sheet to match the site About page and shows the current version (0.14.7). |
| `dist/` | — | Built site. Serve this folder. |
| `target/` | — | Local build output (ignored by git). |

## Requirements

- Blood toolchain **0.0.26** (`blood` on `PATH`, with LLVM 18 libraries available).
- A static file server to view the result.

## Build

Run these commands from this folder (`web/blood`):

```sh
blood check

blood build omacontrol_island.root -o target/omacontrol.wasm \
  --emit cdylib --target wasm32-unknown-unknown --opt z

blood build omacontrol_web.main -o target/omacontrol-web-build
rm -rf dist && ./target/omacontrol-web-build dist
cp vercel.json site-controls.js site-controls.css app-i18n.js dist/
```

The last two commands write all 15 pages and the hashed assets to `dist/`, then copy
`vercel.json` and the quick controls into it. `vercel.json` redirects trailing-slash
URLs (for example `/pricing/` and `/app/devices/`) to the matching `.html` page.

## Run

```sh
python3 -m http.server 8080 --directory web/blood/dist
```

Then open <http://localhost:8080>.

## Notes

- The UI is written in Blood and compiled to one WASM module
  (`assets/omacontrol.*.wasm`). Interactive pages need JavaScript and WASM.
- Marketing pages (`/`, `/pricing.html`, `/download.html`, `/support.html`, `/about.html`,
  `/legal.html`, `/checkout.html`, `/signin.html`) include a small hidden theme island so the
  saved theme is restored from `localStorage`.
- `site-controls.js` watches the page and re-translates it when an island re-renders, so
  dynamic text (pricing slider summary, payment schedule, errors, checkout success) follows
  the chosen language. Dates use `Intl.DateTimeFormat`.
- The scroll effects are CSS only: scroll-driven animations (`animation-timeline`) move
  the ASCII sky and the home app showcase. Browsers without scroll timelines show the
  static layout. The plain site injects the same markup with `../site/fx.js`.
- The Blood site stores demo data under `omacontrol.blood.v1`. The plain site uses
  `omacontrol.demo.v1`, so the two sites do not share demo data.
- Sign-in submits a plain GET form to `app/devices.html`. The URL can end with a bare `?`.
- Demo mode only: any email and 4+ character password work. Nothing is sent to a server.
