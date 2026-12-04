import type { MoveDirection } from "@/lib/selection";

/**
 * New order after moving `moved` (in the given order) just before `before`, or to the end (`null`).
 * Same rule as the server-side `reorder`; `null` if the request is inconsistent (the server would reject it too).
 */
export function reorderIds(current: readonly number[], moved: readonly number[], before: number | null): number[] | null {
  const movedSet = new Set(moved);
  if (movedSet.size !== moved.length || moved.some((m) => !current.includes(m))) return null;
  if (before !== null && movedSet.has(before)) return null;
  const rest = current.filter((c) => !movedSet.has(c));
  const at = before === null ? rest.length : rest.indexOf(before);
  if (at < 0) return null;
  rest.splice(at, 0, ...moved);
  return rest;
}

interface PageLike<T> {
  data: T[];
}

/**
 * Applies a move to the already loaded pages (optimistic update: the interface reacts without waiting for the server).
 * `null` when it cannot be done safely: moved photo or destination not loaded, or "at the end" while there are
 * still pages to load (the real end of the album is unknown). The interface then simply re-reads the server.
 */
export function moveInPages<T extends { id: number }, P extends PageLike<T>>(
  pages: readonly P[],
  moved: readonly number[],
  before: number | null,
  complete: boolean,
): P[] | null {
  if (before === null && !complete) return null;
  const all = pages.flatMap((p) => p.data);
  const order = reorderIds(
    all.map((i) => i.id),
    moved,
    before,
  );
  if (!order) return null;
  const byId = new Map(all.map((i) => [i.id, i]));
  let offset = 0;
  return pages.map((page) => {
    const data = order.slice(offset, offset + page.data.length).flatMap((id) => {
      const item = byId.get(id);
      return item ? [item] : [];
    });
    offset += page.data.length;
    return { ...page, data };
  });
}

/**
 * Where to put `moved` for a move in `direction`: the id to place them just before, `null` for the end, `undefined` when
 * the move does nothing (already there) or cannot be done safely.
 * - `display`: the order shown, which the move follows (several items move as one block, in that order);
 * - `global`: the full order the server keeps when it differs from the one shown (the root collections are shown per
 *   visibility, but ordered together); "after X" is then "before the item that follows X there";
 * - `complete`: `false` while more items are to load: the item after the last loaded one is unknown.
 */
export function moveTarget(
  display: readonly number[],
  moved: readonly number[],
  direction: MoveDirection,
  { global = display, complete = true }: { global?: readonly number[]; complete?: boolean } = {},
): number | null | undefined {
  const movedSet = new Set(moved);
  const block = display.filter((id) => movedSet.has(id));
  const [firstId, lastId] = [block.at(0), block.at(-1)];
  if (firstId === undefined || lastId === undefined) return undefined;
  const rest = display.filter((id) => !movedSet.has(id));
  const restGlobal = global.filter((id) => !movedSet.has(id));
  /** The item that follows `id` in the full order, the moved ones aside (`null`: the end). */
  const after = (id: number) => restGlobal[restGlobal.indexOf(id) + 1] ?? (complete ? null : undefined);
  const first = display.indexOf(firstId);
  const last = display.indexOf(lastId);
  const same = (a: readonly number[]) => a.length === block.length && a.every((id, i) => id === block[i]);
  switch (direction) {
    case "start":
      return same(display.slice(0, block.length)) ? undefined : rest[0];
    case "earlier":
      return rest.filter((id) => display.indexOf(id) < first).at(-1);
    case "later": {
      const next = rest.find((id) => display.indexOf(id) > last);
      return next === undefined ? undefined : after(next);
    }
    case "end": {
      if (!complete) return null; // the server knows the real end
      if (same(display.slice(-block.length))) return undefined;
      const tail = rest.at(-1);
      return tail === undefined ? undefined : after(tail);
    }
  }
}
