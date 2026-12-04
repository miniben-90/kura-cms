import { describe, expect, it } from "vitest";
import { appPath } from "@/lib/path";
import {
  defaultUi,
  loadUi,
  parseView,
  photoParam,
  photoParams,
  saveUi,
  sameView,
  viewHref,
  viewPath,
  viewTitle,
  type LibraryView,
} from "./model";

describe("parseView / viewPath", () => {
  const cases: [string, LibraryView][] = [
    ["/library", { kind: "all" }],
    ["/library/", { kind: "all" }],
    ["/library/favorites", { kind: "favorites" }],
    ["/library/last-import", { kind: "last-import" }],
    ["/library/private", { kind: "private" }],
    ["/library/album/12", { kind: "album", id: 12 }],
    ["/library/date/2024", { kind: "date", year: 2024 }],
    ["/library/date/2024/5", { kind: "date", year: 2024, month: 5 }],
    ["/library/featured-albums", { kind: "featured-albums" }],
    ["/library/trash", { kind: "trash" }],
    ["/library/group/public", { kind: "group", visibility: "public" }],
    ["/library/group/private", { kind: "group", visibility: "private" }],
    ["/library/category/nebuleuses", { kind: "category", slug: "nebuleuses" }],
    ["/library/tags", { kind: "tags" }],
    ["/library/tag/ciel%20profond", { kind: "tag", name: "ciel profond" }],
  ];
  it.each(cases)("%s ↔ vue", (path, view) => {
    expect(parseView(path)).toEqual(view);
    expect(parseView(viewPath(view))).toEqual(view);
  });

  it('sends invalid paths back to "Content" or to the year', () => {
    for (const bad of [
      "/library/album/abc",
      "/library/album/0",
      "/library/album/-3",
      "/library/date/abc",
      "/library/date/99",
      "/library/nimporte",
      "/library/album/1.5",
      "/library/group/secret",
      "/library/group",
      "/library/category",
      "/library/category/",
      "/library/category/%E0%A4%A", // malformed escape
      "/library/tag",
      "/library/tag/%E0%A4%A",
    ]) {
      expect(parseView(bad)).toEqual({ kind: "all" });
    }
    expect(parseView("/library/date/2024/13")).toEqual({ kind: "date", year: 2024 });
    expect(parseView("/library/date/2024/0")).toEqual({ kind: "date", year: 2024 });
  });

  it("compares views", () => {
    expect(sameView({ kind: "album", id: 1 }, { kind: "album", id: 1 })).toBe(true);
    expect(sameView({ kind: "album", id: 1 }, { kind: "album", id: 2 })).toBe(false);
  });

  it("title", () => {
    expect(viewTitle({ kind: "all" })).toBe("Content");
    expect(viewTitle({ kind: "album", id: 3 }, "M31")).toBe("M31");
    expect(viewTitle({ kind: "date", year: 2024, month: 5 })).toBe("5/2024");
    expect(viewTitle({ kind: "group", visibility: "unlisted" })).toBe("Unlisted collections");
    expect(viewTitle({ kind: "category", slug: "ciel" }, "Ciel profond")).toBe("Ciel profond");
    expect(viewTitle({ kind: "category", slug: "ciel" }), "list not loaded yet").toBe("Category");
    expect(viewTitle({ kind: "tags" })).toBe("Tags");
    expect(viewTitle({ kind: "tag", name: "ciel" })).toBe('Tag "ciel"');
  });

  it("a category slug is escaped in the path and read back", () => {
    const v: LibraryView = { kind: "category", slug: "étoiles/doubles" };
    expect(viewPath(v)).toBe("/library/category/%C3%A9toiles%2Fdoubles");
    expect(parseView(`/admin${viewPath(v)}`)).toEqual(v);
  });
});

describe("with the /admin prefix (real router path)", () => {
  it("recognizes every view", () => {
    expect(parseView("/admin/library")).toEqual({ kind: "all" });
    expect(parseView("/admin/library/")).toEqual({ kind: "all" });
    expect(parseView("/admin/library/album/7")).toEqual({ kind: "album", id: 7 });
    expect(parseView("/admin/library/favorites")).toEqual({ kind: "favorites" });
    expect(parseView("/admin/library/trash")).toEqual({ kind: "trash" });
    expect(parseView("/admin/library/date/2024/5")).toEqual({ kind: "date", year: 2024, month: 5 });
  });
  it("does not mistake /administrator for /admin", () => {
    expect(appPath("/administrator/library/album/7")).toBe("/administrator/library/album/7");
    expect(parseView("/administrator/library/album/7")).toEqual({ kind: "all" });
  });
});

