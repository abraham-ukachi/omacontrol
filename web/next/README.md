# OmaControl — Next.js version

This folder holds the Next.js version of the OmaControl site. It has the same 14 pages
and the same look and behavior as the plain site in [`../site`](../site). It is a
static export (`output: "export"`), so it deploys to Vercel with no server.

## Routes

| Page | Route |
| --- | --- |
| Home | `/` |
| Pricing | `/pricing/` |
| Download | `/download/` |
| Support | `/support/` |
| Legal | `/legal/` |
| Sign in | `/signin/` |
| Checkout | `/checkout/` |
| Devices | `/app/devices/` |
| TV remote | `/app/remote/` |
| Channels | `/app/channels/` |
| Air conditioner | `/app/ac/` |
| Oomarchy laptop | `/app/laptop/` |
| Account & license | `/app/account/` |
| Settings | `/app/settings/` |

## How it works

- `web/site` stays the source for the page markup, CSS and scripts.
- `scripts/sync-from-site.mjs` copies them into this app:
  - `content/pages.js` holds each page's title, description, body markup and scripts.
  - `public/` gets `styles.css`, `app.css`, `oc.js`, `app.js`, `fx.js` and `assets/`.
  - Links are rewritten from `*.html` files to the routes above.
  - `fx.js` mounts the ASCII sky inside `#oc-page` (the page wrapper) instead of `<body>`,
    so it does not touch React's own nodes.
- `app/(marketing)/` has the root layout for the marketing pages. `app/(console)/` has the
  root layout for the `/app/*` pages (it also loads `app.css`).
- `components/page-view.js` renders a page's markup and then runs its scripts, in the
  same order as the plain site.

## Commands

Run these from this folder (`web/next`):

```sh
npm install      # first time only
npm run sync     # after any change in ../site
npm run dev      # local dev server on http://localhost:3000
npm run build    # static export into out/
```

Serve the built site with any static file server that maps folders to `index.html`,
for example `python3 -m http.server 8080 --directory out`.

## Deploy to Vercel

This project is a static export. Vercel builds it with `next build` and serves `out/`.
With the Vercel CLI and a token in the `VERCEL_TOKEN` environment variable:

```sh
vercel deploy --prod --project omacontrol-next --create-if-missing
```

To deploy all three OmaControl sites (plain, Blood and Next.js), run
[`../deploy-vercel.sh`](../deploy-vercel.sh) from `web/` with `VERCEL_TOKEN` set.

## Demo data

Demo state uses the same `localStorage` key as the plain site: `omacontrol.demo.v1`.
Nothing is sent to a server.
