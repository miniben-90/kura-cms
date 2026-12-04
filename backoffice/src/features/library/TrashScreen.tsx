import { ArchiveRestore, Images, Layers, Trash2 } from "@lucide/solid";
import { createMemo, createSignal, For, Show } from "solid-js";
import { LoadingImage } from "@/components/ui/loading-image";
import type { Photo, TrashContent } from "@/api/client";
import { Button } from "@/components/ui/button";
import { useAsyncAction } from "@/lib/action";
import { formatDay } from "@/lib/dates";
import { click, emptySelection, gridKeyAction, move, prune, selectAll, type Modifiers, type SelectionState } from "@/lib/selection";
import { plural } from "@/lib/text";
import { cn } from "@/lib/utils";
import { ConfirmDialog } from "@/components/ui/confirm-dialog";
import { libraryDnd, type Payload } from "./dnd";
import { PhotoGrid } from "./PhotoGrid";
import { useLibraryActions } from "./queries";
import type { UiState } from "./model";

/** In the selection, a photo keeps its id; a collection is `-(id + 1)` (−1 stays "deselect all"). */
export const albumKey = (id: number) => -(id + 1);
const albumIdOf = (key: number) => -key - 1;

/** Summary in words: "3 photos and 1 collection". */
export function describeTrash(photos: number, albums: number): string {
  const parts = [photos > 0 && plural(photos, "photo"), albums > 0 && plural(albums, "collection")].filter(Boolean);
  return parts.length === 0 ? "no items" : parts.join(" and ");
}

