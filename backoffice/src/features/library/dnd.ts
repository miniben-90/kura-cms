import type { Visibility } from "@/api/client";
import { createDnd } from "@/lib/dnd";

/** What can be grabbed: photos (from the grid) or an album (from the left column). */
export type Payload =
  | { kind: "photos"; ids: number[]; thumbs: string[]; fromAlbum: number | null }
  | { kind: "album"; id: number; label: string; visibility: Visibility; descendants: ReadonlySet<number> }
  /** Items grabbed in the trash: to restore (possibly into an album). */
  | { kind: "trashed"; photoIds: number[]; albumIds: number[]; thumbs: string[] };

/** Where things can be dropped. `anchorId`/`side` are only used to draw the indicator. */
export type Target =
  /** Reorder among the photos shown: in the open album (`albumId`), or in the featured order (`albumId` null). */
  | { kind: "photo-slot"; albumId: number | null; beforeId: number | null; anchorId: number; side: "before" | "after" }
  | { kind: "album-add"; albumId: number; layout: "row" | "card" }
  /** "Trash" entry of the left column. */
  | { kind: "trash" }
  /** Restore: on "Content" (`albumId` null) or on an album (the photo is also added to it). */
  | { kind: "restore"; albumId: number | null }
  | {
      kind: "album-move";
      id: number;
      parentId: number | null;
      beforeId: number | null;
      rowId: number;
      pos: "before" | "after" | "inside";
      layout: "row" | "card";
    };

/** Set by the page: the album whose photos can be reordered by drag and drop, whatever its sort (a sort by field
 * becomes the manual order on the first drop, `from_current_sort`), otherwise `null`; `reorderFeatured`: the
 * "Featured" view, whose photos are reordered in the featured order of the site. */
export const dndContext: { reorderAlbumId: number | null; reorderFeatured: boolean } = { reorderAlbumId: null, reorderFeatured: false };

const num = (v: string | undefined): number | null => (v === undefined || v === "" ? null : Number(v));
const idOf = (el: HTMLElement) => Number(el.dataset.photoId);
const layoutOf = (row: HTMLElement): "row" | "card" => (row.dataset.layout === "card" ? "card" : "row");

/** Element (or `null`) of the photo list closest to the pointer. */
function nearestPhoto(list: HTMLElement, under: Element | null, x: number, y: number): HTMLElement | null {
  const direct = under?.closest<HTMLElement>("[data-photo-id]");
  if (direct && list.contains(direct)) return direct;
  let best: HTMLElement | null = null;
  let bestDistance = Infinity;
  for (const item of list.querySelectorAll<HTMLElement>("[data-photo-id]")) {
    const r = item.getBoundingClientRect();
    const dx = x - (r.left + r.width / 2);
    const dy = y - (r.top + r.height / 2);
    const d = dx * dx + dy * dy;
    if (d < bestDistance) [best, bestDistance] = [item, d];
  }
  return best;
}

/** Photos: they can only be dropped on a standard album (addition), or among themselves in the open album (reorder). */
function resolvePhotos(payload: Extract<Payload, { kind: "photos" }>, under: Element | null, x: number, y: number): Target | null {
  const row = under?.closest<HTMLElement>("[data-album-row]");
  if (row) {
    return row.dataset.albumType === "standard"
      ? { kind: "album-add", albumId: Number(row.dataset.albumRow), layout: layoutOf(row) }
      : null;
  }
  const albumId = dndContext.reorderAlbumId;
  const list = under?.closest<HTMLElement>("[data-photo-list]");
  if ((albumId === null && !dndContext.reorderFeatured) || !list) return null;
  const item = nearestPhoto(list, under, x, y);
  if (!item) return null;
  const dragged = new Set(payload.ids);
  const id = idOf(item);
  if (dragged.has(id)) return null;
  const r = item.getBoundingClientRect();
  // Grid: horizontal comparison; list (one photo per row): vertical.
  const before = list.dataset.mode === "list" ? y < r.top + r.height / 2 : x < r.left + r.width / 2;
  if (before) return { kind: "photo-slot", albumId, beforeId: id, anchorId: id, side: "before" };
  // After: just before the next photo that is not moved itself (otherwise the destination would be moved).
  let next = item.nextElementSibling as HTMLElement | null;
  while (next && (!next.dataset.photoId || dragged.has(idOf(next)))) next = next.nextElementSibling as HTMLElement | null;
  return { kind: "photo-slot", albumId, beforeId: next ? idOf(next) : null, anchorId: id, side: "after" };
}

/** Albums: before/after a sibling (top or bottom of the row), or inside a set (middle of the row). */
function resolveAlbum(payload: Extract<Payload, { kind: "album" }>, under: Element | null, x: number, y: number): Target | null {
  const row = under?.closest<HTMLElement>("[data-album-row]");
  if (!row) return null;
  const rowId = Number(row.dataset.albumRow);
  if (rowId === payload.id || payload.descendants.has(rowId)) return null;
  const parentId = num(row.dataset.parent);
  const isSet = row.dataset.albumType === "set";
  const r = row.getBoundingClientRect();
  // Tree row: look at the vertical axis; grid card: the horizontal one (before = on the left).
  const f = row.dataset.layout === "card" ? (x - r.left) / Math.max(r.width, 1) : (y - r.top) / Math.max(r.height, 1);
  const pos: "before" | "after" | "inside" = f < 0.3 ? "before" : f > 0.7 ? "after" : isSet ? "inside" : f < 0.5 ? "before" : "after";
  const layout = layoutOf(row);
  if (pos === "inside") return { kind: "album-move", id: payload.id, parentId: rowId, beforeId: null, rowId, pos, layout };
  // At the root, albums are grouped by visibility: reordering only happens within a group.
  if (parentId === null && row.dataset.group !== payload.visibility) return null;
  const beforeId = pos === "before" ? rowId : num(row.dataset.nextSibling);
  if (beforeId === payload.id) return null; // already in place
  return { kind: "album-move", id: payload.id, parentId, beforeId, rowId, pos, layout };
}

/** Trash items: dropped on "Content" (restore) or on a standard album (restore + addition, photos only). */
function resolveTrashed(payload: Extract<Payload, { kind: "trashed" }>, under: Element | null): Target | null {
  if (under?.closest("[data-restore-drop]")) return { kind: "restore", albumId: null };
  const row = under?.closest<HTMLElement>("[data-album-row]");
  if (row?.dataset.albumType === "standard" && payload.photoIds.length > 0)
    return { kind: "restore", albumId: Number(row.dataset.albumRow) };
  return null;
}

export function resolveTarget(payload: Payload, under: Element | null, x: number, y: number): Target | null {
  if (payload.kind === "trashed") return resolveTrashed(payload, under);
  // The "Trash" entry accepts photos as well as albums.
  if (under?.closest("[data-trash-drop]")) return { kind: "trash" };
  return payload.kind === "photos" ? resolvePhotos(payload, under, x, y) : resolveAlbum(payload, under, x, y);
}

/** Wired by the page: what to do with a drop. */
export const dndHandlers: { onDrop?: (payload: Payload, target: Target) => void } = {};

export const libraryDnd = createDnd<Payload, Target>({
  resolve: resolveTarget,
  onDrop: (payload, target) => dndHandlers.onDrop?.(payload, target),
});
