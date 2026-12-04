import { Upload } from "@lucide/solid";
import { Show } from "solid-js";
import type { AlbumDetail, AlbumNode, Category, Photo } from "@/api/client";
import { Button } from "@/components/ui/button";
import { cn } from "@/lib/utils";
import { CategoryInspector } from "./CategoryInspector";
import { CollectionInspector, GroupInspector } from "./CollectionInspector";
import type { CoverContext } from "./cover";
import { Inspector } from "./Inspector";
import { albumQuery } from "./queries";

/**
 * Right column of the library. With a selection: the photo inspector. Otherwise: the inspected collection (chosen
 * card or open album), or the summary of a group. Below the desktop width, the same content in a sheet (`embedded`:
 * no column border nor title bar, the sheet has its own).
 */
export function InspectorPanel(props: {
  selected: Photo[];
  total: number;
  title: string;
  latestUpload?: string | null;
  tree: AlbumNode[];
  cover: CoverContext | null;
  /** Collection to inspect when nothing is selected. */
  inspectedId: number | null;
  /** Group view: counts of its collections. */
  group: { albums: number; sets: number } | null;
  onDeleted: (album: AlbumDetail) => void;
  /** Category view: the category shown (rename, delete), when nothing is selected. */
  category?: Category;
  onCategoryDeleted: () => void;
  onImport: () => void;
  embedded?: boolean;
}) {
  const inspected = albumQuery(() => props.inspectedId);
  return (
    <div class={cn("flex min-h-0 flex-col bg-panel", props.embedded ? "h-full" : "border-l border-border")}>
      <Show when={!props.embedded}>
        <div class="flex h-11.5 shrink-0 items-center border-b border-border px-4 text-[13px] font-medium">Inspector</div>
      </Show>
      <div class="min-h-0 flex-1">
        <Show
          when={props.selected.length === 0 && (props.inspectedId !== null || props.group || props.category)}
          fallback={
            <Inspector
              selected={props.selected}
              total={props.total}
              viewLabel={props.title}
              latestUpload={props.latestUpload}
              tree={props.tree}
              cover={props.cover}
            />
          }
        >
          <div class="h-full overflow-y-auto" aria-label="Inspector">
            <Show
              when={props.category}
              fallback={
                <Show
                  when={props.inspectedId !== null}
                  fallback={
                    <GroupInspector
                      label={props.title}
                      albums={props.group?.albums ?? 0}
                      sets={props.group?.sets ?? 0}
                      latestUpload={props.latestUpload}
                    />
                  }
                >
                  <Show when={inspected.data} fallback={<p class="p-4 text-xs text-muted-foreground">Loading…</p>}>
                    {(detail) => (
                      // A new inspector per collection: its form starts from that collection's values (no reset effect).
                      <Show when={detail().id} keyed>
                        {(_id: number) => <CollectionInspector album={detail()} tree={props.tree} onDeleted={props.onDeleted} />}
                      </Show>
                    )}
                  </Show>
                </Show>
              }
            >
              {(c) => (
                // One inspector per category (keyed by id, not by object: a refetch of the counts keeps the title being typed).
                <Show when={c().id} keyed>
                  {(_id: number) => <CategoryInspector category={c()} onDeleted={props.onCategoryDeleted} />}
                </Show>
              )}
            </Show>
          </div>
        </Show>
      </div>
      <div class="shrink-0 border-t border-border p-2">
        <Button variant="secondary" class="h-9 w-full" onClick={() => props.onImport()}>
          <Upload /> Import content
        </Button>
      </div>
    </div>
  );
}
