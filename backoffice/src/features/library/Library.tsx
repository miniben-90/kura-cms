import { useNavigate } from "@solidjs/router";
import { createMemo, createSignal, Show } from "solid-js";
import type { AlbumCard, AlbumDetail, Photo, Visibility } from "@/api/client";
import { settingQuery } from "@/api/settings";
import { ConfirmDialog } from "@/components/ui/confirm-dialog";
import { Sheet, SheetContent } from "@/components/ui/sheet";
import { createMediaQuery, DESKTOP, WIDE } from "@/lib/media";
import { useAsyncAction } from "@/lib/action";
import { appHref } from "@/lib/path";
import { gridKeyAction, type MoveDirection } from "@/lib/selection";
import { plural } from "@/lib/text";
import { AlbumCards } from "./AlbumCards";
import { descendantIds, findAlbumNode } from "./albumTree";
import { BottomBar } from "./BottomBar";
import { CollectionDialog } from "./CollectionDialog";
import { ancestorSets } from "./cover";
import type { Payload } from "./dnd";
import { DragLayer } from "./DragLayer";
import { FeaturedAlbums } from "./FeaturedAlbums";
import { createFileDropZone, importFiles } from "./fileImport";
import { ImportDialog } from "./ImportDialog";
import { InspectorPanel } from "./InspectorPanel";
import { LibraryToolbar } from "./LibraryToolbar";
import { formatAlbumSort, viewPath, type AlbumSortKey, type DisplayMode, type SortKey } from "./model";
import { PhotoGrid } from "./PhotoGrid";
import { PhotoListState } from "./PhotoListState";
import { PhotoStage } from "./PhotoStage";
import { moveTarget } from "./reorder";
import { findCategory } from "./categories";
import { archiveQuery, featuredAlbumsQuery, tagsQuery, trashQuery, useLibraryActions } from "./queries";
import { SelectionBar } from "./SelectionBar";
import { Sidebar } from "./Sidebar";
import { TagsScreen } from "./TagsScreen";
import { TrashScreen } from "./TrashScreen";
import { UploadTray } from "./UploadTray";
import { useCreateCollection } from "./useCreateCollection";
import { useLibraryDnd } from "./useLibraryDnd";
import { useLibraryScreen } from "./useLibraryScreen";
import { usePhotoView } from "./usePhotoView";
import { usePhotoActions } from "./usePhotoActions";
import { useSelection } from "./useSelection";

const albumHref = (id: number) => appHref(viewPath({ kind: "album", id }));

