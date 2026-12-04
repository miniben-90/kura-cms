import { periodRange } from "@/lib/dates";
import { appPath } from "@/lib/path";
import type { Visibility } from "@/api/client";

/** What the library shows: the selection made in the left column, reflected in the URL. */
export type LibraryView =
  | { kind: "all" }
  | { kind: "last-import" }
  | { kind: "favorites" }
  | { kind: "featured" }
  | { kind: "unlisted" }
  | { kind: "private" }
  | { kind: "featured-albums" }
  /** Deleted photos and collections: to restore or to delete permanently. */
  | { kind: "trash" }
  /** Root collections of a visibility ("Public", "Unlisted", "Private" in the left column). */
  | { kind: "group"; visibility: Visibility }
  | { kind: "album"; id: number }
  /** Photos filed under a category (`/library/category/<slug>`). */
  | { kind: "category"; slug: string }
  /** Every tag: rename, merge, delete (`/library/tags`). */
  | { kind: "tags" }
  /** Photos carrying a tag (`/library/tag/<name>`). */
  | { kind: "tag"; name: string }
  | { kind: "date"; year: number; month?: number };

/** Id of the album shown, or `null` outside an album. */
export function viewAlbumId(v: LibraryView): number | null {
  return v.kind === "album" ? v.id : null;
}

/** Visibility of the group shown ("Public", "Unlisted", "Private"), or `undefined` outside a group. */
export function viewGroup(v: LibraryView): Visibility | undefined {
  return v.kind === "group" ? v.visibility : undefined;
}

const ROOT = "/library";

/** `/library/album/3` (with or without the `/admin` prefix) → `{ kind: "album", id: 3 }`. Any unknown path falls back to "Content". */
export function parseView(pathname: string): LibraryView {
  const rest = appPath(pathname)
    .replace(/^\/library\/?/, "")
    .replace(/\/+$/, "");
  const [a, b, c] = rest.split("/");
  switch (a) {
    case "last-import":
    case "favorites":
    case "featured":
    case "unlisted":
    case "private":
    case "featured-albums":
    case "trash":
    case "tags":
      return { kind: a };
    case "group":
      return b === "public" || b === "unlisted" || b === "private" ? { kind: "group", visibility: b } : { kind: "all" };
    case "album": {
      const id = Number(b);
      return Number.isInteger(id) && id > 0 ? { kind: "album", id } : { kind: "all" };
    }
    case "category": {
      const slug = decodeSegment(b);
      return slug ? { kind: "category", slug } : { kind: "all" };
    }
    case "tag": {
      const name = decodeSegment(b);
      return name ? { kind: "tag", name } : { kind: "all" };
    }
    case "date": {
      const year = Number(b);
      if (!Number.isInteger(year) || year < 1000 || year > 9999) return { kind: "all" };
      const month = c === undefined ? undefined : Number(c);
      if (month !== undefined && !(Number.isInteger(month) && month >= 1 && month <= 12)) return { kind: "date", year };
      return month === undefined ? { kind: "date", year } : { kind: "date", year, month };
    }
    default:
      return { kind: "all" };
  }
}

/** A path segment decoded, or `""` for a missing one or a malformed escape. */
function decodeSegment(segment: string | undefined): string {
  try {
    return decodeURIComponent(segment ?? "");
  } catch {
    return "";
  }
}

/** Display of the photos: thumbnails, list, or one photo (`?photo=` in the URL). */
export type DisplayMode = "grid" | "list" | "photo";

/** Photo shown in the single photo view (`?photo=12`), or `null` (thumbnails or list). */
export function photoParam(search: string): number | null {
  const raw = new URLSearchParams(search).get("photo");
  const id = raw === null ? Number.NaN : Number(raw);
  return Number.isInteger(id) && id > 0 ? id : null;
}

/** Path of a view, showing one photo when `photoId` is given. */
export function viewHref(v: LibraryView, photoId: number | null = null): string {
  return photoId === null ? viewPath(v) : `${viewPath(v)}?photo=${photoId}`;
}

export function viewPath(v: LibraryView): string {
  switch (v.kind) {
    case "all":
      return ROOT;
    case "album":
      return `${ROOT}/album/${v.id}`;
    case "group":
      return `${ROOT}/group/${v.visibility}`;
    case "category":
      return `${ROOT}/category/${encodeURIComponent(v.slug)}`;
    case "tag":
      return `${ROOT}/tag/${encodeURIComponent(v.name)}`;
    case "date":
      return v.month ? `${ROOT}/date/${v.year}/${v.month}` : `${ROOT}/date/${v.year}`;
    default:
      return `${ROOT}/${v.kind}`;
  }
}

export function sameView(a: LibraryView, b: LibraryView): boolean {
  return viewPath(a) === viewPath(b);
}

export const SORTS = [
  { key: "captured_at", label: "Capture date" },
  { key: "published_at", label: "Publication date" },
  { key: "uploaded_at", label: "Upload date" },
  { key: "modified_at", label: "Modification date" },
  { key: "title", label: "Title" },
] as const;
export type SortKey = (typeof SORTS)[number]["key"];

/** Interface settings, kept from one visit to the next. */
export interface UiState {
  sort: SortKey;
  desc: boolean;
  /** Thumbnail width, in pixels. */
  thumb: number;
  /** Remembered display of the photos; the single photo view ("photo") is in the URL, never remembered. */
  mode: "grid" | "list";
  q: string;
  /** The search targets tags rather than the title and the caption. */
  byTag: boolean;
  visibility: "" | Visibility;
}

