import { loginUrl, parseErrorBody, type Photo, type Visibility } from "@/api/client";

export interface UploadOptions {
  /** Missing: the server applies the default visibility of the settings (otherwise private). */
  visibility?: Visibility;
  albumId?: number | null;
}

export class UploadError extends Error {
  constructor(
    public status: number,
    message: string,
  ) {
    super(message);
  }
}

/** Uploads a photo with `POST /api/photos` (XHR: the only way to get the upload progress). */
export function uploadPhoto(file: File, opts: UploadOptions, onProgress: (fraction: number) => void, signal?: AbortSignal): Promise<Photo> {
  return new Promise((resolve, reject) => {
    const xhr = new XMLHttpRequest();
    const form = new FormData();
    form.append("file", file, file.name);
    if (opts.visibility) form.append("visibility", opts.visibility);
    if (opts.albumId) form.append("album_id", String(opts.albumId));

    xhr.open("POST", "/api/photos");
    xhr.withCredentials = true;
    xhr.setRequestHeader("Accept", "application/json");
    xhr.upload.onprogress = (e) => e.lengthComputable && onProgress(e.loaded / e.total);
    xhr.onload = () => {
      let body: unknown = null;
      try {
        body = JSON.parse(xhr.responseText);
      } catch {
        /* non-JSON response */
      }
      if (xhr.status >= 200 && xhr.status < 300) {
        resolve(body as Photo);
        return;
      }
      if (xhr.status === 401) window.location.assign(loginUrl());
      reject(new UploadError(xhr.status, parseErrorBody(body).message ?? `Error ${xhr.status}`));
    };
    xhr.onerror = () => reject(new UploadError(0, "Connection interrupted"));
    xhr.onabort = () => reject(new UploadError(0, "Upload cancelled"));
    signal?.addEventListener("abort", () => xhr.abort(), { once: true });
    xhr.send(form);
  });
}

export type UploadStatus = "waiting" | "uploading" | "done" | "error";

export interface UploadItem {
  id: number;
  file: File;
  status: UploadStatus;
  /** From 0 to 1. */
  progress: number;
  error?: string;
  photo?: Photo;
}

export interface QueueItem extends UploadItem {
  opts: UploadOptions;
  /** Shown destination (album name), for the user's information. */
  label?: string;
}

export interface QueueSummary {
  ok: number;
  failed: number;
}

/**
 * Upload queue: at most `concurrency` concurrent uploads. Files can be added at any time, even during
 * an upload (batches follow each other). `onIdle` is called when the queue empties, with the report since the last drain.
 */
export class UploadQueue {
  private items: QueueItem[] = [];
  private running = 0;
  private nextId = 0;
  private controller = new AbortController();
  private batch: QueueSummary = { ok: 0, failed: 0 };

  constructor(
    private cfg: {
      concurrency?: number;
      upload?: typeof uploadPhoto;
      onChange: (items: QueueItem[]) => void;
      onIdle?: (summary: QueueSummary) => void;
    },
  ) {}

  add(files: File[], opts: UploadOptions, label?: string) {
    if (files.length === 0) return;
    if (this.controller.signal.aborted && this.running === 0) this.controller = new AbortController();
    for (const file of files) this.items.push({ id: this.nextId++, file, status: "waiting", progress: 0, opts, label });
    this.emit();
    this.pump();
  }

  get active(): boolean {
    return this.running > 0 || this.items.some((i) => i.status === "waiting");
  }

  /** Stops the upload in progress and drops the waiting files. */
  cancel() {
    this.controller.abort();
    for (const i of this.items) {
      if (i.status === "waiting") {
        i.status = "error";
        i.error = "Cancelled";
        this.batch.failed++;
      }
    }
    this.emit();
    this.maybeIdle();
  }

  /** Removes from the list what is finished (succeeded or failed). */
  clearFinished() {
    this.items = this.items.filter((i) => i.status === "waiting" || i.status === "uploading");
    this.emit();
  }

  private emit() {
    this.cfg.onChange(this.items.map((i) => ({ ...i })));
  }

  private pump() {
    const limit = this.cfg.concurrency ?? 2;
    while (this.running < limit && !this.controller.signal.aborted) {
      const next = this.items.find((i) => i.status === "waiting");
      if (!next) break;
      void this.start(next);
    }
    this.maybeIdle();
  }

  private async start(item: QueueItem) {
    this.running++;
    item.status = "uploading";
    this.emit();
    try {
      item.photo = await (this.cfg.upload ?? uploadPhoto)(
        item.file,
        item.opts,
        (f) => {
          item.progress = f;
          this.emit();
        },
        this.controller.signal,
      );
      item.status = "done";
      item.progress = 1;
      this.batch.ok++;
    } catch (e) {
      item.status = "error";
      item.error = e instanceof Error ? e.message : String(e);
      this.batch.failed++;
    } finally {
      this.running--;
      this.emit();
      this.pump();
    }
  }

  private maybeIdle() {
    if (this.running > 0 || this.items.some((i) => i.status === "waiting")) return;
    if (this.batch.ok + this.batch.failed === 0) return;
    const summary = this.batch;
    this.batch = { ok: 0, failed: 0 };
    this.cfg.onIdle?.(summary);
  }
}
