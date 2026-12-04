import { Heart, Star } from "@lucide/solid";
import { For } from "solid-js";
import { LoadingImage } from "@/components/ui/loading-image";
import { type Photo } from "@/api/client";
import { Button } from "@/components/ui/button";
import { Select } from "@/components/ui/input";
import { LICENSES } from "@/lib/license";
import { cn, aria } from "@/lib/utils";
import { useLibraryActions } from "./queries";
import { DOWNLOADS, VISIBILITIES } from "@/lib/options";
import { Section, Field, common, useSaver, SaveState } from "./inspectorParts";

/** A DOM node can only exist in one place: each menu must create its own option. */
const Mixed = () => (
  <option value="" disabled>
    Mixed values
  </option>
);

export function MultiPhotos(props: { photos: Photo[] }) {
  const lib = useLibraryActions();
  const { state, save } = useSaver();
  const ids = () => props.photos.map((p) => p.id);
  const patchAll = (body: Record<string, unknown>) => save(() => lib.patchPhotos(ids(), body));
  const allFav = () => props.photos.every((p) => p.favorite);
  const allFeat = () => props.photos.every((p) => p.featured);
  return (
    <>
      <div class="border-b border-border p-3">
        <div class="grid grid-cols-3 gap-1">
          <For each={props.photos.slice(0, 6)}>
            {(p) => (
              <div class="relative flex aspect-square items-center justify-center overflow-hidden bg-black">
                <LoadingImage src={p.urls.small} alt="" class="max-h-full max-w-full object-contain" />
              </div>
            )}
          </For>
        </div>
        <p class="mt-2 text-[13px] font-medium">{props.photos.length} photos selected</p>
        <div class="mt-2 flex items-center gap-1">
          <Button
            size="sm"
            variant={allFav() ? "default" : "secondary"}
            aria-pressed={aria(allFav())}
            onClick={() => patchAll({ favorite: !allFav() })}
          >
            <span class={cn("inline-flex", allFav() && "[&>svg]:fill-current")}>
              <Heart class="size-3.5" />
            </span>{" "}
            Favorite
          </Button>
          <Button
            size="sm"
            variant={allFeat() ? "default" : "secondary"}
            aria-pressed={aria(allFeat())}
            onClick={() => patchAll({ featured: !allFeat() })}
          >
            <span class={cn("inline-flex", allFeat() && "[&>svg]:fill-current")}>
              <Star class="size-3.5" />
            </span>{" "}
            Featured
          </Button>
          <SaveState state={state()} />
        </div>
      </div>
      <Section title="Edit the selection">
        <Field label="License" for="mi-license">
          <Select
            id="mi-license"
            value={common(props.photos, (p) => p.license) ?? ""}
            onChange={(e) => patchAll({ license: e.currentTarget.value })}
          >
            <Mixed />
            <For each={LICENSES} keyed={(l) => l.value}>
              {(l) => <option value={l().value}>{l().label}</option>}
            </For>
          </Select>
        </Field>
        <Field label="Visibility" for="mi-vis">
          <Select
            id="mi-vis"
            value={common(props.photos, (p) => p.visibility) ?? ""}
            onChange={(e) => patchAll({ visibility: e.currentTarget.value })}
          >
            <Mixed />
            <For each={VISIBILITIES} keyed={(v) => v.value}>
              {(v) => <option value={v().value}>{v().label}</option>}
            </For>
          </Select>
        </Field>
        <Field label="Download" for="mi-dl">
          <Select
            id="mi-dl"
            value={common(props.photos, (p) => p.max_download) ?? ""}
            onChange={(e) => patchAll({ max_download: e.currentTarget.value })}
          >
            <Mixed />
            <For each={DOWNLOADS} keyed={(d) => d.value}>
              {(d) => <option value={d().value}>{d().label}</option>}
            </For>
          </Select>
        </Field>
      </Section>
    </>
  );
}
