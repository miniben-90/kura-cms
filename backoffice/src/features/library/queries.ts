import { useQueryClient, type InfiniteData, type QueryClient, type QueryKey } from "@tanstack/solid-query";
import type { Accessor } from "solid-js";
import {
  api,
  json,
  type Album,
  type AlbumCard,
  type AlbumDetail,
  type AlbumNode,
  type ArchiveYear,
  type Category,
  type Page,
  type Photo,
  type PhotoDetail,
  type Schemas,
  type Tag,
  type TrashContent,
} from "@/api/client";
import { photoParams, type LibraryView, type UiState } from "./model";
import { moveInPages } from "./reorder";
import type { TranslationBody } from "./translations";
import { useInfiniteQuery, useQuery } from "@/api/query";

export const qk = {
  photos: ["photos"] as const,
  photo: (id: number) => ["photo", id] as const,
  tree: ["albums", "tree"] as const,
  album: (id: number) => ["album", id] as const,
  archive: ["archive"] as const,
  categories: ["categories"] as const,
  latestUpload: ["latest-upload"] as const,
  trash: ["trash"] as const,
  translations: (kind: TranslatedKind, id: number) => ["translations", kind, id] as const,
};

/** Resources with translations (path segment of the API). */
export type TranslatedKind = "photos" | "albums" | "categories";
export type PhotoTranslation = Schemas["PhotoTranslationDto"];
export type AlbumTranslation = Schemas["AlbumTranslationDto"];
export type CategoryTranslation = Schemas["CategoryTranslationDto"];

/** Key of a view's photo query: allows changing its cached data (optimistic update). */
export function photosKey(v: LibraryView, ui: UiState, lastImport: string | undefined, albumSort: string | undefined) {
  // `lastImport` only keys the "Latest import" view: in the others, its arrival at startup changed the key and fetched
  // page 1 a second time.
  const since = v.kind === "last-import" ? lastImport : undefined;
  const key = v.kind === "album" ? [v, albumSort] : [v, ui.sort, ui.desc, ui.q, ui.byTag, ui.visibility, since];
  return [...qk.photos, ...key];
}

/** Photos of the current view, in pages of 100 (progressive loading while scrolling). */
export function createPhotosQuery(
  view: Accessor<LibraryView>,
  ui: Accessor<UiState>,
  lastImport: Accessor<string | undefined>,
  albumSort: Accessor<string | undefined>,
  enabled: Accessor<boolean> = () => true,
) {
  return useInfiniteQuery(() => {
    // Everything is frozen HERE: TanStack Query keeps the query function of the last evaluation for this key and
    // calls it back as is on every refresh; reading `ui()` or `lastImport()` later would give other values.
    const v = view();
    const u = ui();
    const since = v.kind === "last-import" ? lastImport() : undefined; // not tracked by the other views
    return {
      queryKey: photosKey(v, u, since, albumSort()),
      initialPageParam: 1,
      enabled:
        enabled() &&
        v.kind !== "featured-albums" &&
        v.kind !== "group" &&
        v.kind !== "trash" &&
        v.kind !== "tags" &&
        (v.kind !== "last-import" || !!since),
      queryFn: ({ pageParam }: { pageParam: number }) => {
        if (v.kind === "album") return api<Page<Photo>>(`/albums/${v.id}/photos?per_page=100&page=${pageParam}`);
        const params = photoParams(v, u, since);
        params.set("page", String(pageParam));
        return api<Page<Photo>>(`/photos?${params}`);
      },
      getNextPageParam: (last: Page<Photo>) => (last.meta.page < last.meta.total_pages ? last.meta.page + 1 : undefined),
    };
  });
}

