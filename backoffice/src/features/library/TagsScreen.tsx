import { Tags } from "@lucide/solid";
import { createMemo, createSignal, For, Show } from "solid-js";
import type { Tag } from "@/api/client";
import { Input, Select } from "@/components/ui/input";
import { Sheet, SheetContent } from "@/components/ui/sheet";
import { createMediaQuery, DESKTOP, WIDE } from "@/lib/media";
import { plural } from "@/lib/text";
import { cn } from "@/lib/utils";
import { usageText } from "./categories";
import { TagInspector } from "./TagInspector";
import { filterTags, sortTags, type TagSort } from "./tags";

const SORTS: { key: TagSort; label: string }[] = [
  { key: "name", label: "Name" },
  { key: "most", label: "Most used" },
  { key: "least", label: "Least used" },
];

/** Tags screen (`/library/tags`): the center and right columns of the library. Every tag, to rename, merge or delete. */
export function TagsScreen(props: { tags: Tag[] | undefined; pending: boolean }) {
  const [filter, setFilter] = createSignal("");
  const [sort, setSort] = createSignal<TagSort>("name");
  const all = () => props.tags ?? [];
  const shown = createMemo(() => sortTags(filterTags(all(), filter()), sort()));
  // The chosen tag: an id, so that it follows the refetched list (and is gone once deleted or merged).
  const [chosen, setChosen] = createSignal<number | null>(null);
  const selected = createMemo(() => all().find((t) => t.id === chosen()));
  // Below the desktop width the inspector is a sheet, opened by choosing a tag and closed by leaving the choice.
  const desktop = createMediaQuery(DESKTOP);
  const wide = createMediaQuery(WIDE);
  /** The chosen tag's inspector (a component: in the column or in the sheet, never both). */
  const ChosenTag = () => (
    <Show
      when={selected()}
      fallback={<p class="p-4 text-[13px] text-muted-foreground">Choose a tag to rename it, merge it into another one or delete it.</p>}
    >
      {(tag) => (
        // One inspector per tag (keyed by id: a refetch of the counts keeps the name being typed).
        <Show when={tag().id} keyed>
          {(_id: number) => <TagInspector tag={tag()} all={all()} onMerged={(into) => setChosen(into.id)} />}
        </Show>
      )}
    </Show>
  );
  let list!: HTMLUListElement;

  /** Up and down arrows: the previous or next tag shown, focused. */
  const onKey = (e: KeyboardEvent) => {
    const step = e.key === "ArrowDown" ? 1 : e.key === "ArrowUp" ? -1 : 0;
    if (step === 0 || shown().length === 0) return;
    e.preventDefault();
    const i = shown().findIndex((t) => t.id === chosen());
    const next = shown()[i < 0 ? 0 : Math.min(shown().length - 1, Math.max(0, i + step))];
    if (!next) return;
    setChosen(next.id);
    list.querySelector<HTMLElement>(`[data-tag-id="${next.id}"]`)?.focus();
  };

  return (
    <>
      <main class="flex min-h-0 min-w-0 flex-col" data-testid="tags-screen">
        <div class="flex h-[46px] shrink-0 items-center gap-2 border-b border-border px-3">
          <span class="text-[13px] font-medium">Tags</span>
          <Input
            class="ml-auto h-8 w-full min-w-0 max-w-56"
            type="search"
            placeholder="Filter"
            aria-label="Filter the tags"
            value={filter()}
            onInput={(e) => setFilter(e.currentTarget.value)}
          />
          <Select
            class="h-8 w-32 shrink-0 md:w-36"
            aria-label="Sort the tags"
            value={sort()}
            onChange={(e) => setSort(e.currentTarget.value as TagSort)}
          >
            <For each={SORTS}>{(s) => <option value={s.key}>{s.label}</option>}</For>
          </Select>
        </div>

        <div class="min-h-0 flex-1 overflow-y-auto">
          <Show when={!props.pending || props.tags} fallback={<p class="p-8 text-center text-muted-foreground">Loading…</p>}>
            <Show
              when={all().length > 0}
              fallback={
                <div class="flex h-full flex-col items-center justify-center gap-3 text-center text-muted-foreground">
                  <Tags class="size-10 opacity-40" />
                  <p>No tags yet.</p>
                  <p class="max-w-sm text-xs">Tags are typed in the inspector of a photo or a collection.</p>
                </div>
              }
            >
              <Show when={shown().length > 0} fallback={<p class="p-5 text-xs text-muted-foreground">No tag matches this filter.</p>}>
                <ul class="divide-y divide-border" aria-label="Tags" ref={list} onKeyDown={onKey}>
                  <For each={shown()} keyed={(t) => t.id}>
                    {(t) => (
                      <li>
                        <button
                          type="button"
                          data-tag-id={t().id}
                          aria-current={chosen() === t().id ? "true" : undefined}
                          class={cn(
                            "flex w-full items-center gap-3 px-4 py-2.5 text-left text-[15px] outline-none md:py-1.5 md:text-[13px] transition-colors focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-ring",
                            chosen() === t().id ? "bg-primary/10 font-medium" : "hover:bg-accent/50",
                          )}
                          onClick={() => setChosen(t().id)}
                        >
                          <span class="truncate">{t().name}</span>
                          <span class="ml-auto shrink-0 text-xs text-muted-foreground">{usageText(t().usage) ?? "unused"}</span>
                        </button>
                      </li>
                    )}
                  </For>
                </ul>
              </Show>
            </Show>
          </Show>
        </div>

        <div class="flex h-[54px] shrink-0 items-center gap-3 border-t border-border px-3 text-xs text-muted-foreground">
          <span data-testid="tags-total">{plural(all().length, "tag")}</span>
          <Show when={shown().length !== all().length}>
            <span>/ {shown().length} shown</span>
          </Show>
        </div>
      </main>

      <Show
        when={desktop()}
        fallback={
          <Sheet open={selected() !== undefined} onOpenChange={(open) => !open && setChosen(null)}>
            <SheetContent side={wide() ? "right" : "bottom"} title={selected()?.name ?? "Tag"}>
              <div aria-label="Inspector">
                <ChosenTag />
              </div>
            </SheetContent>
          </Sheet>
        }
      >
        <div class="flex min-h-0 flex-col border-l border-border bg-panel">
          <div class="flex h-[46px] shrink-0 items-center border-b border-border px-4 text-[13px] font-medium">Inspector</div>
          <div class="min-h-0 flex-1 overflow-y-auto" aria-label="Inspector">
            <ChosenTag />
          </div>
        </div>
      </Show>
    </>
  );
}
