import { createSignal, type Accessor } from "solid-js";
import { notify } from "@/components/ui/toast";
import { droppedFiles, hasFiles } from "./filedrop";
import { uploads } from "./uploads";

/** Album that receives imported files (`null`: the library only). */
export interface ImportDestination {
  id: number;
  title: string;
}

/** Imports files dropped from the desktop right away, without going through the import dialog. */
export function importFiles(files: File[], folders: number, dest: ImportDestination | null): void {
  if (folders > 0) notify("Folders are not supported: drop the files themselves.", "error");
  if (files.length === 0) {
    if (folders === 0) notify("No file to import.", "error");
    return;
  }
  // No forced visibility: the server applies the "Import" setting (private until decided otherwise).
  uploads.enqueue(files, { albumId: dest?.id ?? null }, dest?.title);
}

/**
 * Drop zone for desktop files: `active()` while files are dragged over it (to show an overlay), `handlers` to spread
 * on the element. Dropped files go to `destination()`.
 */
export function createFileDropZone(destination: Accessor<ImportDestination | null>) {
  const [active, setActive] = createSignal(false);
  // dragenter/dragleave fire for every child crossed: the zone is left when the count is back to zero.
  let depth = 0;
  const handlers = {
    onDragEnter: (e: DragEvent) => {
      if (!hasFiles(e)) return;
      e.preventDefault();
      depth++;
      setActive(true);
    },
    onDragOver: (e: DragEvent) => {
      if (!hasFiles(e)) return;
      e.preventDefault();
      if (e.dataTransfer) e.dataTransfer.dropEffect = "copy";
    },
    onDragLeave: (e: DragEvent) => {
      if (!hasFiles(e)) return;
      depth = Math.max(0, depth - 1);
      if (depth === 0) setActive(false);
    },
    onDrop: (e: DragEvent) => {
      if (!hasFiles(e) || !e.dataTransfer) return;
      e.preventDefault();
      depth = 0;
      setActive(false);
      const { files, folders } = droppedFiles(e.dataTransfer);
      importFiles(files, folders, destination());
    },
  };
  return { active, handlers };
}

/**
 * A file dropped next to a drop zone would make the browser open the image, and the application would be left:
 * such drops are refused until the returned function is called.
 */
export function guardWindowFileDrops(): () => void {
  const guard = (e: DragEvent) => {
    if (!hasFiles(e)) return;
    if (!e.defaultPrevented && e.dataTransfer) e.dataTransfer.dropEffect = "none";
    e.preventDefault();
  };
  window.addEventListener("dragover", guard);
  window.addEventListener("drop", guard);
  return () => {
    window.removeEventListener("dragover", guard);
    window.removeEventListener("drop", guard);
  };
}
