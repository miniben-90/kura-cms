/** Cover of an album: chosen (`album_covers`), otherwise the first photo of the album. */
export type CoverState = "cover" | "default" | "none";

/** State of a photo: chosen cover, default cover (none chosen and first photo), or nothing. */
export function coverState(photoId: number, covers: readonly number[], firstId: number | null): CoverState {
  if (covers.includes(photoId)) return "cover";
  return covers.length === 0 && firstId === photoId ? "default" : "none";
}

/** New cover list after a click on the button: a photo that already is one is removed, otherwise it becomes THE cover. */
export function toggleCover(photoId: number, covers: readonly number[]): number[] {
  return covers.includes(photoId) ? covers.filter((c) => c !== photoId) : [photoId];
}

/** Depth of the server-side cover rule (`queries::COVER_DEPTH`): a set takes its cover up to 3 levels below. */
export const COVER_DEPTH = 3;

interface TreeNode {
  id: number;
  title?: string | null;
  album_type: string;
  children: TreeNode[];
}

/** Collections leading to `id` (from the root to the direct parent), or `null` if `id` is not in the tree. */
function pathTo<T extends TreeNode>(nodes: readonly T[], id: number, path: T[] = []): T[] | null {
  for (const n of nodes) {
    if (n.id === id) return path;
    const found = pathTo(n.children as T[], id, [...path, n]);
    if (found) return found;
  }
  return null;
}

/**
 * Sets whose cover can be chosen among the photos of album `id`: its set ancestors, at most
 * `COVER_DEPTH` levels up (the server rejects beyond), from the closest to the farthest.
 */
export function ancestorSets(tree: readonly TreeNode[], id: number): { id: number; title: string }[] {
  const path = pathTo(tree, id) ?? [];
  return path
    .slice(-COVER_DEPTH)
    .reverse()
    .filter((n) => n.album_type === "set")
    .map((n) => ({ id: n.id, title: n.title || "Untitled" }));
}

export type CoverSource = "chosen" | "own" | "child";

/** Where the shown cover comes from, in one sentence. `titleOf` gives the title of the collection providing it. */
export function coverOrigin(source: CoverSource, fromAlbumId: number, titleOf: (id: number) => string): string {
  if (source === "chosen") return "Chosen cover.";
  if (source === "own") return "Default: first photo of the album.";
  return `Default: cover of "${titleOf(fromAlbumId)}".`;
}

/** What the site shows compared with the administration cover: the same, another one, or none. */
export type PublicCover = "same" | "other" | "none";

export function publicCoverStatus(coverId: number | null | undefined, publicId: number | null | undefined): PublicCover | null {
  if (coverId == null) return null;
  if (publicId === coverId) return "same";
  return publicId == null ? "none" : "other";
}

/** "Album" context of the inspector: chosen covers and first photo (default cover). */
export interface CoverContext {
  albumId: number;
  covers: number[];
  firstId: number | null;
  /** Sets containing the album (`ancestorSets`): the photo can also become their cover. */
  sets: { id: number; title: string }[];
}
