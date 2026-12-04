import { useNavigate } from "@solidjs/router";
import { createEffect, createMemo } from "solid-js";
import type { Photo } from "@/api/client";
import { appHref } from "@/lib/path";
import { viewHref, viewPath } from "./model";
import { photoQuery } from "./queries";
import type { LibraryScreen } from "./useLibraryScreen";

/**
 * Single photo view (Koken's "photo" display mode): the photo shown is in the URL (`?photo=12`), so Back returns
 * to the thumbnails and the address can be reloaded or shared. Opening adds a history entry; previous/next replace
 * it (Back does not step through every photo). The selection follows the photo shown (inspector, toolbar): derived by
 * `useSelection` (its `follow` source, given by `Library`), not written from here.
 */
export function usePhotoView(screen: LibraryScreen) {
  const navigate = useNavigate();
  const { photoId, items, photos, view } = screen;

  const index = createMemo(() => {
    const id = photoId();
    return id === null ? -1 : items().findIndex((p) => p.id === id);
  });
  // Not among the loaded photos (a link to a photo further down, or outside the view): read on its own meanwhile.
  // Equality-gated: stepping between loaded photos keeps `null`, so the query's options do not change on each step
  // (otherwise every `?photo=` write re-ran it: EFFECT_RELAY_TEAR, and ABANDONED_FLIGHTS when stepping fast).
  const missing = createMemo(() => (index() < 0 ? photoId() : null));
  const single = photoQuery(missing);
  const photo = (): Photo | undefined => items()[index()] ?? single.data;

  /** The end of what is loaded is near: the next page (`cancelRefetch: false`: joins a fetch already running). */
  const loadMoreNear = (i: number) => {
    if (i >= items().length - 2 && photos.hasNextPage) void photos.fetchNextPage({ cancelRefetch: false });
  };
  const open = (id: number) => {
    loadMoreNear(items().findIndex((p) => p.id === id));
    navigate(appHref(viewHref(view(), id)));
  };
  const close = () => navigate(appHref(viewPath(view())));
  const step = (delta: -1 | 1) => {
    const next = items()[index() + delta];
    if (!next) return;
    loadMoreNear(index() + delta);
    navigate(appHref(viewHref(view(), next.id)), { replace: true });
  };

  // A photo not loaded yet (link, reload, Back): the next page, again after each page until it is found. Keyed on
  // the loaded count only: reading the query's state (`hasNextPage`, `isFetchingNextPage`) here would make the fetch
  // re-run the effect (EFFECT_WRITES_OWN_SOURCE). Past the last page, `fetchNextPage` does not request anything.
  createEffect(
    () => (photoId() !== null && index() < 0 ? items().length : null),
    (loaded) => {
      if (loaded !== null) void photos.fetchNextPage({ cancelRefetch: false });
    },
  );

  // A photo that does not exist (deleted, wrong link): back to the thumbnails.
  createEffect(
    () => photoId() !== null && index() < 0 && !photos.hasNextPage && single.isError,
    (gone) => {
      if (gone) navigate(appHref(viewPath(view())), { replace: true });
    },
  );

  // The neighbours are fetched in advance (browser cache): moving feels instant.
  createEffect(
    () => {
      const i = index();
      return i < 0 ? [] : [items()[i - 1], items()[i + 1]].filter((p): p is Photo => !!p).map((p) => p.urls.xlarge);
    },
    (urls) => {
      for (const u of urls) new Image().src = u;
    },
  );

  return {
    photo,
    /** Position in the photos of the view (1-based), or `null` while it is not among the loaded ones. */
    position: () => (index() >= 0 ? index() + 1 : null),
    hasPrevious: () => index() > 0,
    hasNext: () => index() >= 0 && index() < items().length - 1,
    isOpen: () => photoId() !== null,
    open,
    close,
    step,
  };
}