export const defaultUi: UiState = { sort: "captured_at", desc: true, thumb: 110, mode: "grid", q: "", byTag: false, visibility: "" };

const STORAGE_KEY = "kura-cms.library.ui";

export function loadUi(storage: Pick<Storage, "getItem"> = localStorage): UiState {
  try {
    // Anything may be stored: each field is checked before use.
    const raw = JSON.parse(storage.getItem(STORAGE_KEY) ?? "{}") as Partial<Record<keyof UiState, unknown>> | null;
    const ui: UiState = { ...defaultUi };
    if (!raw || typeof raw !== "object") return ui;
    const sort = SORTS.find((s) => s.key === raw.sort);
    if (sort) ui.sort = sort.key;
    if (typeof raw.desc === "boolean") ui.desc = raw.desc;
    if (typeof raw.thumb === "number") ui.thumb = Math.min(300, Math.max(60, raw.thumb));
    if (raw.mode === "grid" || raw.mode === "list") ui.mode = raw.mode;
    return ui;
  } catch {
    return { ...defaultUi };
  }
}

export function saveUi(ui: UiState, storage: Pick<Storage, "setItem"> = localStorage) {
  try {
    // Neither the search nor the visibility filter is kept: start again from a full view.
    storage.setItem(STORAGE_KEY, JSON.stringify({ sort: ui.sort, desc: ui.desc, thumb: ui.thumb, mode: ui.mode }));
  } catch {
    /* storage unavailable: no consequence */
  }
}

/** Parameters of `GET /api/photos` for a view (except the album view, which uses `/albums/{id}/photos`). */
export function photoParams(view: LibraryView, ui: UiState, lastImport?: string): URLSearchParams {
  const p = new URLSearchParams({ per_page: "100" });
  const sort = view.kind === "last-import" ? "uploaded_at" : ui.sort;
  p.set("sort", `${ui.desc || view.kind === "last-import" ? "-" : ""}${sort}`);
  switch (view.kind) {
    case "favorites":
      p.set("favorite", "true");
      break;
    case "featured":
      p.set("featured", "true");
      // Always the order of the site (manual order, drag to reorder): the sort of the toolbar does not apply.
      p.set("sort", "featured");
      break;
    case "unlisted":
      p.set("visibility", "unlisted");
      break;
    case "private":
      p.set("visibility", "private");
      break;
    case "last-import":
      if (lastImport) p.set("uploaded_after", lastImport);
      break;
    case "category":
      p.set("category", view.slug);
      break;
    case "tag":
      p.set("tag", view.name);
      break;
    case "date": {
      const { after, before } = periodRange(view.year, view.month);
      p.set("published_after", after);
      p.set("published_before", before);
      break;
    }
  }
  if (ui.visibility && !["unlisted", "private"].includes(view.kind)) p.set("visibility", ui.visibility);
  const q = ui.q.trim();
  // In a tag's view, the search stays in the title and the caption (the tag is the view's).
  if (q) p.set(ui.byTag && view.kind !== "tag" ? "tag" : "q", q);
  return p;
}

/** Title of a view; `name`: the title of the album or the category shown, once known. */
export function viewTitle(v: LibraryView, name?: string | null): string {
  switch (v.kind) {
    case "all":
      return "Content";
    case "last-import":
      return "Latest import";
    case "favorites":
      return "Favorites";
    case "featured":
      return "Featured";
    case "unlisted":
      return "Unlisted";
    case "private":
      return "Private";
    case "featured-albums":
      return "Featured albums";
    case "trash":
      return "Trash";
    case "group":
      return { public: "Public collections", unlisted: "Unlisted collections", private: "Private collections" }[v.visibility];
    case "album":
      return name || "Album";
    case "category":
      return name || "Category";
    case "tags":
      return "Tags";
    case "tag":
      return `Tag "${v.name}"`;
    case "date":
      return v.month ? `${v.month}/${v.year}` : String(v.year);
  }
}

/** Sort of an album: a property of the album (`manual`, `captured_at DESC`…), not of the view. */
export const ALBUM_SORTS = [
  { key: "manual", label: "Manual" },
  { key: "captured_at", label: "Capture date" },
  { key: "published_at", label: "Publication date" },
  { key: "uploaded_at", label: "Upload date" },
  { key: "title", label: "Title" },
] as const;
export type AlbumSortKey = (typeof ALBUM_SORTS)[number]["key"];

const ALBUM_SORT_ALIASES: Record<string, AlbumSortKey> = {
  captured_on: "captured_at",
  captured_at: "captured_at",
  uploaded_on: "uploaded_at",
  uploaded_at: "uploaded_at",
  published_on: "published_at",
  published_at: "published_at",
  title: "title",
};

export function parseAlbumSort(sort: string | undefined | null): { key: AlbumSortKey; desc: boolean } {
  const [field, dir] = (sort ?? "manual").trim().split(/\s+/);
  const key = ALBUM_SORT_ALIASES[field ?? ""];
  return key ? { key, desc: dir?.toUpperCase() === "DESC" } : { key: "manual", desc: false };
}

export function formatAlbumSort(key: AlbumSortKey, desc: boolean): string {
  return key === "manual" ? "manual" : `${key} ${desc ? "DESC" : "ASC"}`;
}
