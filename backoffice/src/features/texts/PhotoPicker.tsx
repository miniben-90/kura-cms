import { Check } from "@lucide/solid";
import { createSignal, For, Show } from "solid-js";
import { LoadingImage } from "@/components/ui/loading-image";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { aria } from "@/lib/utils";
import { photoPickerQuery } from "./queries";

/** Choice of one or more photos of the library. */
export function PhotoPicker(props: {
  open: boolean;
  onOpenChange: (o: boolean) => void;
  multiple?: boolean;
  initial?: number[];
  title?: string;
  onPick: (ids: number[]) => void;
}) {
  const [q, setQ] = createSignal("");
  const [picked, setPicked] = createSignal<number[]>(props.initial ?? []);
  const photos = photoPickerQuery(q, () => props.open);

  const toggle = (id: number) => {
    if (!props.multiple) return setPicked([id]);
    setPicked((c) => (c.includes(id) ? c.filter((x) => x !== id) : [...c, id]));
  };
  const confirm = () => {
    props.onPick(picked());
    props.onOpenChange(false);
  };

  return (
    <Dialog
      open={props.open}
      onOpenChange={(o) => {
        if (o) setPicked(props.initial ?? []);
        props.onOpenChange(o);
      }}
    >
      <DialogContent class="max-w-3xl">
        <DialogHeader>
          <DialogTitle>{props.title ?? (props.multiple ? "Choose photos" : "Choose a photo")}</DialogTitle>
          <DialogDescription>Photos of your library{props.multiple ? " — the selection order is kept." : "."}</DialogDescription>
        </DialogHeader>
        <div class="space-y-3 p-4">
          <Input placeholder="Search…" value={q()} onInput={(e) => setQ(e.currentTarget.value)} aria-label="Search a photo" />
          <div class="grid max-h-[50vh] grid-cols-4 gap-2 overflow-y-auto sm:grid-cols-6">
            <For
              each={photos.data?.data}
              fallback={
                <p class="col-span-full py-8 text-center text-sm text-muted-foreground">{photos.isLoading ? "Loading…" : "No photos."}</p>
              }
            >
              {(p) => (
                <button
                  type="button"
                  class={[
                    "relative aspect-square overflow-hidden rounded-md border border-border bg-background focus-visible:outline-2 focus-visible:outline-ring",
                    { "ring-2 ring-primary": picked().includes(p.id) },
                  ]}
                  aria-pressed={aria(picked().includes(p.id))}
                  aria-label={p.title || `Photo ${p.id}`}
                  onClick={() => toggle(p.id)}
                  onDblClick={() => {
                    if (props.multiple) return;
                    setPicked([p.id]);
                    confirm();
                  }}
                >
                  <LoadingImage src={p.urls.small} alt="" class="size-full object-cover" loading="lazy" />
                  <Show when={picked().includes(p.id)}>
                    <span class="absolute right-1 top-1 grid size-5 place-items-center rounded-full bg-primary text-primary-foreground">
                      {props.multiple ? (
                        <span class="text-[10px] font-medium">{picked().indexOf(p.id) + 1}</span>
                      ) : (
                        <Check class="size-3" />
                      )}
                    </span>
                  </Show>
                </button>
              )}
            </For>
          </div>
        </div>
        <DialogFooter>
          <Button variant="secondary" onClick={() => props.onOpenChange(false)}>
            Cancel
          </Button>
          <Button disabled={!picked().length && !props.multiple} onClick={confirm}>
            {props.multiple ? `Confirm (${picked().length})` : "Choose"}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
