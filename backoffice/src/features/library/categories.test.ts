import { describe, expect, it } from "vitest";
import type { Category } from "@/api/client";
import { findCategory, usageText } from "./categories";

const cat = (id: number, title: string): Category => ({ id, title, slug: title.toLowerCase() });

describe("usageText", () => {
  it("lists what a category holds, in words", () => {
    expect(usageText({ photos: 3, albums: 1, texts: 0 })).toBe("3 photos, 1 album");
    expect(usageText({ photos: 1, albums: 0, texts: 2 })).toBe("1 photo, 2 texts");
  });
  it("null when nothing is filed, or when the counts are unknown", () => {
    expect(usageText({ photos: 0, albums: 0, texts: 0 })).toBeNull();
    expect(usageText(undefined)).toBeNull();
    expect(usageText(null)).toBeNull();
  });
});

describe("findCategory", () => {
  it("reuses a category of the same title, case and spaces ignored", () => {
    const all = [cat(1, "Nébuleuses"), cat(2, "Galaxies")];
    expect(findCategory(all, "  galaxies ")?.id).toBe(2);
    expect(findCategory(all, "nébuleuses")?.id).toBe(1);
    expect(findCategory(all, "Comètes")).toBeUndefined();
  });
});
