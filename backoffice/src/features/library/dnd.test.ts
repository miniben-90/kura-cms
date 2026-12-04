import { beforeEach, describe, expect, it } from "vitest";
import { dndContext, resolveTarget, type Payload } from "./dnd";

interface Box {
  left: number;
  top: number;
  width: number;
  height: number;
}

/** DOM element whose geometry is simulated (jsdom does no layout). */
function el(tag: string, attrs: Record<string, string>, box: Box, parent?: HTMLElement): HTMLElement {
  const e = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs)) e.setAttribute(k, v);
  e.getBoundingClientRect = () => ({
    ...box,
    right: box.left + box.width,
    bottom: box.top + box.height,
    x: box.left,
    y: box.top,
    toJSON() {},
  });
  (parent ?? document.body).appendChild(e);
  return e;
}

const photos = (ids: number[]): Payload => ({ kind: "photos", ids, thumbs: [], fromAlbum: null });
const album = (id: number, over: Partial<Extract<Payload, { kind: "album" }>> = {}): Payload => ({
  kind: "album",
  id,
  label: `A${id}`,
  visibility: "public",
  descendants: new Set(),
  ...over,
});

beforeEach(() => {
  document.body.innerHTML = "";
  dndContext.reorderAlbumId = null;
  dndContext.reorderFeatured = false;
});

describe("photos on the left column", () => {
  it("a standard album accepts the addition, a set does not", () => {
    const std = el("div", { "data-album-row": "5", "data-album-type": "standard" }, { left: 0, top: 0, width: 200, height: 30 });
    const set = el("div", { "data-album-row": "6", "data-album-type": "set" }, { left: 0, top: 40, width: 200, height: 30 });
    expect(resolveTarget(photos([1]), std, 10, 10)).toEqual({ kind: "album-add", albumId: 5, layout: "row" });
    expect(resolveTarget(photos([1]), set, 10, 50)).toBeNull();
    // A child element of the row counts as the row.
    const inner = el("span", {}, { left: 0, top: 0, width: 10, height: 10 }, std);
    expect(resolveTarget(photos([1]), inner, 5, 5)).toEqual({ kind: "album-add", albumId: 5, layout: "row" });
  });
  it("outside any target: nothing", () => {
    expect(resolveTarget(photos([1]), document.body, 0, 0)).toBeNull();
    expect(resolveTarget(photos([1]), null, 0, 0)).toBeNull();
  });
});

describe("photos among themselves (manual order)", () => {
  function grid(mode: "grid" | "list" = "grid") {
    const list = el("div", { "data-photo-list": "", "data-mode": mode }, { left: 0, top: 0, width: 400, height: 400 });
    // four 100 px thumbnails on one row: 1, 2, 3, 4
    const items = [1, 2, 3, 4].map((id, i) =>
      el(
        "div",
        { "data-photo-id": String(id) },
        mode === "grid" ? { left: i * 100, top: 0, width: 100, height: 100 } : { left: 0, top: i * 40, width: 400, height: 40 },
        list,
      ),
    );
    return { list, items };
  }

  it("disabled outside the manual order", () => {
    const { items } = grid();
    expect(resolveTarget(photos([1]), items[1]!, 120, 50)).toBeNull();
  });

  it("featured view: reorders in the featured order (no album)", () => {
    dndContext.reorderFeatured = true;
    const { items } = grid();
    expect(resolveTarget(photos([1]), items[2]!, 210, 50)).toEqual({
      kind: "photo-slot",
      albumId: null,
      beforeId: 3,
      anchorId: 3,
      side: "before",
    });
  });

  it("left half: before; right half: before the next one", () => {
    dndContext.reorderAlbumId = 9;
    const { items } = grid();
    expect(resolveTarget(photos([1]), items[2]!, 210, 50)).toEqual({
      kind: "photo-slot",
      albumId: 9,
      beforeId: 3,
      anchorId: 3,
      side: "before",
    });
    expect(resolveTarget(photos([1]), items[2]!, 290, 50)).toEqual({
      kind: "photo-slot",
      albumId: 9,
      beforeId: 4,
      anchorId: 3,
      side: "after",
    });
  });

  it("after the last one: at the end", () => {
    dndContext.reorderAlbumId = 9;
    const { items } = grid();
    expect(resolveTarget(photos([1]), items[3]!, 390, 50)).toEqual({
      kind: "photo-slot",
      albumId: 9,
      beforeId: null,
      anchorId: 4,
      side: "after",
    });
  });

  it("skips the moved photos that follow the target", () => {
    dndContext.reorderAlbumId = 9;
    const { items } = grid();
    // moving 2 and 3; dropping after 1: the destination is 4 (never a moved photo)
    expect(resolveTarget(photos([2, 3]), items[0]!, 90, 50)).toEqual({
      kind: "photo-slot",
      albumId: 9,
      beforeId: 4,
      anchorId: 1,
      side: "after",
    });
    // after 4 while moving 4 itself: hovering a moved photo = no target
    expect(resolveTarget(photos([4]), items[3]!, 390, 50)).toBeNull();
  });

  it("between two thumbnails or in the margin: the closest one", () => {
    dndContext.reorderAlbumId = 9;
    const { list } = grid();
    // the pointer is on the container, right of everything: the last thumbnail, right side => end
    expect(resolveTarget(photos([1]), list, 395, 60)).toEqual({
      kind: "photo-slot",
      albumId: 9,
      beforeId: null,
      anchorId: 4,
      side: "after",
    });
    // far left: the first one, left side
    expect(resolveTarget(photos([4]), list, 2, 60)).toEqual({ kind: "photo-slot", albumId: 9, beforeId: 1, anchorId: 1, side: "before" });
  });

  it("list view: vertical comparison", () => {
    dndContext.reorderAlbumId = 9;
    const { items } = grid("list");
    expect(resolveTarget(photos([1]), items[2]!, 100, 85)).toEqual({
      kind: "photo-slot",
      albumId: 9,
      beforeId: 3,
      anchorId: 3,
      side: "before",
    });
    expect(resolveTarget(photos([1]), items[2]!, 100, 115)).toEqual({
      kind: "photo-slot",
      albumId: 9,
      beforeId: 4,
      anchorId: 3,
      side: "after",
    });
  });
});

