import { CircleMinus, EyeOff, Images, Layers, Star } from "@lucide/solid";
import { createSignal, For, Show } from "solid-js";
import { LoadingImage } from "@/components/ui/loading-image";
import type { AlbumCard } from "@/api/client";
import { cn, aria } from "@/lib/utils";
import { libraryDnd, type Payload } from "./dnd";
import { droppedFiles, hasFiles } from "./filedrop";

type Drop = "before" | "after" | "inside" | null;

/** Thumbnail of a collection: cover stacked on two "sheets", number of items, status badges. */
function Card(props: {
  card: AlbumCard;
  size: number;
  parentId: number | null;
  next: number | null;
  selected: boolean;
  payload: () => Payload;
  onSelect: () => void;
  onOpen: () => void;
  onFiles?: (files: File[], folders: number) => void;
}) {
  const c = () => props.card;
  const isSet = () => c().album_type === "set";
  const [fileOver, setFileOver] = createSignal(false);
  const drop = (): Drop => {
    const t = libraryDnd.state()?.target;
    if (!t || t.kind === "photo-slot" || t.kind === "trash" || t.kind === "restore" || t.layout !== "card") return null;
    if (t.kind === "album-move" && t.rowId === c().id) return t.pos;
    if (t.kind === "album-add" && t.albumId === c().id) return "inside";
    return null;
  };
  const dragged = () => {
    const p = libraryDnd.state()?.payload;
    return p?.kind === "album" && p.id === c().id;
  };
  const count = () => (isSet() ? c().child_count : c().photo_count);
  const accepts = () => !isSet() && !!props.onFiles;
  // With a finger, a tap opens the collection (no double tap); a mouse click chooses it.
  let lastPointer = "mouse";

  return (
    <div
      role="option"
      aria-selected={aria(props.selected)}
      data-album-row={c().id}
      data-album-type={isSet() ? "set" : "standard"}
      data-parent={props.parentId ?? ""}
      data-next-sibling={props.next ?? ""}
      data-group={c().visibility}
      data-layout="card"
      class={cn(
        "relative flex cursor-default select-none flex-col items-center gap-2 rounded-md p-3",
        dragged() && "opacity-40",
        (drop() === "inside" || fileOver()) && "bg-primary/15 ring-2 ring-primary/80",
      )}
      onClick={() => (lastPointer === "touch" ? props.onOpen() : props.onSelect())}
      onDblClick={() => lastPointer !== "touch" && props.onOpen()}
      onPointerDown={(e) => {
        lastPointer = e.pointerType;
        libraryDnd.begin(e, props.payload, props.onSelect);
      }}
      onDragStart={(e) => e.preventDefault()}
      onDragOver={(e) => {
        if (!accepts() || !hasFiles(e)) return;
        e.preventDefault();
        if (e.dataTransfer) e.dataTransfer.dropEffect = "copy";
        setFileOver(true);
      }}
      onDragLeave={() => setFileOver(false)}
      onDrop={(e) => {
        if (!accepts() || !hasFiles(e) || !e.dataTransfer) return;
        e.preventDefault();
        e.stopPropagation();
        setFileOver(false);
        const { files, folders } = droppedFiles(e.dataTransfer);
        props.onFiles?.(files, folders);
      }}
    >
      <Show when={drop() === "before" || drop() === "after"}>
        <span
          data-drop-indicator={drop()}
          class={cn(
            "pointer-events-none absolute inset-y-2 z-10 w-[3px] rounded-full bg-primary shadow-[0_0_6px_var(--primary)]",
            drop() === "before" ? "left-0" : "right-0",
          )}
        />
      </Show>
      <div class="relative" style={{ width: `${props.size}px`, height: `${props.size}px` }}>
        {/* two "sheets" behind the cover: the stack effect of a collection. Classes, not a constant `style`: the Solid
            compiler writes a constant style into the HTML template, which the CSP (`style-src 'self'`) blocks. */}
        <span aria-hidden="true" class="absolute inset-0 -rotate-5 scale-96 rounded-[3px] border border-border bg-[#1d1d1d]" />
        <span aria-hidden="true" class="absolute inset-0 rotate-4 scale-97 rounded-[3px] border border-border bg-[#242424]" />
        <div
          class={cn(
            "absolute inset-0 flex items-center justify-center overflow-hidden rounded-[3px] border bg-black shadow-[0_3px_10px_rgba(0,0,0,0.6)]",
            props.selected ? "border-primary outline-2 outline-primary" : "border-border",
          )}
        >
          <Show
            when={c().cover}
            fallback={<span class="text-muted-foreground">{isSet() ? <Layers class="size-8" /> : <Images class="size-8" />}</span>}
          >
            {(cover) => (
              <LoadingImage
                src={props.size > 110 ? cover().urls.medium : cover().urls.small}
                alt=""
                draggable="false"
                loading="lazy"
                class="max-h-full max-w-full object-contain"
              />
            )}
          </Show>
        </div>
        <span
          class="absolute -right-2 -top-2 z-10 flex min-w-6 items-center justify-center rounded-full border border-border bg-background px-1.5 py-0.5 text-[11px] font-semibold shadow"
          aria-label={isSet() ? `${count()} items` : `${count()} photos`}
        >
          {count()}
        </span>
        <span class="pointer-events-none absolute bottom-1 left-1 z-10 flex gap-1 text-white drop-shadow">
          <Show when={c().featured}>
            <Star class="size-3.5 fill-current" aria-label="Featured" />
          </Show>
          <Show when={c().visibility === "unlisted"}>
            <EyeOff class="size-3.5" aria-label="Unlisted" />
          </Show>
          <Show when={c().visibility === "private"}>
            <CircleMinus class="size-3.5" aria-label="Private" />
          </Show>
        </span>
      </div>
      <span class="max-w-full truncate text-[12px] text-foreground/90" title={c().title ?? ""}>
        {c().title || "Untitled"}
      </span>
    </div>
  );
}

/** Collections of one level (content of a set, or root of a visibility), as a grid of stacked thumbnails. */
export function AlbumCards(props: {
  cards: AlbumCard[];
  size: number;
  parentId: number | null;
  selectedId: number | null;
  payloadFor: (c: AlbumCard) => Payload;
  onSelect: (id: number | null) => void;
  onOpen: (c: AlbumCard) => void;
  onFilesDrop?: (c: AlbumCard, files: File[], folders: number) => void;
  empty: string;
}) {
  return (
    <div class="h-full overflow-y-auto p-5" data-autoscroll="" onClick={(e) => e.target === e.currentTarget && props.onSelect(null)}>
      <Show when={props.cards.length > 0} fallback={<p class="p-6 text-center text-muted-foreground">{props.empty}</p>}>
        <div
          role="listbox"
          aria-label="Collections"
          class="grid gap-x-2 gap-y-4"
          style={{ "grid-template-columns": `repeat(auto-fill, minmax(${props.size + 40}px, 1fr))` }}
        >
          <For each={props.cards} keyed={(c) => c.id}>
            {(c, i) => (
              <Card
                card={c()}
                size={props.size}
                parentId={props.parentId}
                next={props.cards[i() + 1]?.id ?? null}
                selected={props.selectedId === c().id}
                payload={() => props.payloadFor(c())}
                onSelect={() => props.onSelect(c().id)}
                onOpen={() => props.onOpen(c())}
                onFiles={props.onFilesDrop ? (files, folders) => props.onFilesDrop?.(c(), files, folders) : undefined}
              />
            )}
          </For>
        </div>
      </Show>
    </div>
  );
}
