import {
  ArrowDownToLine,
  ArrowLeft,
  ArrowRight,
  ArrowUpToLine,
  ChevronDown,
  Copy,
  Eye,
  Heart,
  Info,
  ImageMinus,
  ImagePlay,
  Layers,
  PanelLeft,
  Pencil,
  Search,
  Share2,
  SlidersHorizontal,
  Star,
  Tag,
  Trash2,
  X,
} from "@lucide/solid";
import { createSignal, For, Show } from "solid-js";
import type { MoveDirection } from "@/lib/selection";
import type { AlbumNode, Visibility } from "@/api/client";
import { Button } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
  DropdownMenuSeparator,
  DropdownMenuSub,
  DropdownMenuSubContent,
  DropdownMenuSubTrigger,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { cn, aria } from "@/lib/utils";
import { type UiState } from "./model";
import { VISIBILITIES } from "@/lib/options";
import { createDebounced, SEARCH_DELAY } from "@/lib/debounce";
import { flattenAlbums } from "./albumTree";

/** Moves of the selected photos, with their keys (Alt + arrows also work up and down). */
const MOVES = [
  { direction: "start", label: "Move to the start", keys: "Alt+Home", icon: ArrowUpToLine },
  { direction: "earlier", label: "Move earlier", keys: "Alt+←", icon: ArrowLeft },
  { direction: "later", label: "Move later", keys: "Alt+→", icon: ArrowRight },
  { direction: "end", label: "Move to the end", keys: "Alt+End", icon: ArrowDownToLine },
] as const;

export interface EditActions {
  addToAlbum: (albumId: number) => void;
  removeFromAlbum: () => void;
  setCover: () => void;
  setVisibility: (v: Visibility) => void;
  toggleFavorite: () => void;
  toggleFeatured: () => void;
  viewOnSite: () => void;
  share: () => void;
  remove: () => void;
}

