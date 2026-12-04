/** A drag coming from the desktop (files), as opposed to an internal drag of the application. */
export function hasFiles(e: DragEvent): boolean {
  return !!e.dataTransfer && Array.from(e.dataTransfer.types).includes("Files");
}

/** What a drop gives: `items` and `webkitGetAsEntry` are missing in some environments (then `files` is used). */
interface DroppedItem {
  kind: string;
  getAsFile: () => File | null;
  webkitGetAsEntry?: () => { isDirectory: boolean } | null;
}
interface DroppedData {
  files: FileList | File[];
  items?: ArrayLike<DroppedItem> | null;
}

/**
 * Files of a drop. Folders are discarded (and counted): the browser presents them as empty "files".
 * Call it **during** the `drop` event: the list can no longer be read afterwards.
 */
export function droppedFiles(dt: DroppedData): { files: File[]; folders: number } {
  const files: File[] = [];
  let folders = 0;
  const items = dt.items ? Array.from(dt.items) : [];
  if (items.length > 0) {
    for (const item of items) {
      if (item.kind !== "file") continue;
      const entry = item.webkitGetAsEntry?.();
      if (entry?.isDirectory) {
        folders++;
        continue;
      }
      const file = item.getAsFile();
      if (file) files.push(file);
    }
  } else {
    files.push(...Array.from(dt.files));
  }
  return { files, folders };
}
