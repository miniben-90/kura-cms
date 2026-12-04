import { Check, CircleMinus, EyeOff, Heart, ImagePlay, Star } from "@lucide/solid";
import { createEffect, For, Match, onCleanup, onSettled, Show, Switch } from "solid-js";
import { LoadingImage } from "@/components/ui/loading-image";
import type { Photo } from "@/api/client";
import { formatBytes, formatDay } from "@/lib/dates";
import type { Modifiers } from "@/lib/selection";
import { cn, aria } from "@/lib/utils";
import type { SortKey } from "./model";

/** Caption under a thumbnail: the date matching the current sort (or the title). */
export function labelFor(p: Photo, sort: SortKey | "manual"): string {
  switch (sort) {
    case "title":
      return p.title?.trim() || "Untitled";
    case "published_at":
      return formatDay(p.published_at);
    case "uploaded_at":
      return formatDay(p.uploaded_at);
    case "modified_at":
      return formatDay(p.modified_at);
    default:
      return formatDay(p.captured_at ?? p.uploaded_at);
  }
}

export interface GridProps {
  items: Photo[];
  selected: ReadonlySet<number>;
  thumb: number;
  mode: "grid" | "list";
  sort: SortKey | "manual";
  onSelect: (id: number, mods: Modifiers) => void;
  onKey: (e: KeyboardEvent, columns: number) => void;
  onOpen: (p: Photo) => void;
  hasMore: boolean;
  loadingMore: boolean;
  onLoadMore: () => void;
  /** Press on a photo: possible start of a drag and drop. */
  onPointerDownItem?: (p: Photo, e: PointerEvent) => void;
  /** Photos being moved (dimmed) and targeted insertion point (orange line). */
  draggingIds?: ReadonlySet<number>;
  dropSlot?: { anchorId: number; side: "before" | "after" } | null;
  /** In an album: photos chosen as cover, or default cover (the first one) if none is chosen. */
  coverIds?: ReadonlySet<number>;
  defaultCoverId?: number | null;
  /** Phone: three thumbnails per row, filling the width (the thumbnail size does not apply). */
  compact?: boolean;
  /**
   * With a finger (`docs/BACKOFFICE.md`, "Small screens"): a tap (`onTap`: open, or add/remove in selection mode) and a
   * long press (`onLongPress`: start the selection mode). Without them, a touch acts like a click.
   */
  onTap?: (p: Photo) => void;
  onLongPress?: (p: Photo) => void;
}

/** Press that becomes a long press (selection) if the finger stays still that long. */
const LONG_PRESS_MS = 450;
/** Movement (px) after which a press is a scroll, not a tap nor a long press. */
const TOUCH_SLOP = 10;

function Badges(props: { p: Photo; cover?: "cover" | "default" }) {
  return (
    <span class="pointer-events-none absolute right-1 top-1 flex flex-col gap-0.5 text-white drop-shadow">
      <Show when={props.cover}>
        <ImagePlay
          class={props.cover === "default" ? "size-3 opacity-60" : "size-3"}
          aria-label={props.cover === "cover" ? "Album cover" : "Default cover"}
        />
      </Show>
      <Show when={props.p.favorite}>
        <Heart class="size-3 fill-current" aria-label="Favorite" />
      </Show>
      <Show when={props.p.featured}>
        <Star class="size-3 fill-current" aria-label="Featured" />
      </Show>
      <Show when={props.p.visibility === "unlisted"}>
        <EyeOff class="size-3" aria-label="Unlisted" />
      </Show>
      <Show when={props.p.visibility === "private"}>
        <CircleMinus class="size-3" aria-label="Private" />
      </Show>
    </span>
  );
}

function Thumb(props: { p: Photo; size: number }) {
  return (
    <LoadingImage
      src={props.size > 100 ? props.p.urls.medium : props.p.urls.small}
      srcset={`${props.p.urls.small} 100w, ${props.p.urls.medium} 480w`}
      sizes={`${props.size}px`}
      alt={props.p.title || "Photo"}
      loading="lazy"
      decoding="async"
      draggable="false"
      class="max-h-full max-w-full object-contain"
    />
  );
}

/** Orange insertion line: left/right of a thumbnail, or above/below a list row. */
function Slot(props: { slot: GridProps["dropSlot"]; id: number; mode: "grid" | "list" }) {
  return (
    <Show when={props.slot?.anchorId === props.id ? props.slot : null}>
      {(slot) => (
        <span
          data-drop-indicator={slot().side}
          class={cn(
            "pointer-events-none absolute z-10 rounded-full bg-primary shadow-[0_0_6px_var(--primary)]",
            props.mode === "grid" ? "inset-y-1 w-[3px]" : "inset-x-0 h-[3px]",
            props.mode === "grid"
              ? slot().side === "before"
                ? "-left-[3px]"
                : "-right-[3px]"
              : slot().side === "before"
                ? "-top-[2px]"
                : "-bottom-[2px]",
          )}
        />
      )}
    </Show>
  );
}