export function LibraryToolbar(props: {
  title: string;
  selectedCount: number;
  inAlbum: boolean;
  allFavorite: boolean;
  allFeatured: boolean;
  tree: AlbumNode[];
  ui: UiState;
  onUi: (patch: Partial<UiState>) => void;
  actions: EditActions;
  /** Single photo view: filters and search would change the list behind it (disabled, as in Koken). */
  photoView?: boolean;
  /** In an album or the "Featured" view: moves of the selected photos (keyboard alternative to dragging them). */
  reorder?: { can: (d: MoveDirection) => boolean; run: (d: MoveDirection) => void };
  /** Phone: the title opens the left column (views, collections…) in a sheet. */
  onLibraryMenu?: () => void;
  /** Below the desktop width: opens the inspector in a sheet. */
  onDetails?: () => void;
}) {
  // Search is applied after a short typing pause.
  // Follows the applied search (writable derived signal), and holds what is being typed in between.
  const [text, setText] = createSignal(() => props.ui.q);
  const applySearch = createDebounced((q: string) => props.onUi({ q }), SEARCH_DELAY);
  const typed = (value: string) => {
    setText(value);
    applySearch(value);
  };
  const albums = () => flattenAlbums(props.tree);
  const none = () => props.selectedCount === 0;
  /** Phone: the search field, on a row of its own, only once asked for (or while a search is applied). */
  const [searchOpen, setSearchOpen] = createSignal(false);
  const searchShown = () => searchOpen() || !!text();

  return (
    <div class="flex min-h-[46px] shrink-0 flex-wrap items-center gap-x-2 gap-y-2 border-b border-border px-2 py-1.5 md:h-[46px] md:flex-nowrap md:gap-x-3 md:px-3 md:py-0">
      <div class="flex items-center" role="toolbar" aria-label="Actions">
        <DropdownMenu>
          <DropdownMenuTrigger as={Button} variant="secondary" size="sm" class="rounded-r-none border border-border" disabled={none()}>
            <Pencil class="size-3.5" /> <span class="max-lg:sr-only">Edit</span> <ChevronDown class="size-3 max-lg:hidden" />
          </DropdownMenuTrigger>
          <DropdownMenuContent>
            <DropdownMenuLabel>{props.selectedCount} selected</DropdownMenuLabel>
            <DropdownMenuSub>
              <DropdownMenuSubTrigger>
                <Layers /> Add to an album
              </DropdownMenuSubTrigger>
              <DropdownMenuSubContent class="max-h-72 overflow-y-auto">
                <Show when={albums().length > 0} fallback={<DropdownMenuItem disabled>No albums</DropdownMenuItem>}>
                  <For each={albums()} keyed={(a) => a.id}>
                    {(a) => <DropdownMenuItem onSelect={() => props.actions.addToAlbum(a().id)}>{a().label}</DropdownMenuItem>}
                  </For>
                </Show>
              </DropdownMenuSubContent>
            </DropdownMenuSub>
            <Show when={props.inAlbum}>
              <DropdownMenuItem onSelect={props.actions.removeFromAlbum}>
                <ImageMinus /> Remove from this album
              </DropdownMenuItem>
              <DropdownMenuItem onSelect={props.actions.setCover}>
                <ImagePlay /> Set as cover
              </DropdownMenuItem>
            </Show>
            <Show when={props.reorder}>
              {(r) => (
                <>
                  <DropdownMenuSeparator />
                  <For each={MOVES}>
                    {(m) => (
                      <DropdownMenuItem disabled={!r().can(m.direction)} onSelect={() => r().run(m.direction)}>
                        <m.icon /> {m.label}
                        <kbd class="ml-auto pl-4 font-sans text-[11px] text-muted-foreground">{m.keys}</kbd>
                      </DropdownMenuItem>
                    )}
                  </For>
                  <DropdownMenuSeparator />
                </>
              )}
            </Show>
            <DropdownMenuSub>
              <DropdownMenuSubTrigger>
                <Eye /> Visibility
              </DropdownMenuSubTrigger>
              <DropdownMenuSubContent>
                <For each={VISIBILITIES} keyed={(v) => v.value}>
                  {(v) => <DropdownMenuItem onSelect={() => props.actions.setVisibility(v().value)}>{v().label}</DropdownMenuItem>}
                </For>
              </DropdownMenuSubContent>
            </DropdownMenuSub>
            <DropdownMenuItem onSelect={props.actions.toggleFavorite}>
              <Heart /> {props.allFavorite ? "Remove from favorites" : "Add to favorites"}
            </DropdownMenuItem>
            <DropdownMenuItem onSelect={props.actions.toggleFeatured}>
              <Star /> {props.allFeatured ? "Unfeature" : "Feature"}
            </DropdownMenuItem>
            <Show when={props.selectedCount === 1}>
              <DropdownMenuItem onSelect={props.actions.viewOnSite}>
                <Eye /> View on the site
              </DropdownMenuItem>
            </Show>
            <DropdownMenuSeparator />
            <DropdownMenuItem destructive onSelect={props.actions.remove}>
              <Trash2 /> Delete…
            </DropdownMenuItem>
          </DropdownMenuContent>
        </DropdownMenu>

        <DropdownMenu>
          <DropdownMenuTrigger
            as={Button}
            variant="secondary"
            size="sm"
            class={cn("rounded-none border border-l-0 border-border", props.ui.visibility && "text-primary")}
            disabled={props.photoView}
          >
            <SlidersHorizontal class="size-3.5" /> <span class="max-lg:sr-only">Filter</span> <ChevronDown class="size-3 max-lg:hidden" />
          </DropdownMenuTrigger>
          <DropdownMenuContent>
            <DropdownMenuLabel>Visibility</DropdownMenuLabel>
            <DropdownMenuRadioGroup value={props.ui.visibility} onChange={(v) => props.onUi({ visibility: v })}>
              <DropdownMenuRadioItem value="">All</DropdownMenuRadioItem>
              <For each={VISIBILITIES} keyed={(v) => v.value}>
                {(v) => <DropdownMenuRadioItem value={v().value}>{v().label}</DropdownMenuRadioItem>}
              </For>
            </DropdownMenuRadioGroup>
          </DropdownMenuContent>
        </DropdownMenu>

        <Button
          variant="secondary"
          size="sm"
          class="rounded-l-none border border-l-0 border-border"
          disabled={none()}
          onClick={props.actions.share}
          title="Copy the public links"
        >
          <Share2 class="size-3.5" /> <span class="max-lg:sr-only">Share</span>
        </Button>
      </div>

      <h1 class="min-w-0 flex-1 truncate text-center text-[13px] font-medium max-md:order-first max-md:text-left" aria-live="polite">
        <Show when={props.onLibraryMenu} fallback={props.title}>
          {(open) => (
            <>
              <button
                type="button"
                class="flex h-9 max-w-full items-center gap-1.5 rounded-md px-1.5 text-[15px] hover:bg-accent/50 md:hidden"
                aria-label={`Library: ${props.title}`}
                onClick={() => open()()}
                data-testid="library-menu"
              >
                <PanelLeft class="size-4 shrink-0 text-muted-foreground" />
                <span class="truncate">{props.title}</span>
                <ChevronDown class="size-3.5 shrink-0 text-muted-foreground" />
              </button>
              <span class="max-md:hidden">{props.title}</span>
            </>
          )}
        </Show>
      </h1>

      <Button
        variant="ghost"
        size="sm"
        class={cn("size-9 p-0 md:hidden", searchShown() && "text-primary")}
        aria-label="Open the search"
        aria-expanded={aria(searchShown())}
        onClick={() => setSearchOpen(!searchOpen())}
      >
        <Search class="size-4" />
      </Button>
      <Show when={props.onDetails}>
        {(open) => (
          <Button variant="ghost" size="sm" class="size-9 p-0 lg:hidden" aria-label="Details" title="Details" onClick={() => open()()}>
            <Info class="size-4" />
          </Button>
        )}
      </Show>

      <div
        class={cn(
          "h-8 items-center gap-1 rounded-full border border-border bg-background pl-1 pr-2 md:flex md:w-44 lg:w-64",
          searchShown() ? "flex w-full" : "hidden",
        )}
      >
        <button
          class={cn(
            "flex size-6 items-center justify-center rounded-full",
            props.ui.byTag ? "bg-primary text-primary-foreground" : "text-muted-foreground hover:text-foreground",
          )}
          onClick={() => props.onUi({ byTag: !props.ui.byTag })}
          aria-pressed={aria(props.ui.byTag)}
          aria-label="Search by tag"
          title={props.ui.byTag ? "Search by tag" : "Search by tag (off)"}
        >
          <Tag class="size-3.5" />
        </button>
        <input
          type="search"
          value={text()}
          onInput={(e) => typed(e.currentTarget.value)}
          placeholder={props.ui.byTag ? "Exact tag…" : "Search…"}
          aria-label="Search"
          disabled={props.photoView}
          class="min-w-0 flex-1 bg-transparent text-[13px] placeholder:text-muted-foreground focus:outline-none [&::-webkit-search-cancel-button]:hidden"
        />
        <Show when={text()} fallback={<Search class="size-3.5 text-muted-foreground" />}>
          <button
            class="text-muted-foreground hover:text-foreground"
            onClick={() => {
              typed("");
              props.onUi({ q: "" });
            }}
            aria-label="Clear the search"
          >
            <X class="size-3.5" />
          </button>
        </Show>
      </div>
    </div>
  );
}

export { Copy };
