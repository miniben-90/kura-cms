import { FileImage, Upload, X } from "@lucide/solid";
import { createSignal, For, Show } from "solid-js";
import type { Visibility } from "@/api/client";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { Label, Select } from "@/components/ui/input";
import { formatBytes } from "@/lib/dates";
import { cn } from "@/lib/utils";
import { uploads } from "./uploads";
import { VISIBILITIES } from "@/lib/options";
import { settingQuery } from "@/api/settings";

const ACCEPT = "image/*,.jpg,.jpeg,.png,.tif,.tiff,.gif,.webp,.cr2,.cr3,.nef,.nrw,.arw,.dng,.orf,.rw2,.raf,.pef,.srw";

/**
 * Choice of files and options. The upload itself is handed to the shared queue: the dialog closes and the progress
 * panel takes over (same path as dropping files directly on the grid).
 */
export function ImportDialog(props: { open: boolean; onOpenChange: (o: boolean) => void; album?: { id: number; title: string } | null }) {
  const [files, setFiles] = createSignal<File[]>([]);
  const defaultVisibility = settingQuery("import.visibility");
  const [chosen, setChosen] = createSignal<Visibility | null>(null);
  const visibility = () => chosen() ?? (defaultVisibility.data as Visibility | null | undefined) ?? "private";
  const [toAlbum, setToAlbum] = createSignal(true);
  const [over, setOver] = createSignal(false);
  let input!: HTMLInputElement;

  const close = (open: boolean) => {
    if (!open) {
      setFiles([]);
      setOver(false);
      setToAlbum(true);
      setChosen(null);
    }
    props.onOpenChange(open);
  };
  const add = (list: FileList | File[] | null) => {
    if (!list) return;
    // Same name and same size: already in the list.
    const known = new Set(files().map((f) => `${f.name}:${f.size}`));
    setFiles([...files(), ...[...list].filter((f) => !known.has(`${f.name}:${f.size}`))]);
  };
  const start = () => {
    const album = props.album && toAlbum() ? props.album : null;
    uploads.enqueue(files(), { visibility: visibility(), albumId: album?.id ?? null }, album?.title);
    close(false);
  };

  return (
    <Dialog open={props.open} onOpenChange={close}>
      <DialogContent class="max-w-xl">
        <DialogHeader>
          <DialogTitle>Import content</DialogTitle>
          <DialogDescription>
            Add images to the library (JPEG, PNG, TIFF, GIF, WebP, RAW). You can also drop files directly on the grid.
          </DialogDescription>
        </DialogHeader>

        <div class="space-y-4 px-5 py-4">
          <div
            class={cn(
              "flex h-32 cursor-pointer flex-col items-center justify-center gap-1 rounded-md border border-dashed text-center transition-colors",
              over() ? "border-primary bg-primary/10" : "border-border bg-background hover:bg-accent/40",
            )}
            onClick={() => input.click()}
            onDragOver={(e) => {
              e.preventDefault();
              setOver(true);
            }}
            onDragLeave={() => setOver(false)}
            onDrop={(e) => {
              e.preventDefault();
              e.stopPropagation();
              setOver(false);
              add(e.dataTransfer?.files ?? null);
            }}
            role="button"
            tabindex={0}
            onKeyDown={(e) => {
              if (e.key !== "Enter" && e.key !== " ") return;
              e.preventDefault();
              input.click();
            }}
            aria-label="Choose files"
          >
            <Upload class="size-6 text-primary" />
            <span class="text-[13px]">Drop files here or click to browse</span>
            <span class="text-xs text-muted-foreground">JPG, PNG, TIFF, GIF, WebP, RAW</span>
          </div>
          <input
            ref={input}
            type="file"
            multiple
            accept={ACCEPT}
            class="hidden"
            data-testid="file-input"
            onChange={(e) => {
              add(e.currentTarget.files);
              e.currentTarget.value = "";
            }}
          />

          <Show when={files().length > 0}>
            <ul class="max-h-56 space-y-1 overflow-y-auto text-[13px]" aria-label="Files">
              {/* Keyed by identity (each File is its own object; two files may share a date): `f` is the file itself. */}
              <For each={files()}>
                {(f) => (
                  <li class="flex items-center gap-2 rounded-md bg-background px-2.5 py-1.5">
                    <FileImage class="size-4 shrink-0 text-muted-foreground" />
                    <span class="min-w-0 flex-1 truncate">{f.name}</span>
                    <span class="shrink-0 text-xs text-muted-foreground">{formatBytes(f.size)}</span>
                    <button
                      class="text-muted-foreground hover:text-destructive"
                      onClick={() => setFiles(files().filter((x) => x !== f))}
                      aria-label={`Remove ${f.name}`}
                    >
                      <X class="size-3.5" />
                    </button>
                  </li>
                )}
              </For>
            </ul>
          </Show>

          <div class="grid grid-cols-[90px_1fr] items-center gap-x-3">
            <Label for="imp-vis">Visibility</Label>
            <Select id="imp-vis" value={visibility()} onChange={(e) => setChosen(e.currentTarget.value as Visibility)}>
              <For each={VISIBILITIES} keyed={(v) => v.value}>
                {(v) => <option value={v().value}>{v().label}</option>}
              </For>
            </Select>
          </div>
        </div>

        <DialogFooter class="justify-between">
          <Show when={props.album} fallback={<span />}>
            {(album) => (
              <Checkbox checked={toAlbum()} onChange={setToAlbum}>
                Add to "{album().title}" after the import
              </Checkbox>
            )}
          </Show>
          <div class="flex gap-2">
            <Button variant="secondary" onClick={() => close(false)}>
              Cancel
            </Button>
            <Button disabled={files().length === 0} onClick={start}>
              Import {files().length > 0 ? `(${files().length})` : ""}
            </Button>
          </div>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
