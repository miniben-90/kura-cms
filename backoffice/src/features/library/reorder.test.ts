import { describe, expect, it } from "vitest";
import { moveInPages, moveTarget, reorderIds } from "./reorder";

describe("reorderIds (same rule as the server)", () => {
  const cur = [1, 2, 3, 4, 5];
  it("before a destination, or at the end", () => {
    expect(reorderIds(cur, [4], 2)).toEqual([1, 4, 2, 3, 5]);
    expect(reorderIds(cur, [1], null)).toEqual([2, 3, 4, 5, 1]);
    expect(reorderIds(cur, [5], 1)).toEqual([5, 1, 2, 3, 4]);
    expect(reorderIds(cur, [2, 4], 1)).toEqual([2, 4, 1, 3, 5]);
    expect(reorderIds(cur, [4, 2], 5)).toEqual([1, 3, 4, 2, 5]);
    expect(reorderIds(cur, [2, 3], 4)).toEqual(cur);
  });
  it("inconsistent requests: null", () => {
    expect(reorderIds(cur, [9], null)).toBeNull();
    expect(reorderIds(cur, [1], 9)).toBeNull();
    expect(reorderIds(cur, [1, 2], 2)).toBeNull();
    expect(reorderIds(cur, [1, 1], null)).toBeNull();
  });
});

describe("moveInPages", () => {
  const page = (ids: number[]) => ({ data: ids.map((id) => ({ id })), meta: { page: 1 } });
  const ids = (pages: ReturnType<typeof page>[]) => pages.map((p) => p.data.map((i) => i.id));

  it("moves across pages while keeping their size", () => {
    const pages = [page([1, 2, 3]), page([4, 5, 6]), page([7])];
    expect(ids(moveInPages(pages, [7], 2, true)!)).toEqual([[1, 7, 2], [3, 4, 5], [6]]);
    expect(ids(moveInPages(pages, [1], 6, true)!)).toEqual([[2, 3, 4], [5, 1, 6], [7]]);
    expect(moveInPages(pages, [1], 6, true)![1]!.meta).toEqual({ page: 1 });
  });
  it("at the end: only if everything is loaded", () => {
    const pages = [page([1, 2]), page([3])];
    expect(ids(moveInPages(pages, [1], null, true)!)).toEqual([[2, 3], [1]]);
    expect(moveInPages(pages, [1], null, false)).toBeNull();
  });
  it("item not loaded: no optimistic update", () => {
    expect(moveInPages([page([1, 2])], [99], 1, true)).toBeNull();
    expect(moveInPages([page([1, 2])], [1], 99, true)).toBeNull();
  });
  it("does not modify the original", () => {
    const pages = [page([1, 2, 3])];
    moveInPages(pages, [3], 1, true);
    expect(ids(pages)).toEqual([[1, 2, 3]]);
  });
});

describe("moveTarget (keyboard and menu moves)", () => {
  const order = [1, 2, 3, 4, 5];
  /** The order after the move, through the same rule as the server. */
  const apply = (moved: number[], dir: Parameters<typeof moveTarget>[2], opts?: Parameters<typeof moveTarget>[3]) => {
    const before = moveTarget(order, moved, dir, opts);
    // The block goes in the order shown, as the selection gives it (`orderedIds`).
    return before === undefined
      ? "nothing"
      : reorderIds(
          order,
          order.filter((id) => moved.includes(id)),
          before,
        );
  };

  it("one item: start, earlier, later, end", () => {
    expect(apply([3], "start")).toEqual([3, 1, 2, 4, 5]);
    expect(apply([3], "earlier")).toEqual([1, 3, 2, 4, 5]);
    expect(apply([3], "later")).toEqual([1, 2, 4, 3, 5]);
    expect(apply([3], "end")).toEqual([1, 2, 4, 5, 3]);
    expect(apply([4], "later")).toEqual([1, 2, 3, 5, 4]);
  });

  it("nothing to do at the edges", () => {
    expect(apply([1], "start")).toBe("nothing");
    expect(apply([1], "earlier")).toBe("nothing");
    expect(apply([5], "later")).toBe("nothing");
    expect(apply([5], "end")).toBe("nothing");
    expect(apply([1, 2], "start")).toBe("nothing");
    expect(apply([], "later")).toBe("nothing");
  });

  it("several items move as one block, in the order shown", () => {
    expect(apply([4, 2], "earlier")).toEqual([2, 4, 1, 3, 5]);
    expect(apply([2, 4], "later")).toEqual([1, 3, 5, 2, 4]);
    expect(apply([2, 4], "start")).toEqual([2, 4, 1, 3, 5]);
    expect(apply([1, 3], "end")).toEqual([2, 4, 5, 1, 3]);
    // Scattered at the start: gathered there (not "nothing").
    expect(apply([1, 3], "start")).toEqual([1, 3, 2, 4, 5]);
  });

  it("more items to load: the end goes to the server, the last loaded one cannot move after an unknown item", () => {
    expect(moveTarget(order, [5], "end", { complete: false })).toBeNull();
    expect(moveTarget(order, [3], "end", { complete: false })).toBeNull();
    expect(moveTarget(order, [4], "later", { complete: false }), "after 5, unknown").toBeUndefined();
    expect(moveTarget(order, [3], "later", { complete: false })).toBe(5);
  });

  it("shown order and full order differ (root collections shown per visibility)", () => {
    // Full order 1..6; shown: the public ones 1, 3, 5 (2, 4, 6 are private).
    const global = [1, 2, 3, 4, 5, 6];
    const shown = [1, 3, 5];
    expect(moveTarget(shown, [3], "earlier", { global })).toBe(1);
    expect(moveTarget(shown, [3], "later", { global }), "after 5 = before 6").toBe(6);
    expect(moveTarget(shown, [1], "end", { global })).toBe(6);
    expect(moveTarget(shown, [3], "start", { global })).toBe(1);
    expect(moveTarget([1, 3, 6], [1], "end", { global }), "after the last of the full order").toBeNull();
  });
});
