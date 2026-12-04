import { Images } from "@lucide/solid";
import { For, Match, Show, Switch } from "solid-js";
import { Portal } from "@solidjs/web";
import { libraryDnd, type Payload } from "./dnd";

/** Stack of thumbnails: photos grabbed in the grid or items grabbed in the trash. */
function stack(p: Payload): { thumbs: string[]; count: number } | false {
  if (p.kind === "photos") return { thumbs: p.thumbs, count: p.ids.length };
  if (p.kind === "trashed" && p.thumbs.length > 0) return { thumbs: p.thumbs, count: p.photoIds.length + p.albumIds.length };
  return false;
}

/** Preview following the pointer: stack of thumbnails with their number, or album name. Dimmed outside a valid target. */
export function DragLayer() {
  const s = libraryDnd.state;
  return (
    <Show when={s()}>
      {(drag) => (
        <Portal>
          <div
            class="pointer-events-none fixed left-0 top-0 z-[80] transition-opacity"
            style={{ transform: `translate(${drag().x + 14}px, ${drag().y + 14}px)`, opacity: drag().target ? "1" : "0.55" }}
            aria-hidden="true"
          >
            <Switch>
              <Match when={stack(drag().payload)}>
                {(p) => (
                  <div class="relative size-16">
                    <For each={p().thumbs.slice(0, 3)}>
                      {(src, i) => (
                        <img
                          src={src}
                          alt=""
                          class="absolute size-14 rounded-sm border border-white/30 bg-black object-contain shadow-lg"
                          style={{ left: `${i() * 5}px`, top: `${i() * 5}px`, "z-index": String(10 - i()) }}
                        />
                      )}
                    </For>
                    <Show when={p().count > 1}>
                      <span class="absolute -right-2 -top-2 z-20 flex min-w-5 items-center justify-center rounded-full bg-primary px-1 text-[11px] font-semibold text-primary-foreground">
                        {p().count}
                      </span>
                    </Show>
                  </div>
                )}
              </Match>
              <Match when={drag().payload.kind === "album" && (drag().payload as { label: string })}>
                {(a) => (
                  <div class="flex items-center gap-1.5 rounded-md border border-primary bg-panel-2 px-2.5 py-1 text-[13px] shadow-lg">
                    <Images class="size-3.5 text-primary" /> {a().label}
                  </div>
                )}
              </Match>
              <Match when={drag().payload.kind === "trashed" && (drag().payload as { albumIds: number[] })}>
                {(t) => (
                  <div class="flex items-center gap-1.5 rounded-md border border-primary bg-panel-2 px-2.5 py-1 text-[13px] shadow-lg">
                    <Images class="size-3.5 text-primary" />{" "}
                    {t().albumIds.length > 1 ? `${t().albumIds.length} collections` : "1 collection"}
                  </div>
                )}
              </Match>
            </Switch>
          </div>
        </Portal>
      )}
    </Show>
  );
}
