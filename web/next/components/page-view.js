/* Renders one OmaControl page: the page markup (synced from web/site) and
   then its scripts, in the same order as the plain site.
   The scripts may change anything inside #oc-page; React does not hydrate
   inside a dangerouslySetInnerHTML node, so those changes are safe. */
export default function PageView({ page }) {
  return (
    <>
      <div id="oc-page" dangerouslySetInnerHTML={{ __html: page.body }} />
      {page.scripts.map((script, i) =>
        script.src ? (
          <script key={i} src={script.src} />
        ) : (
          <script key={i} dangerouslySetInnerHTML={{ __html: script.code }} />
        )
      )}
    </>
  );
}
