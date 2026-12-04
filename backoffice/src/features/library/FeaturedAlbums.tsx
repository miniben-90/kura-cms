import { ChevronLeft, ChevronRight, Images } from "@lucide/solid";
import { For, Show } from "solid-js";
import type { Album } from "@/api/client";
import { createDnd } from "@/lib/dnd";
import { appHref } from "@/lib/path";
import { aria, cn } from "@/lib/utils";
import { viewPath } from "./model";

/** Where a dragged album would go: just before `beforeId` (`null`: at the end); `anchorId`/`side` draw the indicator. */
interface Slot {
  beforeId: number | null;
  anchorId: number;
  side: "before" | "after";
}

/** Slot under the pointer: left half of a card = before it, right half = before the next one (not the dragged one). */
export function featuredSlot(dragged: number, under: Element | null, x: number): Slot | null {
  const card = under?.closest<HTMLElement>("[data-featured-album]");
  if (!card) return null;
  const id = Number(card.dataset.featuredAlbum);
  if (id === dragged) return null;
  const r = card.getBoundingClientRect();
  if (x < r.left + r.width / 2) return { beforeId: id, anchorId: id, side: "before" };
  let next = card.nextElementSibling as HTMLElement | null;
  while (next && Number(next.dataset.featuredAlbum) === dragged) next = next.nextElementSibling as HTMLElement | null;
  return { beforeId: next ? Number(next.dataset.featuredAlbum) : null, anchorId: id, side: "after" };
}

/**
 * "Featured albums" view: the featured albums in the order of the site (home, /featured). Drag a card (pointer
 * events, `lib/dnd.ts`) or use the arrows (keyboard) to change it; `onMove` saves.
 */
export function FeaturedAlbums(props: { albums: Album[]; onMove: (id: number, beforeId: number | null) => void }) {
  const dnd = createDnd<number, Slot>({
    resolve: (dragged, under, x) => featuredSlot(dragged, under, x),
    onDrop: (dragged, slot) => props.onMove(dragged, slot.beforeId),
  });
  const slot = () => dnd.state()?.target ?? null;
  const dragged = () => dnd.state()?.payload ?? null;

  return (
    <div class="p-5">
      <Show
        when={props.albums.length > 0}
        fallback={<p class="text-muted-foreground">No featured albums. Mark an album as "featured" to find it here.</p>}
      >
        <p class="mb-3 text-xs text-muted-foreground">
          Order of the site (home, featured page): drag a card or use the arrows to change it.
        </p>
        <ol class="grid grid-cols-[repeat(auto-fill,minmax(200px,1fr))] gap-3" data-testid="featured-albums">
          <For each={props.albums} keyed={(a) => a.id}>
            {(a, i) => (
              <li
                data-featured-album={a().id}
                class={cn(
                  "relative flex items-center rounded-md border border-border bg-panel",
                  dragged() === a().id && "opacity-40",
                  slot()?.anchorId === a().id &&
                    (slot()?.side === "before" ? "shadow-[-3px_0_0_var(--primary)]" : "shadow-[3px_0_0_var(--primary)]"),
                )}
                onPointerDown={(e) => dnd.begin(e, () => a().id)}
              >
                <a
                  href={appHref(viewPath({ kind: "album", id: a().id }))}
                  draggable="false"
                  onDragStart={(e) => e.preventDefault()}
                  class="flex min-w-0 flex-1 items-center gap-2 px-3 py-3 hover:bg-accent"
                >
                  <Images class="size-4 shrink-0 text-primary" /> <span class="truncate">{a().title || "Untitled"}</span>
                </a>
                <span class="flex shrink-0 pr-1">
                  <button
                    class="flex size-7 items-center justify-center rounded text-muted-foreground hover:bg-accent hover:text-foreground disabled:opacity-30"
                    aria-label={`Move "${a().title || "Untitled"}" earlier`}
                    disabled={i() === 0}
                    aria-disabled={aria(i() === 0)}
                    onPointerDown={(e) => e.stopPropagation()}
                    onClick={() => props.onMove(a().id, props.albums[i() - 1]?.id ?? null)}
                  >
                    <ChevronLeft class="size-4" />
                  </button>
                  <button
                    class="flex size-7 items-center justify-center rounded text-muted-foreground hover:bg-accent hover:text-foreground disabled:opacity-30"
                    aria-label={`Move "${a().title || "Untitled"}" later`}
                    disabled={i() === props.albums.length - 1}
                    aria-disabled={aria(i() === props.albums.length - 1)}
                    onPointerDown={(e) => e.stopPropagation()}
                    onClick={() => props.onMove(a().id, props.albums[i() + 2]?.id ?? null)}
                  >
                    <ChevronRight class="size-4" />
                  </button>
                </span>
              </li>
            )}
          </For>
        </ol>
      </Show>
    </div>
  );
}
