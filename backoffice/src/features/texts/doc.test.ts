import { describe, expect, it } from "vitest";
import {
  canRedo,
  canUndo,
  createHistory,
  duplicateBlock,
  emptyDoc,
  insertAfter,
  insertBlock,
  moveBlock,
  moveBy,
  newBlock,
  parseDoc,
  photoIdsOf,
  record,
  redo,
  removeBlock,
  splitParagraph,
  summaryOf,
  uid,
  undo,
  updateBlock,
  type Block,
  type Doc,
} from "./doc";

const p = (id: string, html = ""): Block => ({ id, type: "paragraph", html, align: "left" });
const doc = (...ids: string[]): Doc => ({ version: 1, blocks: ids.map((i) => p(i)) });
const ids = (d: Doc) => d.blocks.map((b) => b.id);

describe("blocks", () => {
  it("newBlock creates each type with valid default values", () => {
    for (const t of [
      "heading",
      "paragraph",
      "image",
      "gallery",
      "quote",
      "list",
      "button",
      "separator",
      "media_text",
      "markdown",
    ] as const) {
      const b = newBlock(t, "x1");
      expect(b.type).toBe(t);
      expect(b.id).toBe("x1");
    }
    expect(newBlock("list")).toMatchObject({ items: [""] });
    expect(newBlock("heading")).toMatchObject({ level: 2 });
  });

  it("uid follows the server's id rule and does not repeat", () => {
    const seen = new Set<string>();
    for (let i = 0; i < 500; i++) {
      const id = uid();
      expect(id).toMatch(/^[A-Za-z0-9_-]{1,40}$/);
      seen.add(id);
    }
    expect(seen.size).toBe(500);
  });
});

describe("operations", () => {
  it("insertBlock places before a block, or at the end", () => {
    expect(ids(insertBlock(doc("a", "b"), p("n"), "b"))).toEqual(["a", "n", "b"]);
    expect(ids(insertBlock(doc("a", "b"), p("n"), null))).toEqual(["a", "b", "n"]);
    expect(ids(insertBlock(doc("a", "b"), p("n"), "inconnu"))).toEqual(["a", "b", "n"]);
  });

  it("insertAfter places after a block, or at the end", () => {
    expect(ids(insertAfter(doc("a", "b"), p("n"), "a"))).toEqual(["a", "n", "b"]);
    expect(ids(insertAfter(doc("a", "b"), p("n"), null))).toEqual(["a", "b", "n"]);
  });

  it("removeBlock removes; an unknown id changes nothing (same object)", () => {
    const d = doc("a", "b");
    expect(ids(removeBlock(d, "a"))).toEqual(["b"]);
    expect(removeBlock(d, "zzz")).toBe(d);
  });

  it("moveBlock moves before a block or to the end, no effect if nothing changes", () => {
    const d = doc("a", "b", "c");
    expect(ids(moveBlock(d, "c", "a"))).toEqual(["c", "a", "b"]);
    expect(ids(moveBlock(d, "a", null))).toEqual(["b", "c", "a"]);
    expect(ids(moveBlock(d, "a", "c"))).toEqual(["b", "a", "c"]);
    expect(moveBlock(d, "a", "b")).toBe(d); // already just before b
    expect(moveBlock(d, "b", "b")).toBe(d);
    expect(moveBlock(d, "zzz", "a")).toBe(d);
    expect(moveBlock(d, "c", null)).toBe(d);
  });

  it("moveBy moves up / down, bounds respected", () => {
    const d = doc("a", "b", "c");
    expect(ids(moveBy(d, "b", -1))).toEqual(["b", "a", "c"]);
    expect(ids(moveBy(d, "b", 1))).toEqual(["a", "c", "b"]);
    expect(moveBy(d, "a", -1)).toBe(d);
    expect(moveBy(d, "c", 1)).toBe(d);
  });

  it("duplicateBlock copies just after, with a new id and without sharing state", () => {
    const d: Doc = { version: 1, blocks: [{ id: "g", type: "gallery", photo_ids: [1, 2], columns: 3 }] };
    const out = duplicateBlock(d, "g", "g2");
    expect(ids(out)).toEqual(["g", "g2"]);
    (out.blocks[1] as { photo_ids: number[] }).photo_ids.push(3);
    expect((out.blocks[0] as { photo_ids: number[] }).photo_ids).toEqual([1, 2]);
  });

  it("updateBlock changes without touching the type or the id, and returns the same object if nothing changes", () => {
    const d = doc("a");
    const out = updateBlock(d, "a", { html: "x", type: "heading", id: "pirate" });
    expect(out.blocks[0]).toMatchObject({ id: "a", type: "paragraph", html: "x" });
    expect(updateBlock(out, "a", { html: "x" })).toBe(out);
    expect(updateBlock(d, "zzz", { html: "x" })).toBe(d);
  });

  it("splitParagraph cuts in two and keeps the alignment", () => {
    const d: Doc = { version: 1, blocks: [{ id: "a", type: "paragraph", html: "Bonjour monde", align: "center" }] };
    const r = splitParagraph(d, "a", "Bonjour", " monde", "b")!;
    expect(r.newId).toBe("b");
    expect(r.doc.blocks).toEqual([
      { id: "a", type: "paragraph", html: "Bonjour", align: "center" },
      { id: "b", type: "paragraph", html: " monde", align: "center" },
    ]);
    expect(splitParagraph({ version: 1, blocks: [newBlock("heading", "h")] }, "h", "", "")).toBeNull();
  });

  it("photoIdsOf and summaryOf", () => {
    expect(photoIdsOf({ ...newBlock("image", "i"), photo_id: 7 } as Block)).toEqual([7]);
    expect(photoIdsOf(newBlock("image", "i"))).toEqual([]);
    expect(photoIdsOf({ id: "g", type: "gallery", photo_ids: [1, 2], columns: 2 })).toEqual([1, 2]);
    expect(summaryOf(p("a", "<b>Salut</b>&nbsp;toi"))).toBe("Salut toi");
    expect(summaryOf({ id: "g", type: "gallery", photo_ids: [1, 2], columns: 2 })).toBe("2 photos");
    expect(summaryOf({ id: "g", type: "gallery", photo_ids: [1], columns: 2 })).toBe("1 photo");
  });

  it("parseDoc tolerates an unreadable document", () => {
    expect(parseDoc(null)).toEqual(emptyDoc());
    expect(parseDoc({ nope: 1 })).toEqual(emptyDoc());
    expect(parseDoc({ version: 1, blocks: [p("a")] }).blocks).toHaveLength(1);
  });
});