export function PhotoGrid(props: GridProps) {
  const coverOf = (id: number): "cover" | "default" | undefined =>
    props.coverIds?.has(id) ? "cover" : props.coverIds?.size === 0 && props.defaultCoverId === id ? "default" : undefined;
  let root!: HTMLDivElement;
  let sentinel!: HTMLDivElement;

  // Loads the next page when the end of the list gets close.
  onSettled(() => {
    if (typeof IntersectionObserver === "undefined") return;
    const io = new IntersectionObserver(
      (entries) => entries.some((e) => e.isIntersecting) && props.hasMore && !props.loadingMore && props.onLoadMore(),
      { root, rootMargin: "400px" },
    );
    io.observe(sentinel);
    return () => io.disconnect();
  });

  // Keeps the selection visible when it is moved with the keyboard.
  createEffect(
    () => [...props.selected].at(-1),
    (last) => {
      if (last === undefined) return;
      root.querySelector<HTMLElement>(`[data-id="${last}"]`)?.scrollIntoView({ block: "nearest" });
    },
  );

  const columns = () =>
    props.mode === "list"
      ? 1
      : getComputedStyle(root.querySelector("[data-grid]") ?? root)
          .gridTemplateColumns.split(" ")
          .filter(Boolean).length || 1;
  /** Called from the handlers, which read the row's photo when the click happens (not when the row is built). */
  const select = (p: Photo, e: MouseEvent) => props.onSelect(p.id, { shift: e.shiftKey, toggle: e.ctrlKey || e.metaKey });

  // ---- Touch: tap and long press. The click that follows a long press is swallowed.
  let touch: { id: number; x: number; y: number; timer: ReturnType<typeof setTimeout> } | null = null;
  let lastPointer = "mouse";
  let swallowClick = false;
  const endTouch = () => {
    if (touch) clearTimeout(touch.timer);
    touch = null;
  };
  onCleanup(endTouch);
  const onItemPointerDown = (p: Photo, e: PointerEvent) => {
    lastPointer = e.pointerType;
    swallowClick = false;
    if (e.pointerType === "touch" && props.onLongPress) {
      endTouch();
      const id = p.id;
      touch = {
        id,
        x: e.clientX,
        y: e.clientY,
        timer: setTimeout(() => {
          touch = null;
          swallowClick = true;
          if ("vibrate" in navigator) navigator.vibrate(10);
          props.onLongPress?.(p);
        }, LONG_PRESS_MS),
      };
    }
    props.onPointerDownItem?.(p, e);
  };
  const onItemPointerMove = (e: PointerEvent) => {
    if (touch && Math.hypot(e.clientX - touch.x, e.clientY - touch.y) > TOUCH_SLOP) endTouch();
  };
  const onItemClick = (p: Photo, e: MouseEvent) => {
    if (lastPointer === "touch" && props.onTap) {
      endTouch();
      if (swallowClick) swallowClick = false;
      else props.onTap(p);
      return;
    }
    select(p, e);
  };
  /** A double tap is two taps (the first one already opened the photo). */
  const onItemDblClick = (p: Photo) => {
    if (lastPointer !== "touch" || !props.onTap) props.onOpen(p);
  };
  /** The long press is ours: no context menu nor image callout. */
  const onItemContextMenu = (e: MouseEvent) => {
    if (lastPointer === "touch" && props.onLongPress) e.preventDefault();
  };

  return (
    <div
      ref={root}
      class="h-full overflow-y-auto outline-none"
      data-photo-list=""
      data-mode={props.mode}
      data-autoscroll=""
      tabindex={0}
      role="listbox"
      aria-multiselectable="true"
      aria-label="Photos"
      onKeyDown={(e) => props.onKey(e, columns())}
      onClick={(e) => e.target === e.currentTarget && props.onSelect(-1, {})}
    >
      <Switch>
        <Match when={props.mode === "grid"}>
          <div
            data-grid
            class={cn("grid", props.compact ? "grid-cols-3 gap-1 p-1" : "gap-x-1 gap-y-3 p-5")}
            style={props.compact ? undefined : { "grid-template-columns": `repeat(auto-fill, minmax(${props.thumb + 24}px, 1fr))` }}
          >
            <For each={props.items} keyed={(p) => p.id}>
              {(p) => {
                const sel = () => props.selected.has(p().id);
                return (
                  <div
                    role="option"
                    aria-selected={aria(sel())}
                    data-id={p().id}
                    data-photo-id={p().id}
                    class={cn(
                      "relative flex cursor-default select-none flex-col items-center rounded-md [-webkit-touch-callout:none]",
                      props.compact ? "gap-1 p-0.5" : "gap-2 p-2",
                      props.draggingIds?.has(p().id) && "opacity-40",
                    )}
                    onClick={(e) => onItemClick(p(), e)}
                    onDblClick={() => onItemDblClick(p())}
                    onPointerDown={(e) => onItemPointerDown(p(), e)}
                    onPointerMove={onItemPointerMove}
                    onPointerUp={endTouch}
                    onPointerCancel={endTouch}
                    onContextMenu={onItemContextMenu}
                    onDragStart={(e) => e.preventDefault()}
                  >
                    <Slot slot={props.dropSlot} id={p().id} mode="grid" />
                    <div
                      class={cn(
                        "relative flex items-center justify-center bg-black/25 shadow-[0_2px_8px_rgba(0,0,0,0.6)] transition-[outline]",
                        props.compact && "aspect-square w-full",
                        sel() ? "outline outline-2 outline-offset-2 outline-primary" : "outline outline-0",
                      )}
                      style={props.compact ? undefined : { width: `${props.thumb}px`, height: `${props.thumb}px` }}
                    >
                      <Thumb p={p()} size={props.compact ? 160 : props.thumb} />
                      <Badges p={p()} cover={coverOf(p().id)} />
                      <Show when={props.compact && sel()}>
                        <span class="pointer-events-none absolute left-1 top-1 flex size-5 items-center justify-center rounded-full bg-primary text-primary-foreground shadow">
                          <Check class="size-3.5" />
                        </span>
                      </Show>
                    </div>
                    <span class={cn("max-w-full truncate text-[11px] text-muted-foreground", props.compact && "hidden")}>
                      {labelFor(p(), props.sort)}
                    </span>
                  </div>
                );
              }}
            </For>
          </div>
        </Match>
        <Match when={props.mode === "list"}>
          <div data-grid class="min-w-[560px]">
            <div
              class="sticky top-0 z-10 grid grid-cols-[48px_1fr_130px_90px_100px_80px] gap-3 border-b border-border bg-background px-4 py-1.5 text-[11px] uppercase tracking-wider text-muted-foreground"
              aria-hidden="true"
            >
              <span />
              <span>Title</span>
              <span>Captured</span>
              <span>Visibility</span>
              <span>Dimensions</span>
              <span class="text-right">Size</span>
            </div>
            <For each={props.items} keyed={(p) => p.id}>
              {(p) => {
                const sel = () => props.selected.has(p().id);
                return (
                  <div
                    role="option"
                    aria-selected={aria(sel())}
                    data-id={p().id}
                    data-photo-id={p().id}
                    class={cn(
                      "relative grid cursor-default select-none grid-cols-[48px_1fr_130px_90px_100px_80px] items-center gap-3 border-b border-border/60 px-4 py-1",
                      sel() ? "bg-primary/15 shadow-[inset_2px_0_0_var(--primary)]" : "hover:bg-accent/40",
                      props.draggingIds?.has(p().id) && "opacity-40",
                    )}
                    onClick={(e) => onItemClick(p(), e)}
                    onDblClick={() => onItemDblClick(p())}
                    onPointerDown={(e) => onItemPointerDown(p(), e)}
                    onPointerMove={onItemPointerMove}
                    onPointerUp={endTouch}
                    onPointerCancel={endTouch}
                    onContextMenu={onItemContextMenu}
                    onDragStart={(e) => e.preventDefault()}
                  >
                    <Slot slot={props.dropSlot} id={p().id} mode="list" />
                    <span class="relative flex size-10 items-center justify-center overflow-hidden bg-black/25">
                      <Thumb p={p()} size={40} />
                    </span>
                    <span class="truncate">{p().title?.trim() || p().slug || "Untitled"}</span>
                    <span class="text-muted-foreground">{formatDay(p().captured_at)}</span>
                    <span class="text-muted-foreground">
                      {{ public: "Public", unlisted: "Unlisted", private: "Private" }[p().visibility]}
                    </span>
                    <span class="text-muted-foreground">{p().width && p().height ? `${p().width}×${p().height}` : "—"}</span>
                    <span class="text-right text-muted-foreground">{formatBytes(p().filesize)}</span>
                  </div>
                );
              }}
            </For>
          </div>
        </Match>
      </Switch>
      <div ref={sentinel} class="h-px" />
      <Show when={props.hasMore}>
        <div class="flex justify-center pb-6">
          <button
            class="rounded-md border border-border px-3 py-1.5 text-xs text-muted-foreground hover:bg-accent"
            onClick={props.onLoadMore}
            disabled={props.loadingMore}
          >
            {props.loadingMore ? "Loading…" : "Load more"}
          </button>
        </div>
      </Show>
    </div>
  );
}
