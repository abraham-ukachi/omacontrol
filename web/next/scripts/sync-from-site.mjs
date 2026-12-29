#!/usr/bin/env node
/* Copies the plain site (web/site) into this Next.js app.
   It writes content/pages.js (page markup + scripts + titles) and refreshes
   public/ (CSS, JS, icon, fonts). Page links are rewritten from *.html files
   to the Next.js routes (/pricing/, /app/devices/, ...).

   Run it after any change to web/site:
     npm run sync
*/
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const root = path.resolve(here, "..");
const siteDir = path.resolve(root, "../site");
const contentDir = path.join(root, "content");
const publicDir = path.join(root, "public");

/* Source HTML file (relative to web/site) -> Next.js route. */
const ROUTES = {
  "index.html": "/",
  "pricing.html": "/pricing/",
  "download.html": "/download/",
  "support.html": "/support/",
  "legal.html": "/legal/",
  "signin.html": "/signin/",
  "checkout.html": "/checkout/",
  "app/devices.html": "/app/devices/",
  "app/remote.html": "/app/remote/",
  "app/channels.html": "/app/channels/",
  "app/ac.html": "/app/ac/",
  "app/laptop.html": "/app/laptop/",
  "app/account.html": "/app/account/",
  "app/settings.html": "/app/settings/",
};

/* Files copied to public/ at the site root. */
const ROOT_FILES = ["styles.css", "app.css", "oc.js", "app.js", "fx.js"];

function pageKey(rel) {
  return rel === "index.html" ? "index" : rel.replace(/\.html$/, "");
}

function decodeEntities(text) {
  return text
    .replace(/&amp;/g, "&")
    .replace(/&lt;/g, "<")
    .replace(/&gt;/g, ">")
    .replace(/&quot;/g, '"')
    .replace(/&#39;|&#x27;/g, "'")
    .replace(/&mdash;/g, "\u2014")
    .replace(/&middot;/g, "\u00b7")
    .replace(/&nbsp;/g, " ");
}

/* Rewrite a relative URL found in `fromRel` to its Next.js path.
   Returns null when the value must stay as it is. */
function resolveTarget(fromRel, value) {
  if (!value) return null;
  if (/^(?:[a-z][a-z0-9+.-]*:|\/\/|#|\/)/i.test(value)) return null;

  const m = value.match(/^([^?#]*)(.*)$/);
  const file = m[1];
  const suffix = m[2] || "";
  if (!file) return null;

  const resolved = path.posix.normalize(
    path.posix.join(path.posix.dirname(fromRel), file)
  );
  if (ROUTES[resolved]) return ROUTES[resolved] + suffix;
  if (resolved.startsWith("assets/")) return "/" + resolved + suffix;
  if (ROOT_FILES.includes(resolved)) return "/" + resolved + suffix;
  return null;
}

function rewriteAttrs(html, fromRel) {
  return html.replace(/\b(href|src|action)="([^"]*)"/g, (all, attr, value) => {
    const next = resolveTarget(fromRel, value);
    return next === null ? all : `${attr}="${next}"`;
  });
}

/* Links live in strings too: "ac.html?id=" and '<a href="devices.html">'. */
function rewriteScriptCode(code, fromRel) {
  return code.replace(
    /(?:\.\.?\/)?(?:[a-z0-9_-]+\/)*[a-z0-9_-]+\.html\b/g,
    (match) => resolveTarget(fromRel, match) ?? match
  );
}

function patchPublicJs(name, code) {
  if (name === "oc.js") {
    return code
      .split('"../signin.html"')
      .join('"/signin/"')
      .split('"signin.html"')
      .join('"/signin/"');
  }
  if (name === "app.js") {
    return code
      .split('"checkout.html?plan=lifetime"')
      .join('"/checkout/?plan=lifetime"')
      .split('"checkout.html?plan=monthly&m="')
      .join('"/checkout/?plan=monthly&m="');
  }
  if (name === "fx.js") {
    /* Mount the sky inside the page wrapper (#oc-page, see page-view.js) so it
       does not touch React's own children of <body> (that breaks hydration). */
    return code.replace(
      "document.body.insertBefore(root, document.body.firstChild);",
      'var host = document.getElementById("oc-page") || document.body;\n    host.insertBefore(root, host.firstChild);'
    );
  }
  return code;
}

function readPage(rel) {
  const html = fs.readFileSync(path.join(siteDir, rel), "utf8");

  const title = decodeEntities(
    ((html.match(/<title>([\s\S]*?)<\/title>/i) || [])[1] || "").trim()
  );
  const description = decodeEntities(
    ((html.match(/<meta\s+name="description"\s+content="([^"]*)"/i) || [])[1] || "").trim()
  );

  const scripts = [];
  const scriptRe = /<script\b([^>]*)>([\s\S]*?)<\/script>/gi;
  let m;
  while ((m = scriptRe.exec(html))) {
    const attrs = m[1];
    const code = m[2];
    const src = (attrs.match(/\bsrc="([^"]+)"/) || [])[1];

    if (src) {
      scripts.push({ src: resolveTarget(rel, src) ?? "/" + src });
    } else if (code.includes("dataset.theme")) {
      /* Theme restore script: it lives in components/site-head.js. */
    } else if (code.trim()) {
      scripts.push({ code: rewriteScriptCode(code.trim(), rel) });
    }
  }

  let body = (html.match(/<body[^>]*>([\s\S]*?)<\/body>/i) || [])[1] || "";
  body = body.replace(/<script\b[^>]*>[\s\S]*?<\/script>\s*/gi, "");
  body = rewriteAttrs(body, rel).trim();

  return {
    route: ROUTES[rel],
    title,
    description,
    body,
    scripts,
  };
}

/* 1. content/pages.js */
const pages = {};
for (const rel of Object.keys(ROUTES)) {
  pages[pageKey(rel)] = readPage(rel);
}
fs.mkdirSync(contentDir, { recursive: true });
fs.writeFileSync(
  path.join(contentDir, "pages.js"),
  "/* Generated by scripts/sync-from-site.mjs from web/site. Do not edit. */\n" +
    "const pages = " +
    JSON.stringify(pages, null, 2) +
    ";\n\nexport default pages;\n"
);

/* 2. public/ */
fs.rmSync(publicDir, { recursive: true, force: true });
fs.mkdirSync(publicDir, { recursive: true });
fs.cpSync(path.join(siteDir, "assets"), path.join(publicDir, "assets"), {
  recursive: true,
});
for (const name of ROOT_FILES) {
  const code = fs.readFileSync(path.join(siteDir, name), "utf8");
  fs.writeFileSync(path.join(publicDir, name), patchPublicJs(name, code));
}

console.log(
  `Synced ${Object.keys(pages).length} pages and ${ROOT_FILES.length + 1} asset groups into web/next.`
);
