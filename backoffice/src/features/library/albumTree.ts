/** Pure helpers on the album tree (`GET /albums/tree`). */
import type { AlbumNode } from "@/api/client";

/** Title of every album of the tree, by id ("Untitled" when it has none). */
export function albumTitles(nodes: readonly AlbumNode[], into = new Map<number, string>()): Map<number, string> {
  for (const n of nodes) {
    into.set(n.id, n.title || "Untitled");
    albumTitles(n.children, into);
  }
  return into;
}

/** The node of an album, at any level. */
export function findAlbumNode(nodes: readonly AlbumNode[], id: number): AlbumNode | null {
  for (const n of nodes) {
    if (n.id === id) return n;
    const found = findAlbumNode(n.children, id);
    if (found) return found;
  }
  return null;
}

/** Every album contained in `node`, at every level: an album cannot be put into one of them. */
export function descendantIds(node: AlbumNode): Set<number> {
  const ids = new Set<number>();
  const walk = (n: AlbumNode) => {
    for (const c of n.children) {
      ids.add(c.id);
      walk(c);
    }
  };
  walk(node);
  return ids;
}

/** Albums (sets excluded) flattened with their depth, for the "Add to an album" submenu. */
export function flattenAlbums(nodes: readonly AlbumNode[], depth = 0): { id: number; label: string }[] {
  return nodes.flatMap((n) => [
    ...(n.album_type === "set" ? [] : [{ id: n.id, label: `${"  ".repeat(depth)}${n.title || "Untitled"}` }]),
    ...flattenAlbums(n.children, depth + 1),
  ]);
}

/** Ids of the albums (and sets) containing the active album: to expand to show it. */
export function ancestorsOf(nodes: readonly AlbumNode[], id: number, path: number[] = []): number[] | null {
  for (const n of nodes) {
    if (n.id === id) return path;
    const found = ancestorsOf(n.children, id, [...path, n.id]);
    if (found) return found;
  }
  return null;
}

/** Every set of the tree, indented by depth ("— " per level), in tree order: to choose a parent. */
export function flattenSets(nodes: readonly AlbumNode[], depth = 0): { id: number; label: string }[] {
  return nodes.flatMap((n) => [
    ...(n.album_type === "set" ? [{ id: n.id, label: `${"— ".repeat(depth)}${n.title || "Untitled"}` }] : []),
    ...flattenSets(n.children, depth + 1),
  ]);
}

/**
 * Siblings of a collection for a move among them: `display` as the left column shows them (at the root, only those of
 * its visibility: the column groups them so), `global` as the server orders them (every root collection together).
 * `null` if the collection is not in the tree.
 */
export function siblingOrder(
  tree: readonly AlbumNode[],
  id: number,
): { parentId: number | null; display: number[]; global: number[] } | null {
  const path = ancestorsOf(tree, id);
  if (path === null) return null;
  const parentId = path.at(-1) ?? null;
  const siblings = parentId === null ? tree : (findAlbumNode(tree, parentId)?.children ?? []);
  const self = siblings.find((n) => n.id === id);
  if (!self) return null;
  const global = siblings.map((n) => n.id);
  const display = parentId === null ? siblings.filter((n) => n.visibility === self.visibility).map((n) => n.id) : global;
  return { parentId, display, global };
}
