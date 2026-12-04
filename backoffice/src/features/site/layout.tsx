import { ArrowRightLeft, FileText, Globe, Palette, Search } from "@lucide/solid";
import type { ParentProps } from "solid-js";
import { SectionLayout } from "@/components/settings-page";

const NAV = [
  { href: "/site/site", label: "Site publication", icon: Globe },
  { href: "/site/seo", label: "SEO", icon: Search },
  { href: "/site/themes", label: "Themes", icon: Palette },
  { href: "/site/redirects", label: "Redirects", icon: ArrowRightLeft },
  { href: "/site/code", label: "Code and resources", icon: FileText },
];

export function SiteLayout(props: ParentProps) {
  return (
    <SectionLayout title="Site" root="/site" nav={NAV}>
      {props.children}
    </SectionLayout>
  );
}