describe("albums in the tree", () => {
  // Deep Sky (set, root) > [M31, M42]; Comets (set, root); Carnet (root album, private)
  const row = (id: number, type: string, parent: string, next: string, top: number, group = "public") =>
    el(
      "div",
      { "data-album-row": String(id), "data-album-type": type, "data-parent": parent, "data-next-sibling": next, "data-group": group },
      { left: 0, top, width: 200, height: 100 },
    );

  it("top of the row: before; bottom: after (before the next sibling)", () => {
    const m31 = row(31, "standard", "10", "42", 0);
    expect(resolveTarget(album(99), m31, 5, 10)).toEqual({
      kind: "album-move",
      id: 99,
      parentId: 10,
      beforeId: 31,
      rowId: 31,
      pos: "before",
      layout: "row",
    });
    expect(resolveTarget(album(99), m31, 5, 90)).toEqual({
      kind: "album-move",
      id: 99,
      parentId: 10,
      beforeId: 42,
      rowId: 31,
      pos: "after",
      layout: "row",
    });
  });

  it("middle of a set: inside; middle of an album: before or after depending on the half", () => {
    const set = row(10, "set", "", "11", 0);
    expect(resolveTarget(album(99), set, 5, 50)).toEqual({
      kind: "album-move",
      id: 99,
      parentId: 10,
      beforeId: null,
      rowId: 10,
      pos: "inside",
      layout: "row",
    });
    const std = row(31, "standard", "10", "", 200);
    expect(resolveTarget(album(99), std, 5, 235)).toMatchObject({ pos: "before", beforeId: 31 });
    expect(resolveTarget(album(99), std, 5, 265)).toMatchObject({ pos: "after", beforeId: null });
  });

  it("never on itself nor on a descendant", () => {
    const self = row(10, "set", "", "", 0);
    const child = row(31, "standard", "10", "", 100);
    const payload = album(10, { descendants: new Set([31, 42]) });
    expect(resolveTarget(payload, self, 5, 50)).toBeNull();
    expect(resolveTarget(payload, child, 5, 50)).toBeNull();
    expect(resolveTarget(payload, child, 5, 5)).toBeNull();
  });

  it("already in place: no target", () => {
    // 31 is just before 42; dropping "after the previous sibling (30)" = before 31 itself
    const prev = row(30, "standard", "10", "31", 0);
    expect(resolveTarget(album(31), prev, 5, 90)).toBeNull();
  });

  it("at the root: reordering limited to the visibility group", () => {
    const privateRoot = row(50, "standard", "", "", 0, "private");
    expect(resolveTarget(album(99, { visibility: "public" }), privateRoot, 5, 5)).toBeNull();
    expect(resolveTarget(album(99, { visibility: "private" }), privateRoot, 5, 5)).toMatchObject({ parentId: null, beforeId: 50 });
    // Inside a set, no group restriction.
    const nested = row(31, "standard", "10", "", 100, "private");
    expect(resolveTarget(album(99, { visibility: "public" }), nested, 5, 105)).toMatchObject({ parentId: 10 });
    // Inside a set of any visibility: the album can be put there.
    const privateSet = row(60, "set", "", "", 300, "private");
    expect(resolveTarget(album(99, { visibility: "public" }), privateSet, 5, 350)).toMatchObject({ parentId: 60, pos: "inside" });
  });
});

