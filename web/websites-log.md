# OmaControl websites log

Running log for comparing the three OmaControl website candidates and tracking the chosen one toward launch.

## Preview links — 2026-12-29

| Candidate | Stack | Source folder | Vercel project | Preview URL | Status |
| :--- | :--- | :--- | :--- | :--- | :--- |
| Classic static | Plain HTML, CSS and JavaScript | `web/site` | `omacontrol-site` | <https://omacontrol-site.vercel.app> | Live; all 14 routes returned HTTP 200 |
| Blood | Blood static site compiled to WASM islands | `web/blood/dist` | `omacontrol-blood` | <https://omacontrol-blood.vercel.app> | Live; all 14 routes returned HTTP 200 |
| Next.js | Next.js 16 static export | `web/next` | `omacontrol-next` | <https://omacontrol-next.vercel.app> | Live; all 14 routes returned HTTP 200 |

## Vercel wiring

- All three Vercel projects are connected to GitHub `abraham-ukachi/omacontrol`, production branch `main`.
- Root directories:
  - `omacontrol-site`: `web/site`
  - `omacontrol-blood`: `web/blood/dist`
  - `omacontrol-next`: `web/next` (Next.js preset)
- Pushes to `main` deploy all three projects automatically.
- These are `.vercel.app` preview URLs; no custom domain has been attached yet.

## Initial QA notes

- Every route checked on 2026-12-29 returned HTTP 200 on all three deployments: home, pricing, download, support, legal, sign in, checkout, devices, TV remote, channels, air conditioner, laptop, account and settings.
- URL shapes differ: classic and Blood use `*.html` pages, while Next.js uses trailing-slash routes such as `/pricing/` and `/app/devices/`.
- Demo state stays in the browser (`localStorage`); the classic and Next.js sites share `omacontrol.demo.v1`, while Blood uses `omacontrol.blood.v1`.
- The laptop page title reads "Oomarchy laptop" on the classic and Next.js deployments, while Blood reads "Omarchy laptop".

## Choice

- Selected site: **pending** — waiting for owner to pick Classic, Blood or Next.js.
- Chosen preview URL: pending.

## Analysis of the chosen site

To be completed after a site is selected: look and feel, navigation, content, mobile behavior, performance, accessibility, SEO, analytics and demo flows.

## Before going live

To be completed after a site is selected: launch blockers, content fixes, real links, legal pages, domain setup, analytics, monitoring and final cross-browser/mobile checks.

## History

- **2026-12-29** — Deployed Classic, Blood and Next.js previews to Vercel; verified all 14 routes on each; connected all three projects to the GitHub repo; created this log.
