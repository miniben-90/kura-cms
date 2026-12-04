import { ChevronDown, CircleAlert, CircleCheck, Loader2, X } from "@lucide/solid";
import { createEffect, createMemo, createSignal, For, Match, Show, Switch } from "solid-js";
import { Progress } from "@/components/ui/progress";
import { formatBytes } from "@/lib/dates";
import { cn, aria } from "@/lib/utils";
import { uploads } from "./uploads";
import { plural } from "@/lib/text";

/** Floating upload progress panel (above the bottom bar, next to the left column: it hides neither "+" nor the controls) (import through the dialog, by dropping on the grid or on an album). */
export function UploadTray() {
  const items = uploads.items;
  const [collapsed, setCollapsed] = createSignal(false);
  const active = createMemo(() => items().some((i) => i.status === "waiting" || i.status === "uploading"));
  const done = () => items().filter((i) => i.status === "done").length;
  const failed = () => items().filter((i) => i.status === "error").length;
  const overall = () => (items().length ? (items().reduce((s, i) => s + i.progress, 0) / items().length) * 100 : 0);

  // Everything went fine: the panel tucks itself away after a few seconds (never on error).
  createEffect(
    () => !active() && items().length > 0 && failed() === 0,
    (allDone) => {
      if (!allDone) return;
      const timer = setTimeout(uploads.dismiss, 6000);
      return () => clearTimeout(timer);
    },
  );
  createEffect(active, (a) => {
    if (a) setCollapsed(false);
  });

  return (
    <Show when={items().length > 0}>
      <section
        class="fixed bottom-[66px] left-[252px] z-[65] w-80 overflow-hidden rounded-lg border border-border bg-panel-2 shadow-2xl"
        aria-label="Uploads in progress"
      >
        <header class="flex items-center gap-2 px-3 py-2">
          <Switch>
            <Match when={active()}>
              <Loader2 class="size-4 shrink-0 animate-spin text-primary" />
            </Match>
            <Match when={failed() > 0}>
              <CircleAlert class="size-4 shrink-0 text-destructive" />
            </Match>
            <Match when={true}>
              <CircleCheck class="size-4 shrink-0 text-emerald-500" />
            </Match>
          </Switch>
          <span class="flex-1 text-[13px] font-medium" aria-live="polite">
            {active()
              ? `Import: ${done() + failed()} of ${items().length}`
              : failed()
                ? `${done()} imported, ${failed()} rejected`
                : `${plural(done(), "photo")} imported`}
          </span>
          <button
            class="text-muted-foreground hover:text-foreground"
            onClick={() => setCollapsed(!collapsed())}
            aria-label={collapsed() ? "Expand" : "Collapse"}
            aria-expanded={aria(!collapsed())}
          >
            <span class={cn("inline-flex transition-transform", collapsed() && "rotate-180")}>
              <ChevronDown class="size-4" />
            </span>
          </button>
          <Show
            when={active()}
            fallback={
              <button class="text-muted-foreground hover:text-foreground" onClick={uploads.dismiss} aria-label="Close">
                <X class="size-4" />
              </button>
            }
          >
            <button class="text-xs text-muted-foreground hover:text-destructive" onClick={uploads.cancel}>
              Cancel
            </button>
          </Show>
        </header>
        <Progress class="px-3 pb-2" value={overall()} tone={active() ? "default" : failed() ? "error" : "done"} />
        <Show when={!collapsed()}>
          <ul class="max-h-60 space-y-0.5 overflow-y-auto border-t border-border px-2 py-1.5 text-xs" aria-label="Files">
            <For each={items()} keyed={(i) => i.id}>
              {(i) => (
                <li class="rounded px-1.5 py-1">
                  <div class="flex items-center gap-2">
                    <span class="min-w-0 flex-1 truncate">{i().file.name}</span>
                    <Show when={i().label}>
                      <span class="max-w-24 truncate text-muted-foreground">→ {i().label}</span>
                    </Show>
                    <span class="shrink-0 text-muted-foreground">{formatBytes(i().file.size)}</span>
                    <Switch>
                      <Match when={i().status === "done"}>
                        <CircleCheck class="size-3.5 shrink-0 text-emerald-500" aria-label="Imported" />
                      </Match>
                      <Match when={i().status === "error"}>
                        <CircleAlert class="size-3.5 shrink-0 text-destructive" aria-label="Rejected" />
                      </Match>
                      <Match when={i().status === "uploading"}>
                        <Loader2 class="size-3.5 shrink-0 animate-spin text-primary" aria-label="Uploading" />
                      </Match>
                    </Switch>
                  </div>
                  <Show when={i().status === "uploading"}>
                    <Progress class="mt-1" value={i().progress * 100} />
                  </Show>
                  <Show when={i().status === "error"}>
                    <p class="mt-0.5 text-destructive">{i().error}</p>
                  </Show>
                </li>
              )}
            </For>
          </ul>
        </Show>
      </section>
    </Show>
  );
}
