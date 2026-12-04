import { describe, expect, it } from "vitest";
import { ancestorSets, coverOrigin, coverState, publicCoverStatus, toggleCover } from "./cover";

describe("coverState", () => {
  it("a chosen photo is the cover", () => {
    expect(coverState(5, [5], 1)).toBe("cover");
    expect(coverState(5, [2, 5], 1)).toBe("cover");
  });
  it("without a chosen cover, the first photo is the default one", () => {
    expect(coverState(1, [], 1)).toBe("default");
    expect(coverState(2, [], 1)).toBe("none");
  });
  it("a chosen cover removes the default cover", () => {
    expect(coverState(1, [5], 1)).toBe("none");
  });
  it("empty album or unknown first photo", () => {
    expect(coverState(1, [], null)).toBe("none");
  });
});

describe("toggleCover", () => {
  it("another photo becomes the cover (replaces the previous ones)", () => {
    expect(toggleCover(7, [])).toEqual([7]);
    expect(toggleCover(7, [2, 3])).toEqual([7]);
  });
  it("clicking the cover removes it (back to the first photo)", () => {
    expect(toggleCover(7, [7])).toEqual([]);
    expect(toggleCover(7, [2, 7])).toEqual([2]);
  });
});

describe("ancestorSets", () => {
  interface Node {
    id: number;
    title: string;
    album_type: string;
    children: Node[];
  }
  const node = (id: number, album_type: string, children: Node[] = [], title = `C${id}`): Node => ({ id, title, album_type, children });
  // 1 (set) > 2 (set) > 3 (set) > 4 (set) > 5 (album); 6 (album) at the root.
  const tree = [node(1, "set", [node(2, "set", [node(3, "set", [node(4, "set", [node(5, "standard")])])])]), node(6, "standard")];

  it("from the closest to the farthest, limited to three levels (server rule)", () => {
    expect(ancestorSets(tree, 5).map((s) => s.id)).toEqual([4, 3, 2]);
  });
  it("an album at the root has no set", () => {
    expect(ancestorSets(tree, 6)).toEqual([]);
    expect(ancestorSets(tree, 999)).toEqual([]);
  });
  it("fallback title", () => {
    expect(ancestorSets([node(1, "set", [node(2, "standard")], "")], 2)).toEqual([{ id: 1, title: "Untitled" }]);
  });
});

describe("coverOrigin", () => {
  const titleOf = (id: number) => (id === 9 ? "Gallery" : "?");
  it("describes the origin of the cover", () => {
    expect(coverOrigin("chosen", 1, titleOf)).toBe("Chosen cover.");
    expect(coverOrigin("own", 1, titleOf)).toBe("Default: first photo of the album.");
    expect(coverOrigin("child", 9, titleOf)).toBe('Default: cover of "Gallery".');
  });
});

describe("publicCoverStatus", () => {
  it("compares the administration cover with the site's", () => {
    expect(publicCoverStatus(null, null)).toBeNull();
    expect(publicCoverStatus(3, 3)).toBe("same");
    expect(publicCoverStatus(3, null)).toBe("none");
    expect(publicCoverStatus(3, 8)).toBe("other");
  });
});
