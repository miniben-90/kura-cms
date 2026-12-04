import { useNavigate } from "@solidjs/router";
import { createSignal } from "solid-js";
import { errorMessage } from "@/api/client";
import { notify } from "@/components/ui/toast";
import { appHref } from "@/lib/path";
import type { NewCollection } from "./CollectionDialog";
import { viewPath } from "./model";
import { useLibraryActions } from "./queries";
import { expandSet } from "./Sidebar";

/** "New collection" dialog: creates the album or set, its tags and categories, then opens it. */
export function useCreateCollection() {
  const navigate = useNavigate();
  const lib = useLibraryActions();
  const [isOpen, setOpen] = createSignal(false);
  const [busy, setBusy] = createSignal(false);
  const [error, setError] = createSignal<string | null>(null);

  const open = () => {
    setError(null);
    setOpen(true);
  };

  const submit = async (c: NewCollection) => {
    setError(null);
    setBusy(true);
    try {
      const created = await lib.createAlbum({
        title: c.title,
        description: c.description || null,
        summary: c.summary || null,
        album_type: c.album_type,
        visibility: c.visibility,
        parent_id: c.parent_id,
      });
      // Tags and categories go through their own routes; a new category is created first.
      const categoryIds = [...c.categoryIds];
      for (const name of c.newCategories) categoryIds.push((await lib.createCategory(name)).id);
      if (c.tags.length) await lib.setAlbumTags(created.id, c.tags);
      if (categoryIds.length) await lib.setAlbumCategories(created.id, categoryIds);
      setOpen(false);
      notify(c.album_type === "set" ? "Set created" : "Album created");
      if (c.parent_id) expandSet(c.parent_id);
      navigate(appHref(viewPath({ kind: "album", id: created.id })));
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      setBusy(false);
    }
  };

  return { isOpen, setOpen, open, busy, error, submit };
}
