/** Building blocks of the section screens (Settings, Site): navigation column, page, rows, save bar. */
import { useLocation } from "@solidjs/router";
import { ChevronLeft, Loader2 } from "@lucide/solid";
import { For, Show, type ParentProps } from "solid-js";
import { Button } from "@/components/ui/button";
import { appPath, appHref } from "@/lib/path";
import { cn } from "@/lib/utils";
import { dynamic, type JSX } from "@solidjs/web";

export interface NavItem {
  href: string;
  label: string;
  icon: (props: { class?: string }) => JSX.Element;
}

/**
 * Navigation column of a section (as in Koken), then the chosen page. On a phone (below `md`) one of the two at a time:
 * the section's address (`root`) shows the menu as a page, and every page starts with a link back to it.
 */
export function SectionLayout(props: ParentProps<{ title: string; root: string; nav: NavItem[] }>) {
  const location = useLocation();
  const current = () => appPath(location.pathname).replace(/\/+$/, "");
  const atRoot = () => current() === props.root;
  return (
    <div class="h-full md:grid md:grid-cols-[230px_minmax(0,1fr)]">
      <aside
        class={cn("h-full min-h-0 flex-col bg-panel md:flex md:border-r md:border-border", atRoot() ? "flex" : "hidden")}
        aria-label={props.title}
      >
        <div class="hidden h-[46px] shrink-0 items-center border-b border-border px-4 text-[13px] font-medium md:flex">{props.title}</div>
        <nav class="space-y-0.5 p-2">
          <For each={props.nav} keyed={(item) => item.href}>
            {(item) => {
              // `dynamic`: the icon is read from the accessor (reading `item()` here, outside JSX, is untracked).
              const Icon = dynamic(() => item().icon);
              const active = () => current() === item().href;
              return (
                <a
                  href={appHref(item().href)}
                  class={cn(
                    "flex h-11 items-center gap-2.5 rounded-md px-3 text-[15px] transition-colors hover:bg-accent/50 md:h-auto md:py-1.5 md:text-[13px]",
                    active() ? "font-semibold text-foreground" : "text-foreground/80",
                  )}
                  aria-current={active() ? "page" : undefined}
                >
                  {/* Constant icon props, color on a wrapper (lucide rebuilds its nodes on any prop change). */}
                  <span class={cn("inline-flex", active() ? "text-primary" : "text-muted-foreground")}>
                    <Icon class="size-4" />
                  </span>
                  {item().label}
                </a>
              );
            }}
          </For>
        </nav>
      </aside>
      {/* scroll-pb: a field reached by Tab (or scrolled to) stays above the sticky save bar (WCAG 2.4.11). */}
      <main class={cn("h-full min-h-0 scroll-pb-24 overflow-y-auto md:block", atRoot() ? "hidden" : "block")}>
        <a
          href={appHref(props.root)}
          class="flex h-11 items-center gap-1 border-b border-border px-2 text-[15px] text-muted-foreground hover:text-foreground md:hidden"
        >
          <ChevronLeft class="size-5" /> {props.title}
        </a>
        {props.children}
      </main>
    </div>
  );
}

/** A settings page: title, introduction, rows, then the save bar. */
export function SettingsPage(props: ParentProps<{ title: string; intro: string }>) {
  return (
    <div class="mx-auto max-w-3xl px-4 py-6 md:px-8 md:py-8">
      <h1 class="text-2xl font-medium">{props.title}</h1>
      <p class="mt-2 text-muted-foreground">{props.intro}</p>
      <div class="mt-8 space-y-7">{props.children}</div>
    </div>
  );
}

/** A row: label on the left, control and explanation on the right. */
export function SettingRow(props: { label: string; help?: JSX.Element; for?: string; children: JSX.Element }) {
  return (
    <div class="grid gap-y-1.5 md:grid-cols-[190px_minmax(0,1fr)] md:gap-x-6">
      <label for={props.for} class="text-[13px] font-medium md:pt-1.5">
        {props.label}
      </label>
      <div class="min-w-0 space-y-1.5">
        {props.children}
        <Show when={props.help}>
          <p class="text-xs leading-relaxed text-muted-foreground">{props.help}</p>
        </Show>
      </div>
    </div>
  );
}

export function SaveBar(props: { dirty: boolean; saving: boolean; error?: string | null; onSave: () => void; label?: string }) {
  return (
    <div class="sticky bottom-0 -mx-4 mt-10 flex items-center gap-4 border-t border-border bg-background/95 px-4 py-3 backdrop-blur md:-mx-8 md:px-8 md:py-4">
      <Button disabled={!props.dirty || props.saving} onClick={props.onSave}>
        <Show when={props.saving}>
          <Loader2 class="animate-spin" />
        </Show>
        {props.label ?? "Save"}
      </Button>
      <Show when={props.error} fallback={<span class="text-xs text-muted-foreground">{props.dirty ? "Unsaved changes" : ""}</span>}>
        <p class="text-[13px] text-destructive" role="alert">
          {props.error}
        </p>
      </Show>
    </div>
  );
}

export function Loading(props: { failed?: boolean }) {
  return (
    <p class={cn("p-8 text-center", props.failed ? "text-destructive" : "text-muted-foreground")}>
      {props.failed ? "Could not load the settings." : "Loading…"}
    </p>
  );
}
