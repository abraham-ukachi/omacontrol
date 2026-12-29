import PageView from "../../../components/page-view.js";
import pages from "../../../content/pages.js";

const SLUGS = ["pricing", "download", "support", "legal", "signin", "checkout"];

export const dynamicParams = false;

export function generateStaticParams() {
  return SLUGS.map((slug) => ({ slug }));
}

export async function generateMetadata({ params }) {
  const { slug } = await params;
  return { title: pages[slug].title, description: pages[slug].description };
}

export default async function MarketingPage({ params }) {
  const { slug } = await params;
  return <PageView page={pages[slug]} />;
}