/** Collections of one level, with cover and counters (`parentId` missing: the root). */
export const cardsQuery = (
  parentId: Accessor<number | null | undefined>,
  visibility: Accessor<string | undefined>,
  enabled: Accessor<boolean> = () => true,
) =>
  useQuery(() => {
    const parent = parentId() ?? null;
    const vis = visibility() ?? null;
    return {
      queryKey: ["cards", parent, vis],
      enabled: enabled(),
      queryFn: () => {
        const q = new URLSearchParams();
        if (parent) q.set("parent_id", String(parent));
        if (vis) q.set("visibility", vis);
        return api<AlbumCard[]>(`/albums/cards?${q}`);
      },
    };
  });

export const albumTreeQuery = () => useQuery(() => ({ queryKey: qk.tree, queryFn: () => api<AlbumNode[]>("/albums/tree") }));

/** Album detail. `id` is frozen in the query (see `createPhotosQuery`): two calls may share a cache key. */
export const albumQuery = (id: Accessor<number | null>) =>
  useQuery(() => {
    const current = id();
    return { queryKey: qk.album(current ?? 0), enabled: current !== null, queryFn: () => api<AlbumDetail>(`/albums/${current}`) };
  });

export const archiveQuery = () =>
  useQuery(() => ({ queryKey: qk.archive, queryFn: () => api<ArchiveYear[]>("/photos/archive?by=published") }));

export const photoQuery = (id: Accessor<number | null>) =>
  useQuery(() => {
    const current = id();
    return { queryKey: qk.photo(current ?? 0), enabled: current !== null, queryFn: () => api<PhotoDetail>(`/photos/${current}`) };
  });

/** Translations of a photo or an album, by language (`null`: not needed, nothing is read). */
export const translationsQuery = <T extends PhotoTranslation | AlbumTranslation | CategoryTranslation>(
  kind: TranslatedKind,
  id: Accessor<number | null>,
) =>
  useQuery(() => {
    const current = id();
    return {
      queryKey: qk.translations(kind, current ?? 0),
      enabled: current !== null,
      queryFn: () => api<T[]>(`/${kind}/${current}/translations`),
    };
  });

export const categoriesQuery = () =>
  useQuery(() => ({ queryKey: qk.categories, queryFn: () => api<Page<Category>>("/categories?per_page=200").then((p) => p.data) }));

/** Every tag, with what carries it (`usage`), in pages of 200 (the largest the server gives). */
async function allTags(): Promise<Tag[]> {
  const tags: Tag[] = [];
  for (let page = 1; page <= 100; page++) {
    const p = await api<Page<Tag>>(`/tags?per_page=200&page=${page}`);
    tags.push(...p.data);
    if (p.data.length < 200 || tags.length >= p.meta.total) break;
  }
  return tags;
}

export const tagsQuery = () => useQuery(() => ({ queryKey: ["tags"], queryFn: allTags }));

/** Latest uploaded photo: used to find "the latest import". */
export const latestUploadQuery = () =>
  useQuery(() => ({
    queryKey: qk.latestUpload,
    queryFn: () => api<Page<Photo>>("/photos?sort=-uploaded_at&per_page=1").then((p) => p.data[0]?.uploaded_at ?? null),
  }));

/** Content of the trash (always loaded: the left column counter depends on it). */
export const trashQuery = () => useQuery(() => ({ queryKey: qk.trash, queryFn: () => api<TrashContent>("/trash") }));

export const featuredAlbumsQuery = (enabled: Accessor<boolean>) =>
  useQuery(() => ({
    queryKey: ["albums", "featured"],
    enabled: enabled(),
    queryFn: () => api<Page<Album>>("/albums?featured=true&sort=featured&per_page=200").then((p) => p.data),
  }));

