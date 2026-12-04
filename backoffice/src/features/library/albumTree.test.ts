import { describe, expect, it } from "vitest";
import type { AlbumNode } from "@/api/client";
import { albumTitles, descendantIds, findAlbumNode, flattenAlbums, flattenSets, siblingOrder } from "./albumTree";

const node = (id: number, title: string | null, children: AlbumNode[] = [], album_type = "standard") =>
  ({ id, title, children, album_type }) as unknown as AlbumNode;

const tree = [node(1, "Set", [node(2, "Album", [node(4, "Deep")]), node(5, "Other")], "set"), node(3, null)];

describe("album tree", () => {
  it("albumTitles: flattens the tree", () => {
    expect([...albumTitles(tree)]).toEqual([
      [1, "Set"],
      [2, "Album"],
      [4, "Deep"],
      [5, "Other"],
      [3, "Untitled"],
    ]);
  });

  it("findAlbumNode: at any level, or null", () => {
    expect(findAlbumNode(tree, 4)?.title).toBe("Deep");
    expect(findAlbumNode(tree, 99)).toBeNull();
  });

  it("descendantIds: every level below the node, not the node itself", () => {
    expect([...descendantIds(tree[0]!)].sort()).toEqual([2, 4, 5]);
    expect(descendantIds(tree[1]!).size).toBe(0);
  });

  it("flattenAlbums: sets excluded, indented by depth", () => {
    expect(flattenAlbums(tree)).toEqual([
      { id: 2, label: "  Album" },
      { id: 4, label: "    Deep" },
      { id: 5, label: "  Other" },
      { id: 3, label: "Untitled" },
    ]);
  });
});

describe("moves among siblings", () => {
  const vis = (n: AlbumNode, visibility: string) => ({ ...n, visibility }) as unknown as AlbumNode;
  const roots = [
    vis(node(1, "Set", [vis(node(2, "A"), "public"), vis(node(5, "B"), "private")], "set"), "public"),
    vis(node(3, "Private"), "private"),
    vis(node(6, "Public"), "public"),
  ];

  it("siblingOrder: at the root, the ones of the same visibility are shown; inside a set, every child", () => {
    expect(siblingOrder(roots, 6)).toEqual({ parentId: null, display: [1, 6], global: [1, 3, 6] });
    expect(siblingOrder(roots, 3)).toEqual({ parentId: null, display: [3], global: [1, 3, 6] });
    expect(siblingOrder(roots, 5)).toEqual({ parentId: 1, display: [2, 5], global: [2, 5] });
    expect(siblingOrder(roots, 99)).toBeNull();
  });

  it("flattenSets: the sets only, indented by depth", () => {
    expect(flattenSets(tree)).toEqual([{ id: 1, label: "Set" }]);
    const nested = [node(1, "Outer", [node(2, "Inner", [], "set")], "set")];
    expect(flattenSets(nested)).toEqual([
      { id: 1, label: "Outer" },
      { id: 2, label: "— Inner" },
    ]);
  });
});
