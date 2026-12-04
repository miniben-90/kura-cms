import { describe, expect, it } from "vitest";
import { isSafeLink, isTrusted, parseFromCanvas } from "./bridge";

const m = (o: object) => ({ kura: 1, ...o });

describe("parseFromCanvas", () => {
  it("accepts well-formed messages", () => {
    expect(parseFromCanvas(m({ t: "ready" }))).toEqual({ t: "ready" });
    expect(parseFromCanvas(m({ t: "select", id: "b1" }))).toEqual({ t: "select", id: "b1" });
    expect(parseFromCanvas(m({ t: "select", id: null }))).toEqual({ t: "select", id: null });
    expect(parseFromCanvas(m({ t: "field", id: "b1", field: "html", value: "<b>x</b>" }))).toEqual({
      t: "field",
      id: "b1",
      field: "html",
      value: "<b>x</b>",
    });
    expect(parseFromCanvas(m({ t: "field", id: "b1", field: "items", value: ["a", "b"] }))).toMatchObject({ field: "items" });
    expect(parseFromCanvas(m({ t: "split", id: "b1", before: "a", after: "b" }))).toMatchObject({ t: "split" });
    expect(parseFromCanvas(m({ t: "remove-empty", id: "b1" }))).toEqual({ t: "remove-empty", id: "b1" });
    expect(parseFromCanvas(m({ t: "action", id: "b1", action: "duplicate" }))).toMatchObject({ action: "duplicate" });
    expect(parseFromCanvas(m({ t: "drop", kind: "new", type: "heading", before: null }))).toMatchObject({ kind: "new" });
    expect(parseFromCanvas(m({ t: "drop", kind: "move", id: "b1", before: "b2" }))).toMatchObject({ kind: "move" });
    expect(parseFromCanvas(m({ t: "key", key: "undo" }))).toEqual({ t: "key", key: "undo" });
  });

  it("ignores everything else", () => {
    expect(parseFromCanvas(null)).toBeNull();
    expect(parseFromCanvas("ready")).toBeNull();
    expect(parseFromCanvas({ t: "ready" })).toBeNull(); // no marker
    expect(parseFromCanvas({ kura: 2, t: "ready" })).toBeNull();
    expect(parseFromCanvas(m({ t: "unknown" }))).toBeNull();
    expect(parseFromCanvas(m({ t: "select", id: "a b" }))).toBeNull();
    expect(parseFromCanvas(m({ t: "select", id: "x".repeat(41) }))).toBeNull();
    expect(parseFromCanvas(m({ t: "field", id: "b1", field: "onclick", value: "x" }))).toBeNull();
    expect(parseFromCanvas(m({ t: "field", id: "b1", field: "html", value: 3 }))).toBeNull();
    expect(parseFromCanvas(m({ t: "field", id: "b1", field: "items", value: ["a", 2] }))).toBeNull();
    expect(parseFromCanvas(m({ t: "action", id: "b1", action: "format" }))).toBeNull();
    expect(parseFromCanvas(m({ t: "drop", kind: "move", id: "b1", before: "a b" }))).toBeNull();
    expect(parseFromCanvas(m({ t: "drop", kind: "other", before: null }))).toBeNull();
    expect(parseFromCanvas(m({ t: "key", key: "delete" }))).toBeNull();
  });
});

describe("isTrusted", () => {
  const frame = {} as Window;
  it("requires the right window and the same origin", () => {
    expect(isTrusted({ origin: "https://a.test", source: frame }, frame, "https://a.test")).toBe(true);
    expect(isTrusted({ origin: "https://evil.test", source: frame }, frame, "https://a.test")).toBe(false);
    expect(isTrusted({ origin: "https://a.test", source: {} }, frame, "https://a.test")).toBe(false);
    expect(isTrusted({ origin: "https://a.test", source: frame }, null, "https://a.test")).toBe(false);
  });
});

describe("isSafeLink", () => {
  it("accepts http(s), mailto, paths and anchors", () => {
    for (const u of ["https://exemple.fr", "http://exemple.fr/a?b=1", "mailto:a@b.fr", "/contact", "#haut"])
      expect(isSafeLink(u)).toBe(true);
  });
  it("rejects the rest", () => {
    for (const u of [
      "",
      "javascript:alert(1)",
      "data:text/html,x",
      "//evil.test",
      "ftp://x",
      "https://a b",
      "java\nscript:alert(1)",
      "https://" + "a".repeat(2000),
    ])
      expect(isSafeLink(u)).toBe(false);
  });
});
