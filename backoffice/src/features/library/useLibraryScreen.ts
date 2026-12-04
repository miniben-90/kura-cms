import { useLocation } from "@solidjs/router";
import { createEffect, createMemo, createSignal } from "solid-js";
import type { Photo } from "@/api/client";
import { lastImportSince } from "@/lib/dates";
import { loadUi, parseAlbumSort, parseView, photoParam, saveUi, viewAlbumId, viewGroup, viewPath, viewTitle, type UiState } from "./model";
import { albumQuery, albumTreeQuery, cardsQuery, categoriesQuery, createPhotosQuery, latestUploadQuery, photosKey } from "./queries";

/**
 * State shared by the parts of the library screen: the view (from the URL), the display options (kept in
 * `localStorage`), and the queries of what the view shows.
 */
export function useLibraryScreen() {
  const location = useLocation();
  const view = createMemo(() => parseView(location.pathname), { equals: (a, b) => viewPath(a) === viewPath(b) });
  const albumId = createMemo(() => viewAlbumId(view()));
  /** Photo shown in the single photo view (`?photo=`), or `null`: thumbnails or list. */
  const photoId = createMemo(() => photoParam(location.search));
  const inAlbum = () => albumId() !== null;

  const [ui, setUi] = createSignal<UiState>(loadUi());
  createEffect(ui, (u) => saveUi(u));
  const patchUi = (p: Partial<UiState>) => setUi((u) => ({ ...u, ...p }));

  const tree = albumTreeQuery();
  const latest = latestUploadQuery();
  const album = albumQuery(albumId);
  const categories = categoriesQuery();
  /** The category shown (`/library/category/<slug>`), once the list is loaded. */
  const category = createMemo(() => {
    const v = view();
    return v.kind === "category" ? categories.data?.find((c) => c.slug === v.slug) : undefined;
  });
  const lastImport = createMemo(() => (latest.data ? lastImportSince(latest.data) : undefined));
  const isSet = () => album.data?.album_type === "set";
  /** An album that holds photos (a set holds collections). */
  const inPhotoAlbum = () => inAlbum() && !isSet();
  /** Collection view: the content of a set or the root of a group, shown as cards. */
  const showsCards = () => view().kind === "group" || (view().kind === "album" && isSet());

  const photos = createPhotosQuery(
    view,
    ui,
    lastImport,
    () => album.data?.sort,
    () => !isSet(),
  );
  const cards = cardsQuery(
    () => (view().kind === "album" ? albumId() : null),
    () => viewGroup(view()),
    showsCards,
  );

  const items = createMemo<Photo[]>(() => photos.data?.pages.flatMap((p) => p.data) ?? []);
  const order = createMemo(() => items().map((p) => p.id));
  const total = () => (showsCards() ? (cards.data?.length ?? 0) : (photos.data?.pages[0]?.meta.total ?? 0));

  // Sort: property of the view, except in an album where it is a property of the album.
  const albumSort = () => parseAlbumSort(album.data?.sort);
  const sortKey = () => (inAlbum() ? albumSort().key : ui().sort);
  const desc = () => (inAlbum() ? albumSort().desc : ui().desc);
  /** Cache key of the photos shown (for the optimistic reorder). */
  const photosCacheKey = () => photosKey(view(), ui(), lastImport(), album.data?.sort);

  const title = () => viewTitle(view(), view().kind === "category" ? category()?.title : album.data?.title);
  /** Where files dropped on the photos go: the open album, or the library. */
  const destination = () => (album.data && !isSet() ? { id: album.data.id, title: album.data.title ?? "this album" } : null);

  return {
    view,
    albumId,
    photoId,
    inAlbum,
    inPhotoAlbum,
    isSet,
    showsCards,
    ui,
    patchUi,
    tree,
    categories,
    category,
    latest,
    album,
    photos,
    cards,
    items,
    order,
    total,
    albumSort,
    sortKey,
    desc,
    photosCacheKey,
    title,
    destination,
  };
}

export type LibraryScreen = ReturnType<typeof useLibraryScreen>;
