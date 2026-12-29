import SiteHead, { THEME_COLOR, THEME_INIT } from "../../components/site-head.js";

export const viewport = {
  width: "device-width",
  initialScale: 1,
  viewportFit: "cover",
  themeColor: THEME_COLOR,
};

export default function ConsoleLayout({ children }) {
  return (
    <html lang="en">
      <body suppressHydrationWarning>
        <script dangerouslySetInnerHTML={{ __html: THEME_INIT }} />
        <SiteHead app />
        {children}
      </body>
    </html>
  );
}