describe("collection cards (grid layout)", () => {
  const card = (id: number, type: string, parent: string, next: string, left: number, group = "public") =>
    el(
      "div",
      {
        "data-album-row": String(id),
        "data-album-type": type,
        "data-parent": parent,
        "data-next-sibling": next,
        "data-group": group,
        "data-layout": "card",
      },
      { left, top: 0, width: 100, height: 120 },
    );

  it("left edge: before; right edge: after; center of a set: inside", () => {
    const a = card(1, "standard", "", "2", 0);
    expect(resolveTarget(album(99), a, 10, 60)).toMatchObject({
      kind: "album-move",
      parentId: null,
      beforeId: 1,
      pos: "before",
      layout: "card",
    });
    expect(resolveTarget(album(99), a, 90, 60)).toMatchObject({ parentId: null, beforeId: 2, pos: "after" });
    const set = card(3, "set", "", "", 200);
    expect(resolveTarget(album(99), set, 250, 5)).toMatchObject({ parentId: 3, beforeId: null, pos: "inside" });
  });

  it("the vertical axis does not matter (unlike the tree)", () => {
    const a = card(1, "standard", "", "", 0);
    expect(resolveTarget(album(99), a, 10, 2)).toMatchObject({ pos: "before" });
    expect(resolveTarget(album(99), a, 10, 118)).toMatchObject({ pos: "before" });
  });

  it("same bans: itself, descendants, other visibility group at the root", () => {
    const self = card(7, "set", "", "", 0);
    expect(resolveTarget(album(7), self, 50, 60)).toBeNull();
    expect(resolveTarget(album(7, { descendants: new Set([8]) }), card(8, "standard", "7", "", 100), 110, 60)).toBeNull();
    expect(resolveTarget(album(99, { visibility: "public" }), card(5, "standard", "", "", 300, "private"), 310, 60)).toBeNull();
  });

  it("photos dropped on a card: added to an album, rejected for a set", () => {
    const std = card(1, "standard", "", "", 0);
    const set = card(2, "set", "", "", 100);
    expect(resolveTarget(photos([4]), std, 50, 60)).toEqual({ kind: "album-add", albumId: 1, layout: "card" });
    expect(resolveTarget(photos([4]), set, 150, 60)).toBeNull();
  });
});

describe("corbeille", () => {
  const trashed = (photoIds: number[], albumIds: number[] = []): Payload => ({ kind: "trashed", photoIds, albumIds, thumbs: [] });

  it("the Trash entry accepts photos and albums, even a set", () => {
    const trash = el("a", { "data-trash-drop": "" }, { left: 0, top: 500, width: 200, height: 30 });
    const inner = el("span", {}, { left: 0, top: 500, width: 10, height: 10 }, trash);
    expect(resolveTarget(photos([1, 2]), trash, 10, 510)).toEqual({ kind: "trash" });
    expect(resolveTarget(album(4), inner, 5, 505)).toEqual({ kind: "trash" });
  });

  it("a neighboring album row stays an ordinary drop", () => {
    const row = el("div", { "data-album-row": "5", "data-album-type": "standard" }, { left: 0, top: 0, width: 200, height: 30 });
    expect(resolveTarget(photos([1]), row, 10, 10)).toEqual({ kind: "album-add", albumId: 5, layout: "row" });
  });

  it('trash items are restored on "Content"', () => {
    const all = el("div", { "data-restore-drop": "" }, { left: 0, top: 0, width: 200, height: 30 });
    expect(resolveTarget(trashed([1]), all, 10, 10)).toEqual({ kind: "restore", albumId: null });
    expect(resolveTarget(trashed([], [3]), all, 10, 10)).toEqual({ kind: "restore", albumId: null });
  });

  it("trash photos can also be dropped on a standard album, not on a set", () => {
    const std = el("div", { "data-album-row": "5", "data-album-type": "standard" }, { left: 0, top: 0, width: 200, height: 30 });
    const set = el("div", { "data-album-row": "6", "data-album-type": "set" }, { left: 0, top: 40, width: 200, height: 30 });
    expect(resolveTarget(trashed([1]), std, 10, 10)).toEqual({ kind: "restore", albumId: 5 });
    expect(resolveTarget(trashed([1]), set, 10, 50)).toBeNull();
    // Collections alone have nothing to add to an album.
    expect(resolveTarget(trashed([], [3]), std, 10, 10)).toBeNull();
  });

  it("what is already in the trash is not deleted", () => {
    const trash = el("a", { "data-trash-drop": "" }, { left: 0, top: 500, width: 200, height: 30 });
    expect(resolveTarget(trashed([1]), trash, 10, 510)).toBeNull();
  });
});