/** Library screen: left column (views and collections), photos or collection cards, inspector. */
export default function Library() {
  const navigate = useNavigate();
  const lib = useLibraryActions();
  const { busy, run } = useAsyncAction();

  const screen = useLibraryScreen();
  const { view, albumId, inAlbum, isSet, showsCards, ui, patchUi, tree, album, photos, cards, items, order } = screen;
  // The photo shown in the single photo view, when it is among the loaded ones: the selection follows it.
  const shown = createMemo(() => {
    const id = screen.photoId();
    return id !== null && order().includes(id) ? id : null;
  });
  const selection = useSelection(items, order, () => viewPath(view()), shown);
  const { selected } = selection;
  const dnd = useLibraryDnd(screen, selection, run);
  const create = useCreateCollection();
  const fileDrop = createFileDropZone(screen.destination);

  const archive = archiveQuery();
  const trash = trashQuery();
  const trashCount = () => (trash.data?.photos.length ?? 0) + (trash.data?.albums.length ?? 0);
  const featuredAlbums = featuredAlbumsQuery(() => view().kind === "featured-albums");
  const categories = screen.categories;
  /** A category typed in the left column: created (or the existing one of that name), then shown. */
  const createCategory = (title: string) =>
    void run(async () => {
      const c = findCategory(categories.data ?? [], title) ?? (await lib.createCategory(title));
      navigate(appHref(viewPath({ kind: "category", slug: c.slug })));
    });
  const allTags = tagsQuery();
  const defaultCollectionVisibility = settingQuery("import.collection_visibility");

  // ---- Small screens (`docs/BACKOFFICE.md`, "Small screens"): the left column and the inspector become sheets.
  const wide = createMediaQuery(WIDE);
  const desktop = createMediaQuery(DESKTOP);
  // Writable derived signals: closed again whenever the view changes (a link of the column, a new category…).
  const [libraryMenu, setLibraryMenu] = createSignal<boolean>(() => {
    viewPath(view());
    return false;
  });
  const [details, setDetails] = createSignal<boolean>(() => {
    viewPath(view());
    return false;
  });
  // Touch selection mode: a long press starts it; ✕, removing the last photo or another view leaves it. A state of its
  // own: leaving the single photo view keeps that photo selected, which must not turn the next tap into a selection.
  const [selecting, setSelecting] = createSignal<boolean>(() => {
    viewPath(view());
    return false;
  });
  const selectMode = () => selecting() && selected().length > 0;
  const onTap = (p: Photo) => {
    if (!selectMode()) {
      photoView.open(p.id);
      return;
    }
    if (selection.isSelected(p.id) && selected().length === 1) setSelecting(false);
    selection.click(p.id, { toggle: true });
  };
  const onLongPress = (p: Photo) => {
    if (selectMode()) selection.click(p.id, { toggle: true });
    else {
      selection.only(p.id);
      setSelecting(true);
    }
  };
  const leaveSelection = () => {
    setSelecting(false);
    selection.clear();
  };

  const [importOpen, setImportOpen] = createSignal(false);
  const [confirmDelete, setConfirmDelete] = createSignal(false);
  const actions = usePhotoActions(screen, selection, run, () => setConfirmDelete(true));

  // Collection cards (sets and groups): the chosen card; a writable derived signal, back to none when the view changes.
  const [selectedCard, setSelectedCard] = createSignal<number | null>(() => {
    viewPath(view());
    return null;
  });
  const albumPayload = (c: AlbumCard): Payload => {
    const node = findAlbumNode(tree.data ?? [], c.id);
    return {
      kind: "album",
      id: c.id,
      label: c.title || "Untitled",
      visibility: c.visibility,
      descendants: node ? descendantIds(node) : new Set<number>(),
    };
  };

  // ---- Sort: of the view, or of the album (stored on the server) inside an album.
  const setAlbumSort = (key: AlbumSortKey, desc: boolean) => {
    const id = albumId();
    if (id !== null) void run(() => lib.patchAlbum(id, { sort: formatAlbumSort(key, desc) }));
  };
  const onSort = (key: string) => {
    if (inAlbum()) setAlbumSort(key as AlbumSortKey, screen.albumSort().desc);
    else patchUi({ sort: key as SortKey });
  };
  const onToggleDesc = () => {
    if (inAlbum()) setAlbumSort(screen.albumSort().key, !screen.albumSort().desc);
    else patchUi({ desc: !ui().desc });
  };

  // ---- Single photo view (double click, Enter or the footer button): in place of the thumbnails, in the URL.
  const photoView = usePhotoView(screen);
  const photoShown = () => photoView.isOpen() && !showsCards() && view().kind !== "featured-albums";
  const displayMode = (): DisplayMode => (photoShown() ? "photo" : ui().mode);
  const onDisplayMode = (mode: DisplayMode) => {
    if (mode === "photo") {
      const first = selected()[0];
      if (first) photoView.open(first.id);
      return;
    }
    patchUi({ mode });
    if (photoShown()) photoView.close();
  };
  const saveFocal = (id: number, focal_point: { x: number; y: number }) =>
    void run(() => lib.patchPhoto(id, { focal_point }), "Focal point saved: the crops are made again");

  // ---- Keyboard and menu moves of the selected photos, where dragging them reorders (an album, "Featured").
  const canReorder = () => screen.inPhotoAlbum() || view().kind === "featured";
  const target = (d: MoveDirection) =>
    canReorder() ? moveTarget(order(), selection.orderedIds(), d, { complete: !photos.hasNextPage }) : undefined;
  const [moveStatus, setMoveStatus] = createSignal("");
  const MOVED: Record<MoveDirection, string> = {
    start: "to the start",
    earlier: "one place earlier",
    later: "one place later",
    end: "to the end",
  };
  const reorderSelected = (d: MoveDirection) => {
    const before = target(d);
    if (before === undefined) return;
    const ids = selection.orderedIds();
    void dnd.movePhotos(ids, before);
    setMoveStatus(`${plural(ids.length, "photo")} moved ${MOVED[d]}`);
  };

  /** Keyboard of the grid: arrows move the selection (with Alt: the selected photos), Ctrl+A, Escape, Delete, Enter. */
  const onKey = (e: KeyboardEvent, columns: number) => {
    const action = gridKeyAction(e, columns);
    if (!action) return;
    switch (action.kind) {
      case "move":
        e.preventDefault();
        selection.move(action.step, action.extend);
        break;
      case "reorder":
        // Also keeps Alt+← from going back in the browser's history.
        e.preventDefault();
        reorderSelected(action.direction);
        break;
      case "select-all":
        e.preventDefault();
        selection.selectAll();
        break;
      case "clear":
        selection.clear();
        break;
      case "delete":
        if (selected().length === 0) return;
        e.preventDefault();
        setConfirmDelete(true);
        break;
      case "open": {
        const only = selected().length === 1 ? selected()[0] : undefined;
        if (only) photoView.open(only.id);
        break;
      }
    }
  };

  const deleteSelected = () =>
    run(async () => {
      await lib.deletePhotos(selection.ids());
      leaveSelection();
      setConfirmDelete(false);
    }, "Photos moved to the trash");

  /** In an album: chosen covers and first photo (default cover), for the inspector button. */
  const coverContext = () => {
    const id = albumId();
    return id !== null && album.data
      ? { albumId: id, covers: album.data.cover_photo_ids, firstId: items()[0]?.id ?? null, sets: ancestorSets(tree.data ?? [], id) }
      : null;
  };
  const groupCounts = () => {
    if (view().kind !== "group") return null;
    const list = cards.data ?? [];
    const sets = list.filter((c) => c.album_type === "set").length;
    return { albums: list.length - sets, sets };
  };
  const onCollectionDeleted = (deleted: AlbumDetail) => {
    setSelectedCard(null);
    if (albumId() === deleted.id) navigate(deleted.parent_id ? albumHref(deleted.parent_id) : appHref("/library"));
  };

  const filtered = () => !!ui().q || !!ui().visibility;
  const emptyMessage = () => {
    if (filtered()) return "No results for these criteria.";
    if (view().kind === "all") return "The library is empty. Import your first photos.";
    if (view().kind === "album") return "This album is empty. Import photos or add some from the library.";
    if (view().kind === "category") return "No photo in this category yet. Select photos and file them under it in the inspector.";
    if (view().kind === "tag") return "No photo carries this tag.";
    return "Nothing to show here yet.";
  };

  /** The left column: a column from a tablet up, a sheet on a phone (a component: mounted in one place at a time). */
  const LibrarySidebar = () => (
    <Sidebar
      view={view()}
      tree={tree.data ?? []}
      archive={archive.data ?? []}
      trashCount={trashCount()}
      categories={categories.data ?? []}
      onCreate={() => {
        setLibraryMenu(false);
        create.open();
      }}
      onCreateCategory={createCategory}
      onFilesDrop={(id, title, files, folders) => importFiles(files, folders, { id, title })}
    />
  );
  /** The inspector: a column on a desktop, a sheet below (`embedded`). */
  const LibraryInspector = (p: { embedded?: boolean }) => (
    <InspectorPanel
      selected={selected()}
      total={screen.total()}
      title={screen.title()}
      latestUpload={screen.latest.data}
      tree={tree.data ?? []}
      cover={coverContext()}
      inspectedId={selectedCard() ?? albumId()}
      group={groupCounts()}
      onDeleted={onCollectionDeleted}
      category={screen.category()}
      onCategoryDeleted={() => navigate(appHref("/library"))}
      onImport={() => setImportOpen(true)}
      embedded={p.embedded}
    />
  );

  return (
    <div class="grid h-full grid-cols-1 md:grid-cols-[230px_minmax(0,1fr)] lg:grid-cols-[240px_minmax(0,1fr)_310px]">
      <Show when={wide()}>
        <div class="flex min-h-0 flex-col border-r border-border bg-panel">
          <div class="flex h-11.5 shrink-0 items-center border-b border-border px-4 text-[13px] font-medium">Library</div>
          <div class="min-h-0 flex-1">
            <LibrarySidebar />
          </div>
        </div>
      </Show>

      <Show when={view().kind !== "tags"} fallback={<TagsScreen tags={allTags.data} pending={allTags.isPending} />}>
        <Show when={view().kind !== "trash"} fallback={<TrashScreen content={trash.data} pending={trash.isPending} ui={ui()} />}>
          <main class="flex min-h-0 min-w-0 flex-col">
            <LibraryToolbar
              title={screen.title()}
              selectedCount={selected().length}
              inAlbum={inAlbum()}
              allFavorite={selected().length > 0 && selected().every((p) => p.favorite)}
              allFeatured={selected().length > 0 && selected().every((p) => p.featured)}
              tree={tree.data ?? []}
              ui={ui()}
              onUi={patchUi}
              actions={actions}
              photoView={photoShown()}
              reorder={canReorder() ? { can: (d) => target(d) !== undefined, run: reorderSelected } : undefined}
              onLibraryMenu={wide() ? undefined : () => setLibraryMenu(true)}
              onDetails={desktop() ? undefined : () => setDetails(true)}
            />
            <div
              class="relative min-h-0 flex-1"
              onDragEnter={fileDrop.handlers.onDragEnter}
              onDragOver={fileDrop.handlers.onDragOver}
              onDragLeave={fileDrop.handlers.onDragLeave}
              onDrop={fileDrop.handlers.onDrop}
            >
              <Show
                when={!showsCards()}
                fallback={
                  <AlbumCards
                    cards={cards.data ?? []}
                    size={Math.max(ui().thumb, 110)}
                    parentId={view().kind === "album" ? albumId() : null}
                    selectedId={selectedCard()}
                    payloadFor={albumPayload}
                    onSelect={setSelectedCard}
                    onOpen={(c) => navigate(albumHref(c.id))}
                    onFilesDrop={(c, files, folders) => importFiles(files, folders, { id: c.id, title: c.title || "Untitled" })}
                    empty={
                      view().kind === "group"
                        ? "No collection in this group."
                        : "This set is empty: drag albums into it from the left column, or create some with the + button."
                    }
                  />
                }
              >
                <Show
                  when={view().kind !== "featured-albums"}
                  fallback={
                    <FeaturedAlbums
                      albums={featuredAlbums.data ?? []}
                      onMove={(id, beforeId) => void run(() => lib.moveFeaturedAlbums([id], beforeId))}
                    />
                  }
                >
                  <PhotoListState
                    query={photos}
                    empty={items().length === 0}
                    emptyMessage={emptyMessage()}
                    canImport={!filtered()}
                    onImport={() => setImportOpen(true)}
                  >
                    <Show
                      when={photoShown()}
                      fallback={
                        <PhotoGrid
                          items={items()}
                          selected={selection.sel().selected}
                          thumb={ui().thumb}
                          mode={ui().mode}
                          sort={screen.sortKey()}
                          onSelect={selection.click}
                          onKey={onKey}
                          onOpen={(p) => photoView.open(p.id)}
                          hasMore={photos.hasNextPage}
                          loadingMore={photos.isFetchingNextPage}
                          onLoadMore={() => photos.fetchNextPage()}
                          coverIds={inAlbum() && album.data ? new Set(album.data.cover_photo_ids) : undefined}
                          defaultCoverId={items()[0]?.id ?? null}
                          onPointerDownItem={dnd.startPhotoDrag}
                          draggingIds={dnd.draggingIds()}
                          dropSlot={dnd.dropSlot()}
                          compact={!wide()}
                          onTap={onTap}
                          onLongPress={onLongPress}
                        />
                      }
                    >
                      <Show when={photoView.photo()} fallback={<p class="p-8 text-center text-muted-foreground">Loading…</p>}>
                        {(p) => (
                          <PhotoStage
                            photo={p()}
                            onStep={photoView.step}
                            onClose={photoView.close}
                            onFocal={(focal) => saveFocal(p().id, focal)}
                          />
                        )}
                      </Show>
                    </Show>
                  </PhotoListState>
                </Show>
              </Show>
              <Show when={fileDrop.active()}>
                <div
                  class="pointer-events-none absolute inset-2 z-20 flex items-center justify-center rounded-lg border-2 border-dashed border-primary bg-primary/10 backdrop-blur-[1px]"
                  data-testid="file-drop-overlay"
                >
                  <p class="rounded-md bg-panel-2 px-4 py-2 text-[13px] font-medium shadow-lg">
                    Drop to import{" "}
                    <Show when={screen.destination()} fallback="into the library">
                      {(dest) => <>into "{dest().title}"</>}
                    </Show>
                  </p>
                </div>
              </Show>
              <Show when={dnd.reorderHint()}>
                <p
                  class="pointer-events-none absolute inset-x-0 top-2 z-20 mx-auto w-fit rounded-md border border-border bg-panel-2 px-3 py-1.5 text-xs shadow-lg"
                  data-testid="reorder-hint"
                >
                  Dropping between photos switches this album to the manual order, starting from the order shown.
                </p>
              </Show>
            </div>
            <Show
              when={selectMode()}
              fallback={
                <BottomBar
                  cards={showsCards()}
                  featured={view().kind === "featured"}
                  inAlbum={inAlbum()}
                  sortKey={screen.sortKey()}
                  desc={screen.desc()}
                  onSort={onSort}
                  onToggleDesc={onToggleDesc}
                  total={screen.total()}
                  loaded={items().length}
                  selectedCount={selected().length}
                  onSelectAll={selection.selectAll}
                  onClear={selection.clear}
                  thumb={ui().thumb}
                  onThumb={(thumb) => patchUi({ thumb })}
                  mode={displayMode()}
                  onMode={onDisplayMode}
                  onImport={desktop() ? undefined : () => setImportOpen(true)}
                  canShowPhoto={selected().length > 0}
                  photo={
                    photoShown()
                      ? {
                          position: photoView.position(),
                          total: screen.total(),
                          hasPrevious: photoView.hasPrevious(),
                          hasNext: photoView.hasNext(),
                          onStep: photoView.step,
                        }
                      : null
                  }
                />
              }
            >
              <SelectionBar
                count={selected().length}
                total={screen.total()}
                onClear={leaveSelection}
                onSelectAll={selection.selectAll}
                onDetails={desktop() ? undefined : () => setDetails(true)}
                onDelete={() => setConfirmDelete(true)}
              />
            </Show>
          </main>

          <Show when={desktop()}>
            <LibraryInspector />
          </Show>
        </Show>
      </Show>

      <Sheet open={libraryMenu() && !wide()} onOpenChange={setLibraryMenu}>
        <SheetContent side="left" title="Library">
          <LibrarySidebar />
        </SheetContent>
      </Sheet>
      <Sheet open={details() && !desktop() && view().kind !== "tags" && view().kind !== "trash"} onOpenChange={setDetails}>
        <SheetContent side={wide() ? "right" : "bottom"} title="Details">
          <LibraryInspector embedded />
        </SheetContent>
      </Sheet>

      <p class="sr-only" aria-live="polite" data-testid="move-status">
        {moveStatus()}
      </p>
      <DragLayer />
      <UploadTray />
      <ImportDialog open={importOpen()} onOpenChange={setImportOpen} album={screen.destination()} />
      <CollectionDialog
        open={create.isOpen()}
        onOpenChange={create.setOpen}
        tree={tree.data ?? []}
        categories={categories.data ?? []}
        recentTags={(allTags.data ?? []).map((t) => t.name)}
        defaultVisibility={(defaultCollectionVisibility.data as Visibility | null | undefined) ?? "private"}
        defaultParent={isSet() ? albumId() : null}
        busy={create.busy()}
        error={create.error()}
        onSubmit={create.submit}
      />
      <ConfirmDialog
        open={confirmDelete()}
        onOpenChange={setConfirmDelete}
        title={`Delete ${plural(selected().length, "photo")}?`}
        confirmLabel="Delete"
        busy={busy()}
        onConfirm={() => void deleteSelected()}
      >
        The photos disappear from the library and the site. They are moved to the trash: you can restore them as long as you have not
        emptied it.
      </ConfirmDialog>
    </div>
  );
}
