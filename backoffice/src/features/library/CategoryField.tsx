import { Plus } from "@lucide/solid";
import { createSignal, For, Show } from "solid-js";
import type { Category } from "@/api/client";
import { DropdownMenu, DropdownMenuCheckboxItem, DropdownMenuContent, DropdownMenuTrigger } from "@/components/ui/dropdown-menu";
import { Input } from "@/components/ui/input";
import { findCategory } from "./categories";
import { Field } from "./inspectorParts";
import { useLibraryActions } from "./queries";

/**
 * Categories of a photo or an album: its chips, a menu to check existing categories, and "new" to create one and file
 * the item under it at once. The text field is beside the menu, not in it (a menu takes the keys for its own navigation).
 */
export function CategoryField(props: {
  /** Categories of the item. */
  selected: Category[];
  /** Every category. */
  all: Category[];
  /** Saves the item's categories (through the inspector's saver). */
  onChange: (ids: number[]) => void;
}) {
  const lib = useLibraryActions();
  const [adding, setAdding] = createSignal(false);
  const [draft, setDraft] = createSignal("");
  const ids = () => props.selected.map((c) => c.id);
  const toggle = (id: number, on: boolean) => props.onChange(on ? [...ids(), id] : ids().filter((x) => x !== id));
  const create = async () => {
    const title = draft().trim();
    setDraft("");
    setAdding(false);
    if (!title) return;
    const id = findCategory(props.all, title)?.id ?? (await lib.createCategory(title)).id;
    if (!ids().includes(id)) props.onChange([...ids(), id]);
  };
  return (
    <Field label="Categories" top>
      <div class="flex flex-wrap items-center gap-1">
        <For each={props.selected} fallback={<span class="text-xs text-muted-foreground">— none —</span>} keyed={(c) => c.id}>
          {(c) => <span class="rounded-full bg-accent px-2 py-0.5 text-xs">{c().title}</span>}
        </For>
        <Show when={props.all.length > 0}>
          <DropdownMenu>
            <DropdownMenuTrigger class="text-xs text-primary hover:underline">edit</DropdownMenuTrigger>
            <DropdownMenuContent class="max-h-64 overflow-y-auto">
              <For each={props.all} keyed={(c) => c.id}>
                {(c) => (
                  <DropdownMenuCheckboxItem checked={ids().includes(c().id)} onChange={(v) => toggle(c().id, v)}>
                    {c().title}
                  </DropdownMenuCheckboxItem>
                )}
              </For>
            </DropdownMenuContent>
          </DropdownMenu>
        </Show>
        <Show
          when={adding()}
          fallback={
            <button
              type="button"
              class="inline-flex items-center gap-0.5 text-xs text-primary hover:underline"
              onClick={() => setAdding(true)}
            >
              <Plus class="size-3" /> new
            </button>
          }
        >
          <Input
            class="h-7 w-40 text-xs"
            autofocus
            maxlength={255}
            placeholder="New category"
            aria-label="New category"
            value={draft()}
            onInput={(e) => setDraft(e.currentTarget.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter") void create();
              if (e.key === "Escape") {
                setDraft("");
                setAdding(false);
              }
            }}
            onBlur={() => void create()}
          />
        </Show>
      </div>
    </Field>
  );
}
