import { ArrowDownWideNarrow, ArrowUpNarrowWide, LayoutGrid, List, RectangleHorizontal, Upload } from "@lucide/solid";
import { For, Show } from "solid-js";
import type { JSX } from "@solidjs/web";
import { Button } from "@/components/ui/button";
import { Select } from "@/components/ui/input";
import { Slider } from "@/components/ui/slider";
import { Tip } from "@/components/ui/tooltip";
import { cn, aria } from "@/lib/utils";
import { ALBUM_SORTS, SORTS, type AlbumSortKey, type DisplayMode, type SortKey } from "./model";
import { plural } from "@/lib/text";

export function BottomBar(props: {
  /** Collection view (cards): no sort nor list, the order is manual. */
  cards?: boolean;
  /** "Featured" view: the order is that of the site (manual), no sort either. */
  featured?: boolean;
  inAlbum: boolean;
  sortKey: SortKey | AlbumSortKey;
  desc: boolean;
  onSort: (key: string) => void;
  onToggleDesc: () => void;
  total: number;
  loaded: number;
  selectedCount: number;
  onSelectAll: () => void;
  onClear: () => void;
  thumb: number;
  onThumb: (n: number) => void;
  mode: DisplayMode;
  onMode: (m: DisplayMode) => void;
  /** The "Photo" mode can be opened (a photo is selected). */
  canShowPhoto: boolean;
  /** Single photo view: previous / next, instead of the sort, the counts and the thumbnail size. */
  photo?: { position: number | null; total: number; hasPrevious: boolean; hasNext: boolean; onStep: (step: -1 | 1) => void } | null;
  /** Below the desktop width (where the inspector and its import button are a sheet): import from here. */
  onImport?: () => void;
}) {
  const inPhoto = () => props.mode === "photo";
  const options = () => (props.inAlbum ? ALBUM_SORTS : SORTS);
  const noOrder = () => props.inAlbum && props.sortKey === "manual";
  const modeButton = (m: DisplayMode, icon: JSX.Element, label: string, disabled = false, extra?: string) => (
    <Tip label={label}>
      <button
        disabled={disabled}
        class={cn(
          "flex h-9 w-12 items-center justify-center",
          extra,
          props.mode === m
            ? "bg-primary text-primary-foreground"
            : "bg-background text-muted-foreground hover:text-foreground disabled:opacity-40 disabled:hover:text-muted-foreground",
        )}
        onClick={() => props.onMode(m)}
        aria-pressed={aria(props.mode === m)}
        aria-label={label}
      >
        {icon}
      </button>
    </Tip>
  );

  return (
    <div class="flex h-[54px] shrink-0 items-center gap-2 border-t border-border px-2 md:gap-3 md:px-3">
      <Show
        when={!props.cards && !props.featured}
        fallback={
          <span class="min-w-0 truncate text-xs text-muted-foreground">
            {props.featured ? "Order of the site (home, featured page): drag to reorder" : "Manual order: drag to reorder"}
          </span>
        }
      >
        <Show when={!inPhoto()}>
          <label class="flex items-center gap-2 text-xs text-muted-foreground">
            <span class="max-md:sr-only">Sort</span>
            <Select
              class="h-9 w-36 md:w-48"
              value={props.sortKey}
              onChange={(e) => props.onSort(e.currentTarget.value)}
              aria-label="Sort by"
            >
              <For each={options()} keyed={(o) => o.key}>
                {(o) => <option value={o().key}>{o().label}</option>}
              </For>
            </Select>
          </label>
          <Tip label={props.desc ? "Descending order" : "Ascending order"}>
            <button
              class="flex size-9 items-center justify-center rounded-md border border-border bg-background text-muted-foreground hover:text-foreground disabled:opacity-40"
              onClick={props.onToggleDesc}
              disabled={noOrder()}
              aria-label="Reverse the order"
            >
              {props.desc ? <ArrowDownWideNarrow class="size-4" /> : <ArrowUpNarrowWide class="size-4" />}
            </button>
          </Tip>
        </Show>
      </Show>

      <Show when={props.photo}>
        {(nav) => (
          <div class="flex flex-1 items-center justify-center gap-4 text-xs text-muted-foreground" role="group" aria-label="Photos">
            <Button variant="secondary" size="sm" disabled={!nav().hasPrevious} onClick={() => nav().onStep(-1)}>
              Prev
            </Button>
            <span class="min-w-20 text-center tabular-nums" aria-live="polite" data-testid="photo-position">
              {nav().position ?? "–"} of {nav().total}
            </span>
            <Button variant="secondary" size="sm" disabled={!nav().hasNext} onClick={() => nav().onStep(1)}>
              Next
            </Button>
          </div>
        )}
      </Show>
      <div class={cn("flex-1 text-center text-xs text-muted-foreground", inPhoto() && "hidden")} aria-live="polite">
        <Show
          when={props.selectedCount > 0}
          fallback={
            <>
              {plural(props.total, "item")} <span class="mx-1">/</span>
              <button class="text-foreground hover:underline disabled:opacity-40" onClick={props.onSelectAll} disabled={props.total === 0}>
                Select all
              </button>
            </>
          }
        >
          {props.selectedCount} of {props.total} selected <span class="mx-1">/</span>
          <button class="text-foreground hover:underline" onClick={props.onClear}>
            Deselect all
          </button>
        </Show>
      </div>

      <div class={cn("flex items-center gap-2 text-xs text-muted-foreground max-md:hidden", inPhoto() && "invisible")}>
        Thumbnails
        <Slider value={props.thumb} min={60} max={300} step={10} label="Thumbnail size" onChange={props.onThumb} />
      </div>
      <Show when={props.onImport && !inPhoto()}>
        <Button
          variant="secondary"
          size="sm"
          class="size-9 shrink-0 p-0 lg:hidden"
          aria-label="Import"
          title="Import"
          onClick={() => props.onImport?.()}
        >
          <Upload class="size-4" />
        </Button>
      </Show>
      {/* Phone: no list (too wide) nor thumbnail size; in the photo view, only the way back to the thumbnails. */}
      <div
        class={cn("flex overflow-hidden rounded-md border border-border", props.cards && "hidden", !inPhoto() && "max-md:hidden")}
        role="group"
        aria-label="Display"
      >
        {modeButton("grid", <LayoutGrid class="size-4" />, "Thumbnails")}
        {modeButton("list", <List class="size-4" />, "List", false, "max-md:hidden")}
        {modeButton("photo", <RectangleHorizontal class="size-4" />, "Photo", !props.canShowPhoto && !inPhoto(), "max-md:hidden")}
      </div>
    </div>
  );
}