/** Trash screen: the center and right columns of the library. */
export function TrashScreen(props: { content: TrashContent | undefined; pending: boolean; ui: UiState }) {
  const lib = useLibraryActions();
  const photos = () => props.content?.photos ?? [];
  const albums = () => props.content?.albums ?? [];
  const order = createMemo(() => [...albums().map((a) => albumKey(a.id)), ...photos().map((p) => p.id)]);
  const total = () => order().length;

  // The selection: what was chosen, without what left the trash. Derived, not corrected by an effect (an effect
  // would let every reader see the stale selection for one flush: EFFECT_RELAY_TEAR).
  const [chosen, setChosen] = createSignal(emptySelection);
  const sel = createMemo(() => prune(chosen(), order()));
  const setSel = (next: SelectionState | ((s: SelectionState) => SelectionState)) =>
    setChosen((s) => (typeof next === "function" ? next(prune(s, order())) : next));
  const selectedPhotos = createMemo(() => photos().filter((p) => sel().selected.has(p.id)));
  const selectedAlbums = createMemo(() => albums().filter((a) => sel().selected.has(albumKey(a.id))));
  const selectedCount = () => selectedPhotos().length + selectedAlbums().length;

  // The confirmation asked; a writable derived signal: closed as soon as the trash is empty.
  const [confirm, setConfirm] = createSignal<"selection" | "all" | null>((prev) => (total() === 0 ? null : (prev ?? null)));
  const { busy, run } = useAsyncAction();

  const restore = () => {
    const p = selectedPhotos().map((x) => x.id);
    const a = selectedAlbums().map((x) => x.id);
    return run(() => lib.restoreTrash(p, a), `${describeTrash(p.length, a.length)} restored`);
  };
  const purge = () => {
    const p = selectedPhotos().map((x) => x.id);
    const a = selectedAlbums().map((x) => x.id);
    return run(
      async () => {
        await lib.purgeTrash(p, a);
        setConfirm(null);
      },
      `${describeTrash(p.length, a.length)} permanently deleted`,
    );
  };
  const empty = () =>
    run(async () => {
      await lib.emptyTrash();
      setConfirm(null);
    }, "Trash emptied");

  const onSelect = (key: number, mods: Modifiers) => setSel((s) => (key === -1 ? emptySelection : click(s, key, order(), mods)));
  const onKey = (e: KeyboardEvent, columns: number) => {
    const action = gridKeyAction(e, columns);
    if (!action) return;
    switch (action.kind) {
      case "move":
        e.preventDefault();
        setSel((s) => move(s, order(), action.step, action.extend));
        break;
      case "select-all":
        e.preventDefault();
        setSel(selectAll(order()));
        break;
      case "clear":
        setSel(emptySelection);
        break;
      case "delete":
        if (selectedCount() === 0) return;
        e.preventDefault();
        setConfirm("selection");
        break;
      case "open":
        break;
    }
  };

  /** Grabbing an item: it joins the selection if it is not part of it; it is then dropped on "Content" or an album. */
  const startDrag = (key: number, e: PointerEvent) =>
    libraryDnd.begin(
      e,
      (): Payload => {
        const keys = sel().selected.has(key) ? order().filter((k) => sel().selected.has(k)) : [key];
        const photoIds = keys.filter((k) => k >= 0);
        const byId = new Map(photos().map((p) => [p.id, p]));
        return {
          kind: "trashed",
          photoIds,
          albumIds: keys.filter((k) => k < -1).map(albumIdOf),
          thumbs: photoIds.slice(0, 3).map((id) => byId.get(id)?.urls.small ?? ""),
        };
      },
      () => sel().selected.has(key) || setSel(click(emptySelection, key, order())),
    );
  const draggingKeys = createMemo(() => {
    const p = libraryDnd.state()?.payload;
    return p?.kind === "trashed" ? new Set([...p.photoIds, ...p.albumIds.map(albumKey)]) : undefined;
  });
  const draggingPhotos = () => draggingKeys();

  /** The one selected item, if exactly one: what the inspector shows. */
  const single = () => {
    if (selectedCount() !== 1) return null;
    const photo = selectedPhotos()[0];
    if (photo) return { photo, name: photo.title || photo.filename, type: "Photo", deletedAt: photo.deleted_at };
    const album = selectedAlbums()[0];
    if (!album) return null;
    return {
      photo: undefined,
      name: album.title || "Untitled",
      type: album.album_type === "set" ? "Set" : "Album",
      deletedAt: album.deleted_at,
    };
  };
  const confirmTitle = () =>
    confirm() === "all" ? "Empty the trash?" : `Permanently delete ${describeTrash(selectedPhotos().length, selectedAlbums().length)}?`;

  return (
    <>
      <main class="flex min-h-0 min-w-0 flex-col" data-testid="trash-screen">
        <div class="flex h-[46px] shrink-0 items-center gap-2 border-b border-border px-3">
          <Button variant="secondary" size="sm" disabled={selectedCount() === 0 || busy()} onClick={restore}>
            <ArchiveRestore /> <span class="max-md:sr-only">Restore</span>
          </Button>
          <Button variant="secondary" size="sm" disabled={selectedCount() === 0 || busy()} onClick={() => setConfirm("selection")}>
            <Trash2 /> <span class="max-md:sr-only">Delete permanently…</span>
          </Button>
          <span class="mx-auto text-[13px] font-medium">Trash</span>
          <Button variant="secondary" size="sm" disabled={total() === 0 || busy()} onClick={() => setConfirm("all")}>
            Empty the trash…
          </Button>
        </div>

        <div class="relative flex min-h-0 flex-1 flex-col">
          <Show when={!props.pending || props.content} fallback={<p class="p-8 text-center text-muted-foreground">Loading…</p>}>
            <Show
              when={total() > 0}
              fallback={
                <div
                  class="flex h-full flex-col items-center justify-center gap-3 text-center text-muted-foreground"
                  data-testid="trash-empty"
                >
                  <Trash2 class="size-10 opacity-40" />
                  <p>The trash is empty.</p>
                  <p class="max-w-sm text-xs">Deleted photos and collections end up here. You can also drop an item here with the mouse.</p>
                </div>
              }
            >
              <Show when={albums().length > 0}>
                <ul
                  class="shrink-0 space-y-1 border-b border-border p-3"
                  aria-label="Deleted collections"
                  onClick={(e) => e.target === e.currentTarget && onSelect(-1, {})}
                >
                  <For each={albums()} keyed={(a) => a.id}>
                    {(a) => (
                      <li
                        data-trash-album={a().id}
                        draggable="false"
                        class={cn(
                          "flex cursor-default select-none items-center gap-2 rounded-md border px-3 py-1.5 text-[13px]",
                          sel().selected.has(albumKey(a().id))
                            ? "border-primary bg-primary/10"
                            : "border-border bg-panel hover:bg-accent/50",
                          draggingKeys()?.has(albumKey(a().id)) && "opacity-40",
                        )}
                        onDragStart={(e) => e.preventDefault()}
                        onPointerDown={(e) => startDrag(albumKey(a().id), e)}
                        onClick={(e) => onSelect(albumKey(a().id), { shift: e.shiftKey, toggle: e.ctrlKey || e.metaKey })}
                      >
                        {a().album_type === "set" ? <Layers class="size-4 text-primary" /> : <Images class="size-4 text-primary" />}
                        <span class="truncate">{a().title || "Untitled"}</span>
                        <span class="ml-auto shrink-0 text-xs text-muted-foreground">
                          {a().album_type === "set" ? "Set" : "Album"} · deleted on {formatDay(a().deleted_at)}
                        </span>
                      </li>
                    )}
                  </For>
                </ul>
              </Show>
              <div class="min-h-0 flex-1">
                <Show when={photos().length > 0} fallback={<p class="p-5 text-xs text-muted-foreground">No photos in the trash.</p>}>
                  <PhotoGrid
                    items={photos()}
                    selected={new Set([...sel().selected].filter((k) => k >= 0))}
                    thumb={props.ui.thumb}
                    mode="grid"
                    sort="uploaded_at"
                    onSelect={onSelect}
                    onKey={onKey}
                    onOpen={() => undefined}
                    hasMore={false}
                    loadingMore={false}
                    onLoadMore={() => undefined}
                    onPointerDownItem={(p: Photo, e) => startDrag(p.id, e)}
                    draggingIds={draggingPhotos()}
                  />
                </Show>
              </div>
            </Show>
          </Show>
        </div>

        <div class="flex h-[54px] shrink-0 items-center gap-3 border-t border-border px-3 text-xs text-muted-foreground">
          <span data-testid="trash-total">{plural(total(), "item")}</span>
          <Show when={total() > 0}>
            <span>/</span>
            <button class="hover:text-foreground" onClick={() => setSel(selectedCount() === total() ? emptySelection : selectAll(order()))}>
              {selectedCount() === total() ? "Deselect all" : "Select all"}
            </button>
          </Show>
          <Show when={selectedCount() > 0}>
            <span class="ml-auto">{selectedCount()} selected</span>
          </Show>
        </div>
      </main>

      <div class="hidden min-h-0 flex-col border-l border-border bg-panel lg:flex">
        <div class="flex h-[46px] shrink-0 items-center border-b border-border px-4 text-[13px] font-medium">Inspector</div>
        <div class="min-h-0 flex-1 overflow-y-auto p-4 text-[13px]" aria-label="Trash inspector">
          <Show
            when={selectedCount() > 0}
            fallback={
              <p class="text-muted-foreground" data-testid="trash-summary">
                {total() === 0 ? "The trash contains no items." : `The trash contains ${describeTrash(photos().length, albums().length)}.`}
              </p>
            }
          >
            <Show when={single()?.photo}>
              {(p) => (
                <div class="relative mb-3 flex h-48 items-center justify-center overflow-hidden rounded-sm bg-black">
                  <LoadingImage src={p().urls.medium} alt="" class="max-h-full max-w-full object-contain" />
                </div>
              )}
            </Show>
            <Show
              when={single()}
              fallback={<p class="font-medium">{describeTrash(selectedPhotos().length, selectedAlbums().length)} selected</p>}
            >
              {(one) => (
                <dl class="grid grid-cols-[auto_1fr] gap-x-3 gap-y-1">
                  <dt class="text-muted-foreground">Name</dt>
                  <dd class="truncate">{one().name}</dd>
                  <dt class="text-muted-foreground">Type</dt>
                  <dd>{one().type}</dd>
                  <dt class="text-muted-foreground">Deleted on</dt>
                  <dd>{formatDay(one().deletedAt)}</dd>
                </dl>
              )}
            </Show>
          </Show>
        </div>
        <div class="shrink-0 space-y-2 border-t border-border p-2">
          <Button class="h-9 w-full" disabled={selectedCount() === 0 || busy()} onClick={restore}>
            <ArchiveRestore /> Restore
          </Button>
          <Button variant="secondary" class="h-9 w-full" disabled={selectedCount() === 0 || busy()} onClick={() => setConfirm("selection")}>
            Delete permanently…
          </Button>
        </div>
      </div>

      <ConfirmDialog
        open={confirm() !== null}
        onOpenChange={(o) => !o && setConfirm(null)}
        title={confirmTitle()}
        confirmLabel={confirm() === "all" ? "Empty the trash" : "Delete permanently"}
        busy={busy()}
        onConfirm={() => (confirm() === "all" ? empty() : purge())}
      >
        Files are erased from the disk and the items can no longer be restored. This action cannot be undone.
      </ConfirmDialog>
    </>
  );
}
