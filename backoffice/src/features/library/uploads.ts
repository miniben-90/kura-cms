import { createSignal } from "solid-js";
import { UploadQueue, type QueueItem, type QueueSummary, type UploadOptions } from "@/lib/upload";

/**
 * Single upload queue of the application: the import dialog, dropping files on the grid and dropping on an album of
 * the left column all add their files to it; the progress panel shows it.
 */
const [items, setItems] = createSignal<QueueItem[]>([]);
let finished: ((s: QueueSummary) => void) | undefined;

const queue = new UploadQueue({ onChange: setItems, onIdle: (s) => finished?.(s) });

export const uploads = {
  items,
  enqueue: (files: File[], opts: UploadOptions, label?: string) => queue.add(files, opts, label),
  cancel: () => queue.cancel(),
  dismiss: () => queue.clearFinished(),
  /** Called each time the queue empties (to re-read the library and notify the user). */
  onFinished: (fn: ((s: QueueSummary) => void) | undefined) => (finished = fn),
};