describe("photoParams", () => {
  const get = (v: LibraryView, ui = defaultUi, last?: string) => Object.fromEntries(photoParams(v, ui, last));

  it("default sort descending, 100 per page", () => {
    expect(get({ kind: "all" })).toEqual({ per_page: "100", sort: "-captured_at" });
    expect(get({ kind: "all" }, { ...defaultUi, sort: "title", desc: false }).sort).toBe("title");
  });

  it("view filters", () => {
    expect(get({ kind: "favorites" }).favorite).toBe("true");
    expect(get({ kind: "featured" }).featured).toBe("true");
    expect(get({ kind: "featured" }).sort, "always the order of the site").toBe("featured");
    expect(get({ kind: "unlisted" }).visibility).toBe("unlisted");
    expect(get({ kind: "private" }).visibility).toBe("private");
    expect(get({ kind: "category", slug: "nebuleuses" }).category).toBe("nebuleuses");
    expect(get({ kind: "tag", name: "ciel profond" }).tag).toBe("ciel profond");
  });

  it("in a tag's view, the search stays in the title and the caption", () => {
    const p = get({ kind: "tag", name: "ciel" }, { ...defaultUi, q: "orion", byTag: true });
    expect(p).toMatchObject({ tag: "ciel", q: "orion" });
  });

  it("latest import: sorted by upload, since the given date", () => {
    const p = get({ kind: "last-import" }, defaultUi, "2024-05-01T10:00:00.000Z");
    expect(p).toMatchObject({ sort: "-uploaded_at", uploaded_after: "2024-05-01T10:00:00.000Z" });
  });

  it("archive: UTC bounds of a month and a year", () => {
    expect(get({ kind: "date", year: 2024, month: 5 })).toMatchObject({
      published_after: "2024-05-01T00:00:00.000Z",
      published_before: "2024-06-01T00:00:00.000Z",
    });
    expect(get({ kind: "date", year: 2024, month: 12 })).toMatchObject({ published_before: "2025-01-01T00:00:00.000Z" });
    expect(get({ kind: "date", year: 2024 })).toMatchObject({
      published_after: "2024-01-01T00:00:00.000Z",
      published_before: "2025-01-01T00:00:00.000Z",
    });
  });

  it("search by text or by tag, spaces ignored", () => {
    expect(get({ kind: "all" }, { ...defaultUi, q: "  orion " }).q).toBe("orion");
    const byTag = get({ kind: "all" }, { ...defaultUi, q: "ciel profond", byTag: true });
    expect(byTag.tag).toBe("ciel profond");
    expect(byTag.q).toBeUndefined();
    expect(get({ kind: "all" }, { ...defaultUi, q: "   " }).q).toBeUndefined();
  });

  it("the visibility filter does not contradict an already filtered view", () => {
    expect(get({ kind: "private" }, { ...defaultUi, visibility: "public" }).visibility).toBe("private");
    expect(get({ kind: "all" }, { ...defaultUi, visibility: "public" }).visibility).toBe("public");
  });
});

describe("kept settings", () => {
  const fake = () => {
    const data: Record<string, string> = {};
    return { data, getItem: (k: string) => data[k] ?? null, setItem: (k: string, v: string) => void (data[k] = v) };
  };

  it("round trip, without the search", () => {
    const s = fake();
    saveUi({ ...defaultUi, sort: "title", desc: false, thumb: 200, mode: "list", q: "secret", visibility: "private" }, s);
    expect(s.data["kura-cms.library.ui"]).not.toContain("secret");
    expect(loadUi(s)).toEqual({ ...defaultUi, sort: "title", desc: false, thumb: 200, mode: "list" });
  });

  it("corrupt or out-of-range values: back to defaults", () => {
    const bad = { getItem: () => JSON.stringify({ sort: "hack", desc: "yes", thumb: 99999, mode: "x" }) };
    expect(loadUi(bad)).toEqual({ ...defaultUi, thumb: 300 });
    expect(loadUi({ getItem: () => "{not json" })).toEqual(defaultUi);
    expect(
      loadUi({
        getItem: () => {
          throw new Error("unavailable");
        },
      }),
    ).toEqual(defaultUi);
  });
});

describe("single photo view in the URL", () => {
  it("reads ?photo= (a positive integer only)", () => {
    expect(photoParam("?photo=12")).toBe(12);
    expect(photoParam("")).toBeNull();
    expect(photoParam("?photo=")).toBeNull();
    expect(photoParam("?photo=-3")).toBeNull();
    expect(photoParam("?photo=1.5")).toBeNull();
    expect(photoParam("?photo=abc")).toBeNull();
  });
  it("builds the path of a view with or without a photo", () => {
    expect(viewHref({ kind: "album", id: 3 }, 12)).toBe("/library/album/3?photo=12");
    expect(viewHref({ kind: "all" })).toBe("/library");
  });
});
