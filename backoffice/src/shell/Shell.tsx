import { useLocation } from "@solidjs/router";
import { ChevronDown, ExternalLink, LogOut, Menu } from "@lucide/solid";
import { Logo } from "@/components/ui/logo";
import { createSignal, For, onFlush, type ParentProps } from "solid-js";
import { logout, meQuery } from "@/api/account";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { Sheet, SheetContent } from "@/components/ui/sheet";
import { appPath, appHref } from "@/lib/path";
import { cn } from "@/lib/utils";

const NAV = [
  { href: "/library", label: "Library" },
  { href: "/text", label: "Texts" },
  { href: "/site", label: "Site" },
  { href: "/settings", label: "Settings" },
];

/**
 * Top bar shared by every section; the section content takes the rest of the height. On a phone (below `md`), the
 * sections, the site link and the account go into a menu (a sheet opened by ☰) and the bar shows the current section.
 */
export function Shell(props: ParentProps) {
  const location = useLocation();
  const me = meQuery();
  const section = (href: string) => {
    const path = appPath(location.pathname);
    return path === href || path.startsWith(`${href}/`);
  };
  const current = () => NAV.find((item) => section(item.href))?.label ?? "";
  const [menu, setMenu] = createSignal(false);
  // Closed right away, even while the link's navigation is in progress.
  const closeMenu = () => onFlush(() => setMenu(false));

  return (
    <div class="flex h-full flex-col bg-background">
      <header class="flex h-[54px] shrink-0 items-center gap-3 border-b border-border bg-panel px-2 md:gap-6 md:px-4">
        <button
          type="button"
          class="flex size-10 items-center justify-center rounded-md text-muted-foreground hover:text-foreground md:hidden"
          aria-label="Menu"
          aria-expanded={menu() ? "true" : "false"}
          onClick={() => setMenu(true)}
        >
          <Menu class="size-5" />
        </button>
        <a href={appHref("/library")} class="flex items-center gap-2 text-foreground" aria-label="kura-cms">
          <span class="flex size-8 items-center justify-center rounded-md bg-black">
            <Logo class="size-5 fill-primary" />
          </span>
        </a>
        <span class="truncate text-[15px] font-medium md:hidden" data-testid="shell-section">
          {current()}
        </span>
        <nav class="hidden items-center gap-1 md:flex" aria-label="Sections">
          <For each={NAV}>
            {(item) => (
              <a
                href={appHref(item.href)}
                class={cn(
                  "rounded-md px-3 py-1.5 text-[13px] transition-colors",
                  section(item.href) ? "font-semibold text-foreground" : "text-muted-foreground hover:text-foreground",
                )}
                aria-current={section(item.href) ? "page" : undefined}
              >
                {item.label}
              </a>
            )}
          </For>
        </nav>
        <div class="ml-auto hidden items-center gap-4 md:flex">
          <a
            href="/"
            target="_blank"
            rel="noopener"
            class="flex items-center gap-1.5 text-[13px] text-muted-foreground hover:text-foreground"
          >
            View the site <ExternalLink class="size-3.5" />
          </a>
          <DropdownMenu placement="bottom-end">
            <DropdownMenuTrigger
              class="flex items-center gap-1 rounded-md px-2 py-1.5 text-[13px] text-muted-foreground hover:text-foreground"
              aria-label="Account"
            >
              {me.data?.first_name ?? me.data?.email ?? "Account"} <ChevronDown class="size-3.5" />
            </DropdownMenuTrigger>
            <DropdownMenuContent>
              <DropdownMenuLabel>{me.data?.email ?? ""}</DropdownMenuLabel>
              <DropdownMenuSeparator />
              <DropdownMenuItem onSelect={logout}>
                <LogOut /> Log out
              </DropdownMenuItem>
            </DropdownMenuContent>
          </DropdownMenu>
        </div>
      </header>
      <div class="min-h-0 flex-1">{props.children}</div>

      <Sheet open={menu()} onOpenChange={setMenu}>
        <SheetContent side="left" title="kura-cms">
          <nav class="space-y-0.5 p-2" aria-label="Sections">
            <For each={NAV}>
              {(item) => (
                <a
                  href={appHref(item.href)}
                  class={cn(
                    "flex h-11 items-center rounded-md px-3 text-[15px] transition-colors hover:bg-accent/50",
                    section(item.href) ? "font-semibold text-foreground" : "text-foreground/80",
                  )}
                  aria-current={section(item.href) ? "page" : undefined}
                  onClick={closeMenu}
                >
                  {item.label}
                </a>
              )}
            </For>
          </nav>
          <div class="space-y-0.5 border-t border-border p-2">
            <a
              href="/"
              target="_blank"
              rel="noopener"
              class="flex h-11 items-center gap-2 rounded-md px-3 text-[15px] text-foreground/80 hover:bg-accent/50"
              onClick={closeMenu}
            >
              View the site <ExternalLink class="size-4" />
            </a>
            <p class="truncate px-3 pt-2 text-xs text-muted-foreground">{me.data?.email ?? ""}</p>
            <button
              type="button"
              class="flex h-11 w-full items-center gap-2 rounded-md px-3 text-[15px] text-foreground/80 hover:bg-accent/50"
              onClick={() => void logout()}
            >
              <LogOut class="size-4" /> Log out
            </button>
          </div>
        </SheetContent>
      </Sheet>
    </div>
  );
}