describe("history", () => {
  it("undoes and redoes", () => {
    let h = createHistory(doc("a"));
    h = record(h, doc("a", "b"));
    h = record(h, doc("a", "b", "c"));
    expect(canUndo(h)).toBe(true);
    h = undo(h);
    expect(ids(h.present)).toEqual(["a", "b"]);
    expect(canRedo(h)).toBe(true);
    h = redo(h);
    expect(ids(h.present)).toEqual(["a", "b", "c"]);
    expect(redo(h)).toBe(h);
  });

  it('a new change clears the "redo"', () => {
    let h = createHistory(doc("a"));
    h = record(h, doc("a", "b"));
    h = undo(h);
    h = record(h, doc("a", "x"));
    expect(canRedo(h)).toBe(false);
  });

  it("same object = nothing to save", () => {
    const h = createHistory(doc("a"));
    expect(record(h, h.present)).toBe(h);
    expect(undo(h)).toBe(h);
  });

  it("groups close keystrokes with the same key into one step", () => {
    let h = createHistory(doc("a"));
    h = record(h, doc("a1"), "f:a", 1000);
    h = record(h, doc("a12"), "f:a", 1300);
    h = record(h, doc("a123"), "f:a", 1800);
    expect(h.past).toHaveLength(1);
    expect(ids(undo(h).present)).toEqual(["a"]);
  });

  it("does not group different keys nor spaced keystrokes", () => {
    let h = createHistory(doc("a"));
    h = record(h, doc("a1"), "f:a", 1000);
    h = record(h, doc("a2"), "f:b", 1100);
    h = record(h, doc("a3"), "f:b", 5000);
    expect(h.past).toHaveLength(3);
  });

  it("bounds the history size", () => {
    let h = createHistory(doc("a"));
    for (let i = 0; i < 150; i++) h = record(h, doc(`x${i}`));
    expect(h.past.length).toBe(100);
  });
});
