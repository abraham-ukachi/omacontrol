/* Shared head resources for every page: icon, fonts, CSS.
   React 19 moves these <link> tags into <head>.
   The theme restore script is rendered at the start of <body> by the layouts. */
export const THEME_INIT =
  "try{var s=JSON.parse(localStorage.getItem('omacontrol.demo.v1')||'{}');if(s.theme&&s.theme!=='ristretto')document.documentElement.dataset.theme=s.theme;}catch(e){}";

export const THEME_COLOR = "#2c2525";

export default function SiteHead({ app = false }) {
  return (
    <>
      <link rel="icon" type="image/png" href="/assets/omacontrol-icon.png" />
      <link
        rel="preload"
        href="/assets/fonts/geist-latin.woff2"
        as="font"
        type="font/woff2"
        crossOrigin="anonymous"
      />
      <link
        rel="preload"
        href="/assets/fonts/jetbrains-mono-latin.woff2"
        as="font"
        type="font/woff2"
        crossOrigin="anonymous"
      />
      <link rel="stylesheet" href="/styles.css" />
      {app ? <link rel="stylesheet" href="/app.css" /> : null}
    </>
  );
}
