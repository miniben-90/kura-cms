import { Show } from "solid-js";
import type { AlbumNode, Photo } from "@/api/client";
import { formatDay } from "@/lib/dates";
import { Section, Field } from "./inspectorParts";
import type { CoverContext } from "./cover";
import { SinglePhoto } from "./PhotoInspector";
import { MultiPhotos } from "./MultiPhotoInspector";

export function Inspector(props: {
  selected: Photo[];
  total: number;
  viewLabel: string;
  latestUpload?: string | null;
  tree: AlbumNode[];
  cover?: CoverContext | null;
}) {
  return (
    <div class="h-full overflow-y-auto" aria-label="Inspector">
      <Show
        when={props.selected.length > 0}
        fallback={
          <>
            <Section title="Properties">
              <Field label="Photos">
                <span class="text-[13px] text-foreground/80">{props.total}</span>
              </Field>
              <Field label="View">
                <span class="text-[13px] text-foreground/80">{props.viewLabel}</span>
              </Field>
            </Section>
            <Show when={props.latestUpload}>
              <Section title="History">
                <Field label="Latest import">
                  <span class="text-[13px] text-foreground/80">{formatDay(props.latestUpload)}</span>
                </Field>
              </Section>
            </Show>
            <p class="px-4 py-3 text-xs text-muted-foreground">Select a photo to see and edit its properties.</p>
          </>
        }
      >
        <Show when={props.selected.length === 1 ? props.selected[0] : undefined} fallback={<MultiPhotos photos={props.selected} />}>
          {(photo) => (
            // A new inspector per photo: its form starts from that photo's values (no reset effect).
            <Show when={photo().id} keyed>
              {(_id: number) => <SinglePhoto photo={photo()} tree={props.tree} cover={props.cover} />}
            </Show>
          )}
        </Show>
      </Show>
    </div>
  );
}
