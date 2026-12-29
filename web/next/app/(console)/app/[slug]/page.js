import PageView from "../../../../components/page-view.js";
import pages from "../../../../content/pages.js";

const SLUGS = ["devices", "remote", "channels", "ac", "laptop", "account", "settings"];

export const dynamicParams = false;

export function generateStaticParams() {
  return SLUGS.map((slug) => ({ slug }));
}

export async function generateMetadata({ params }) {
  const { slug } = await params;
  const page = pages[`app/${slug}`];
  return { title: page.title, description: page.description };
}

export default async function ConsolePage({ params }) {
  const { slug } = await params;
  return <PageView page={pages[`app/${slug}`]} />;
}