/** After any change: re-reads the lists, the details and the archive. */
export function invalidateLibrary(qc: QueryClient, goneIds: readonly number[] = []) {
  return Promise.all([
    qc.invalidateQueries({ queryKey: qk.photos }),
    // A photo that was just deleted is not re-read (404): its detail stays as is, then is no longer shown.
    qc.invalidateQueries({ queryKey: ["photo"], predicate: (q) => !goneIds.includes(q.queryKey[1] as number) }),
    qc.invalidateQueries({ queryKey: ["album"] }),
    qc.invalidateQueries({ queryKey: ["albums"] }),
    qc.invalidateQueries({ queryKey: ["cards"] }),
    qc.invalidateQueries({ queryKey: qk.archive }),
    qc.invalidateQueries({ queryKey: qk.latestUpload }),
    qc.invalidateQueries({ queryKey: ["tags"] }),
    // Created from a dialog, and their counts change with every assignment, deletion or restoration.
    qc.invalidateQueries({ queryKey: qk.categories }),
    qc.invalidateQueries({ queryKey: qk.trash }),
    qc.invalidateQueries({ queryKey: ["translations"] }),
  ]);
}

/** Write operations; each one then re-reads the library. */
export function useLibraryActions() {
  const qc = useQueryClient();
  /** Waits for the write, re-reads the library, then returns the write's result. */
  const done = async <T>(p: Promise<T>, goneIds: readonly number[] = []): Promise<T> => {
    const result = await p;
    await invalidateLibrary(qc, goneIds);
    return result;
  };
  return {
    patchPhoto: (id: number, body: Record<string, unknown>) => done(api<Photo>(`/photos/${id}`, json("PATCH", body))),
    patchPhotos: (ids: number[], body: Record<string, unknown>) =>
      done(Promise.all(ids.map((id) => api<Photo>(`/photos/${id}`, json("PATCH", body))))),
    deletePhotos: (ids: number[]) => done(Promise.all(ids.map((id) => api(`/photos/${id}`, { method: "DELETE" }))), ids),
    setTags: (id: number, tags: string[]) => done(api(`/photos/${id}/tags`, json("PUT", { tags }))),
    setCategories: (id: number, category_ids: number[]) => done(api(`/photos/${id}/categories`, json("PUT", { category_ids }))),
    addToAlbum: (albumId: number, photo_ids: number[]) => done(api(`/albums/${albumId}/photos`, json("POST", { photo_ids }))),
    removeFromAlbum: (albumId: number, photoIds: number[]) =>
      done(Promise.all(photoIds.map((p) => api(`/albums/${albumId}/photos/${p}`, { method: "DELETE" })))),
    /**
     * Places `ids` just before `beforeId` in the album's manual order (`null`: at the end), shown right away: the cached pages of the photo query `key` are reordered before the server answers.
     * On failure the library is re-read (the screen goes back to the stored order) and the error is rethrown.
     * `complete`: every page is loaded (the end of the list is known). `fromCurrentSort`: the album is sorted by a field;
     * the server first turns the order shown into the manual order.
     */
    reorderAlbumPhotos: async (
      key: QueryKey,
      albumId: number,
      ids: number[],
      beforeId: number | null,
      complete: boolean,
      fromCurrentSort: boolean,
    ) => {
      const previous = qc.getQueryData<InfiniteData<Page<Photo>>>(key);
      const next = previous && moveInPages(previous.pages, ids, beforeId, complete);
      if (previous && next) qc.setQueryData(key, { ...previous, pages: next });
      try {
        await done(
          api(
            `/albums/${albumId}/photos/move`,
            json("POST", { photo_ids: ids, before_photo_id: beforeId, from_current_sort: fromCurrentSort }),
          ),
        );
      } catch (e) {
        await invalidateLibrary(qc);
        throw e;
      }
    },
    /**
     * Places featured photos just before `beforeId` (`null`: at the end) in the featured order of the site, shown right
     * away like `reorderAlbumPhotos` (cached pages of the query `key` reordered first; re-read on failure, error rethrown).
     */
    moveFeaturedPhotos: async (key: QueryKey, ids: number[], beforeId: number | null, complete: boolean) => {
      const previous = qc.getQueryData<InfiniteData<Page<Photo>>>(key);
      const next = previous && moveInPages(previous.pages, ids, beforeId, complete);
      if (previous && next) qc.setQueryData(key, { ...previous, pages: next });
      try {
        await done(api("/photos/featured/move", json("POST", { ids, before_id: beforeId })));
      } catch (e) {
        await invalidateLibrary(qc);
        throw e;
      }
    },
    /** Places featured albums just before `beforeId` (`null`: at the end) in the featured order of the site. */
    moveFeaturedAlbums: (ids: number[], beforeId: number | null) =>
      done(api("/albums/featured/move", json("POST", { ids, before_id: beforeId }))),
    /** Puts an album under `parentId` (a set, `null`: root), just before `beforeId` (`null`: at the end). */
    moveAlbum: (id: number, parentId: number | null, beforeId: number | null) =>
      done(api(`/albums/${id}/move`, json("POST", { parent_id: parentId, before_id: beforeId }))),
    setCovers: (albumId: number, photoIds: number[]) => done(api(`/albums/${albumId}/covers`, json("PUT", { photo_ids: photoIds }))),
    setAlbumTags: (albumId: number, tags: string[]) => done(api(`/albums/${albumId}/tags`, json("PUT", { tags }))),
    setAlbumCategories: (albumId: number, ids: number[]) => done(api(`/albums/${albumId}/categories`, json("PUT", { category_ids: ids }))),
    deleteAlbum: (albumId: number) => done(api(`/albums/${albumId}`, { method: "DELETE" })),
    createCategory: (title: string) => done(api<Category>("/categories", json("POST", { title }))),
    /** New title; the slug, hence the address of the category page, does not change. */
    renameCategory: (id: number, title: string) => done(api<Category>(`/categories/${id}`, json("PATCH", { title }))),
    /** New name of a tag (another tag's name: `mergeTag`, the server refuses it here). Its page address changes. */
    renameTag: (id: number, name: string) => done(api<Tag>(`/tags/${id}`, json("PATCH", { name }))),
    /** Whatever carries tag `id` carries `into` instead; `id` is deleted. */
    mergeTag: (id: number, into: number) => done(api<Tag>(`/tags/${id}/merge`, json("POST", { into }))),
    /** Deletes a tag: it is removed from its photos, albums and texts (they stay). */
    deleteTag: (id: number) => done(api(`/tags/${id}`, { method: "DELETE" })),
    /** Deletes a category: it is removed from its photos, albums and texts (they stay). */
    deleteCategory: (id: number) => done(api(`/categories/${id}`, { method: "DELETE" })),
    createAlbum: (body: Record<string, unknown>) => done(api<Album>("/albums", json("POST", body))),
    patchAlbum: (id: number, body: Record<string, unknown>) => done(api<Album>(`/albums/${id}`, json("PATCH", body))),
    /** Writes the translation of a photo or an album in `locale`; `null` deletes it (the base fields apply again). */
    saveTranslation: (kind: TranslatedKind, id: number, locale: string, body: TranslationBody | null) =>
      done(
        body
          ? api(`/${kind}/${id}/translations/${encodeURIComponent(locale)}`, json("PUT", body))
          : api(`/${kind}/${id}/translations/${encodeURIComponent(locale)}`, { method: "DELETE" }),
      ),
    /** Trash: restores, deletes permanently, or empties. */
    restoreTrash: (photo_ids: number[], album_ids: number[]) =>
      done(api<{ photos: number; albums: number }>("/trash/restore", json("POST", { photo_ids, album_ids }))),
    purgeTrash: (photo_ids: number[], album_ids: number[]) =>
      done(api<{ photos: number; albums: number }>("/trash/delete", json("POST", { photo_ids, album_ids }))),
    emptyTrash: () => done(api<{ photos: number; albums: number }>("/trash", { method: "DELETE" })),
    refresh: () => invalidateLibrary(qc),
  };
}
