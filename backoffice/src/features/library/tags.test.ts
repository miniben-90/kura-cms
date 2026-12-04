import { describe, expect, it } from "vitest";
import type { Tag } from "@/api/client";
import { filterTags, normalizeTag, renameOutcome, sortTags, tagUses } from "./tags";

const tag = (id: number, name: string, photos = 0, albums = 0, texts = 0): Tag => ({ id, name, usage: { photos, albums, texts } });
const names = (list: Tag[]) => list.map((t) => t.name);

describe("normalizeTag", () => {
  it("trims and collapses spaces like the server", () => {
    expect(normalizeTag("  ciel   profond ")).toBe("ciel profond");
    expect(normalizeTag("   ")).toBe("");
  });
});

describe("filterTags", () => {
  const all = [tag(1, "Nébuleuse"), tag(2, "galaxie"), tag(3, "nébuleuse planétaire")];
  it("ignores case and accents", () => {
    expect(names(filterTags(all, "NEBUL"))).toEqual(["Nébuleuse", "nébuleuse planétaire"]);
    expect(names(filterTags(all, "planetaire"))).toEqual(["nébuleuse planétaire"]);
  });
  it("keeps everything for an empty filter", () => {
    expect(filterTags(all, "  ")).toHaveLength(3);
  });
});

describe("sortTags", () => {
  const all = [tag(1, "b", 2), tag(2, "a", 0, 1), tag(3, "c", 5), tag(4, "d")];
  it("by name", () => {
    expect(names(sortTags(all, "name"))).toEqual(["a", "b", "c", "d"]);
  });
  it("by uses, then by name", () => {
    expect(names(sortTags(all, "most"))).toEqual(["c", "b", "a", "d"]);
    expect(names(sortTags(all, "least"))).toEqual(["d", "a", "b", "c"]);
  });
  it("counts photos, albums and texts; nothing without usage", () => {
    expect(tagUses(tag(1, "x", 2, 1, 3))).toBe(6);
    expect(tagUses({ id: 1, name: "x" })).toBe(0);
  });
});

describe("renameOutcome", () => {
  const all = [tag(1, "amas"), tag(2, "amas ouvert")];
  const amas = all[0]!;
  it("nothing to do for the same name", () => {
    expect(renameOutcome(all, amas, " amas ")).toEqual({ kind: "unchanged" });
  });
  it("a case change is a rename of the same tag", () => {
    expect(renameOutcome(all, amas, "Amas")).toEqual({ kind: "rename", name: "Amas" });
  });
  it("the name of another tag merges the two (case ignored)", () => {
    expect(renameOutcome(all, amas, "Amas  Ouvert")).toEqual({ kind: "merge", into: all[1] });
  });
  it("refuses an empty or too long name", () => {
    expect(renameOutcome(all, amas, "  ").kind).toBe("invalid");
    expect(renameOutcome(all, amas, "x".repeat(61)).kind).toBe("invalid");
    expect(renameOutcome(all, amas, "x".repeat(60)).kind).toBe("rename");
  });
});
