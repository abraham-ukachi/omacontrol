# OmaControl websites log

Running log for comparing the three OmaControl website candidates and tracking the chosen one toward launch.

## Live site — 2026-12-29

| Candidate | Stack | Source folder | Vercel project | URL | Status |
| :--- | :--- | :--- | :--- | :--- | :--- |
| Blood | Blood static site compiled to WASM islands | `web/blood/dist` | `omacontrol` | <https://omacontrol.vercel.app> | Live; main site |
| Classic static | Plain HTML, CSS and JavaScript | `web/site` | removed | — | Vercel project deleted |
| Next.js | Next.js 16 static export | `web/next` | removed | — | Vercel project deleted |

## Vercel wiring

- The Vercel project `omacontrol` is connected to GitHub `abraham-ukachi/omacontrol`, production branch `main`.
- Root directory: `web/blood/dist`.
- Pushes to `main` deploy the Blood site automatically.
- `web/blood/dist/vercel.json` redirects trailing-slash URLs (for example `/pricing/`, `/app/devices/`)
  to the matching `.html` page. Copy `web/blood/vercel.json` into `dist/` after each Blood build.

## Initial QA notes

- Every route checked on 2026-12-29 returned HTTP 200 on all three deployments: home, pricing, download, support, legal, sign in, checkout, devices, TV remote, channels, air conditioner, laptop, account and settings.
- URL shapes differ: classic and Blood use `*.html` pages, while Next.js uses trailing-slash routes such as `/pricing/` and `/app/devices/`.
- Demo state stays in the browser (`localStorage`); the classic and Next.js sites share `omacontrol.demo.v1`, while Blood uses `omacontrol.blood.v1`.
- The laptop page title reads "Oomarchy laptop" on the classic and Next.js deployments, while Blood reads "Omarchy laptop".

## Choice

- Selected site: **Blood**.
- Chosen URL: <https://omacontrol.vercel.app>.
- The `omacontrol-site` and `omacontrol-next` Vercel projects were deleted.
- The Blood project was renamed from `omacontrol-blood` to `omacontrol`.

## Analysis of the chosen site

To be completed: look and feel, navigation, content, mobile behavior, performance, accessibility, SEO, analytics and demo flows.

## Before going live

To be completed: launch blockers, content fixes, real links, legal pages, domain setup, analytics, monitoring and final cross-browser/mobile checks.

## History

- **2026-12-29** — Deployed Classic, Blood and Next.js previews to Vercel; verified all 14 routes on each; connected all three projects to the GitHub repo; created this log.
- **2026-12-29** — Chose Blood as the main site; renamed its Vercel project to `omacontrol`; deleted the Classic and Next.js Vercel projects; added trailing-slash redirects to Blood.
