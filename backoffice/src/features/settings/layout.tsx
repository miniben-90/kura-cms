import { Image as ImageIcon, KeyRound, Server, Upload, User } from "@lucide/solid";
import type { ParentProps } from "solid-js";
import { SectionLayout, type NavItem } from "@/components/settings-page";

const NAV: NavItem[] = [
  { href: "/settings/admin", label: "Administrator", icon: User },
  { href: "/settings/import", label: "Import", icon: Upload },
  { href: "/settings/images", label: "Images", icon: ImageIcon },
  { href: "/settings/tokens", label: "API tokens", icon: KeyRound },
  { href: "/settings/system", label: "System", icon: Server },
];

export function SettingsLayout(props: ParentProps) {
  return (
    <SectionLayout title="Settings" root="/settings" nav={NAV}>
      {props.children}
    </SectionLayout>
  );
}
