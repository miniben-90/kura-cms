import { useNavigate } from "@solidjs/router";
import { createEffect, createMemo, onSettled } from "solid-js";
import { errorMessage, type Photo } from "@/api/client";
import { notify } from "@/components/ui/toast";
import { appHref } from "@/lib/path";
import { plural } from "@/lib/text";
import { albumTitles } from "./albumTree";
import { dndContext, dndHandlers, libraryDnd, type Payload, type Target } from "./dnd";
import { guardWindowFileDrops } from "./fileImport";
import { viewPath } from "./model";
import { useLibraryActions } from "./queries";
import { expandSet } from "./Sidebar";
import { uploads } from "./uploads";
import type { LibraryScreen } from "./useLibraryScreen";
import type { Selection } from "./useSelection";

type Run = (fn: () => Promise<unknown>, success?: string) => Promise<boolean>;

/**
 * Internal drag and drop of the library (photos among themselves, photos to an album or the trash, albums in the
 * tree, restoring from the trash), plus the end of the desktop uploads. See docs/BACKOFFICE.md, "Drag and drop".
 */
export function useLibraryDnd(screen: LibraryScreen, selection: Selection<Photo>, run: Run) {
  const navigate = useNavigate();
  const lib = useLibraryActions();
  const { albumId, items } = screen;

  // Any album that holds photos (not a set): a sort by field becomes the manual order on the first drop.
  createEffect(
    () => (screen.inPhotoAlbum() ? albumId() : null),
    (id) => {
      dndContext.reorderAlbumId = id;
    },
  );
  createEffect(
    () => screen.view().kind === "featured",
    (featured) => {
      dndContext.reorderFeatured = featured;
    },
  );

  const dragPayload = createMemo(() => libraryDnd.state()?.payload);
  const draggingIds = createMemo(() => {
    const p = dragPayload();
    return p?.kind === "photos" ? new Set(p.ids) : undefined;
  });
  const dropSlot = createMemo(
    () => {
      const t = libraryDnd.state()?.target;
      return t?.kind === "photo-slot" ? { anchorId: t.anchorId, side: t.side } : null;
    },
    { equals: (a, b) => a?.anchorId === b?.anchorId && a?.side === b?.side },
  );
  /** Dragging photos in an album sorted by a field: dropping between photos will switch it to the manual order. */
  const reorderHint = () => dragPayload()?.kind === "photos" && screen.inPhotoAlbum() && screen.albumSort().key !== "manual";

  const startPhotoDrag = (p: Photo, e: PointerEvent) => {
    libraryDnd.begin(
      e,
      (): Payload => {
        const ids = selection.isSelected(p.id) ? selection.orderedIds() : [p.id];
        const byId = new Map(items().map((i) => [i.id, i]));
        return { kind: "photos", ids, thumbs: ids.slice(0, 3).map((id) => byId.get(id)?.urls.small ?? ""), fromAlbum: albumId() };
      },
      // Grabbing an unselected photo selects it (as in Koken).
      () => {
        if (!selection.isSelected(p.id)) selection.only(p.id);
      },
    );
  };

  /** Reorders in the open album: the screen changes right away, then the server confirms (or the data is re-read on failure). */
  const reorderPhotos = async (ids: number[], beforeId: number | null) => {
    const id = albumId();
    if (id === null) return;
    const switching = screen.albumSort().key !== "manual";
    try {
      await lib.reorderAlbumPhotos(screen.photosCacheKey(), id, ids, beforeId, !screen.photos.hasNextPage, switching);
      if (switching) notify("This album now uses the manual order (the order shown, with your move).");
    } catch (e) {
      notify(errorMessage(e), "error");
    }
  };

  /** Reorders in the "Featured" view: the order of the site (home, /featured). */
  const moveFeatured = async (ids: number[], beforeId: number | null) => {
    try {
      await lib.moveFeaturedPhotos(screen.photosCacheKey(), ids, beforeId, !screen.photos.hasNextPage);
    } catch (e) {
      notify(errorMessage(e), "error");
    }
  };

  const titleOf = (id: number) => albumTitles(screen.tree.data ?? []).get(id) ?? "the album";

  const onDrop = (payload: Payload, target: Target): void => {
    if (payload.kind === "photos" && target.kind === "album-add") {
      if (payload.fromAlbum === target.albumId) {
        notify("These photos are already in this album", "info");
        return;
      }
      void run(
        () => lib.addToAlbum(target.albumId, payload.ids),
        `${plural(payload.ids.length, "photo")} added to "${titleOf(target.albumId)}"`,
      );
      return;
    }
    if (payload.kind === "photos" && target.kind === "photo-slot") {
      void (target.albumId === null ? moveFeatured(payload.ids, target.beforeId) : reorderPhotos(payload.ids, target.beforeId));
      return;
    }
    if (target.kind === "trash" && payload.kind === "photos") {
      void run(() => lib.deletePhotos(payload.ids), `${plural(payload.ids.length, "photo")} moved to the trash`);
      return;
    }
    if (target.kind === "trash" && payload.kind === "album") {
      void run(async () => {
        await lib.deleteAlbum(payload.id);
        const open = albumId();
        if (open !== null && (open === payload.id || payload.descendants.has(open))) navigate(appHref(viewPath({ kind: "all" })));
      }, `"${payload.label}" moved to the trash`);
      return;
    }
    if (payload.kind === "trashed" && target.kind === "restore") {
      const n = payload.photoIds.length + payload.albumIds.length;
      const where = target.albumId !== null ? ` to "${titleOf(target.albumId)}"` : "";
      void run(
        async () => {
          await lib.restoreTrash(payload.photoIds, payload.albumIds);
          if (target.albumId !== null && payload.photoIds.length > 0) await lib.addToAlbum(target.albumId, payload.photoIds);
        },
        `${n > 1 ? `${n} items restored` : "Item restored"}${where}`,
      );
      return;
    }
    if (payload.kind === "album" && target.kind === "album-move") {
      if (target.pos === "inside" && target.parentId !== null) expandSet(target.parentId);
      void run(() => lib.moveAlbum(target.id, target.parentId, target.beforeId));
    }
  };

  // Registered once mounted (and removed on unmount), so that a remounted screen never loses its handlers.
  onSettled(() => {
    dndHandlers.onDrop = onDrop;
    uploads.onFinished(async ({ ok, failed }) => {
      await lib.refresh();
      if (ok) notify(`${plural(ok, "photo")} imported`);
      if (failed) notify(`${plural(failed, "file")} rejected — see the import panel`, "error");
    });
    const unguard = guardWindowFileDrops();
    return () => {
      dndHandlers.onDrop = undefined;
      uploads.onFinished(undefined);
      libraryDnd.cancel();
      unguard();
    };
  });

  /** Moves photos just before `beforeId` (`null`: the end) in the open album or the "Featured" view: the drop's move. */
  const movePhotos = (ids: number[], beforeId: number | null) =>
    screen.view().kind === "featured" ? moveFeatured(ids, beforeId) : reorderPhotos(ids, beforeId);

  return { draggingIds, dropSlot, reorderHint, startPhotoDrag, movePhotos };
}
