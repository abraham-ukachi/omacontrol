import PageView from "../../components/page-view.js";
import pages from "../../content/pages.js";

export const metadata = {
  title: pages.index.title,
  description: pages.index.description,
};

export default function HomePage() {
  return <PageView page={pages.index} />;
}
