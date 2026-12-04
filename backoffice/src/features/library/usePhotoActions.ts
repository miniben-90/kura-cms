import type { Photo, Visibility } from "@/api/client";
import { notify } from "@/components/ui/toast";
import type { EditActions } from "./LibraryToolbar";
import { useLibraryActions } from "./queries";
import type { LibraryScreen } from "./useLibraryScreen";
import type { Selection } from "./useSelection";

type Run = (fn: () => Promise<unknown>, success?: string) => Promise<boolean>;

/** Actions of the toolbar on the selected photos. `remove` only asks: the deletion is confirmed in a dialog. */
export function usePhotoActions(screen: LibraryScreen, selection: Selection<Photo>, run: Run, askDelete: () => void): EditActions {
  const lib = useLibraryActions();
  const { selected, ids } = selection;
  /** Actions only offered inside an album. */
  const inOpenAlbum = (fn: (albumId: number) => Promise<unknown>) => () => {
    const id = screen.albumId();
    return id === null ? Promise.resolve() : fn(id);
  };
  const publicLinks = () =>
    selected()
      .filter((p) => p.visibility === "public" && p.slug)
      .map((p) => `${window.location.origin}/photos/${p.slug}`);

  const copyPublicLinks = async () => {
    const links = publicLinks();
    if (links.length === 0) {
      notify("No public photo in the selection", "error");
      return;
    }
    try {
      await navigator.clipboard.writeText(links.join("\n"));
      notify(links.length === 1 ? "Link copied" : `${links.length} links copied`);
    } catch {
      notify("Could not copy", "error");
    }
  };

  return {
    addToAlbum: (id: number) => void run(() => lib.addToAlbum(id, ids()), "Added to the album"),
    removeFromAlbum: () =>
      void run(
        inOpenAlbum((id) => lib.removeFromAlbum(id, ids())),
        "Removed from the album",
      ),
    setCover: () =>
      void run(
        inOpenAlbum((id) => lib.setCovers(id, ids())),
        "Cover set",
      ),
    setVisibility: (v: Visibility) => void run(() => lib.patchPhotos(ids(), { visibility: v })),
    toggleFavorite: () => void run(() => lib.patchPhotos(ids(), { favorite: !selected().every((p) => p.favorite) })),
    toggleFeatured: () => void run(() => lib.patchPhotos(ids(), { featured: !selected().every((p) => p.featured) })),
    viewOnSite: () => {
      const slug = selected()[0]?.slug;
      if (slug) window.open(`/photos/${slug}`, "_blank", "noopener");
    },
    share: () => void copyPublicLinks(),
    remove: askDelete,
  };
}
