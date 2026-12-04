import { Images, Layers, Tag } from "@lucide/solid";
import { createEffect, createSignal, For, Show, untrack } from "solid-js";
import type { JSX } from "@solidjs/web";
import type { AlbumNode, Category, Visibility } from "@/api/client";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { Input, Label, Select, Textarea } from "@/components/ui/input";
import { cn, aria } from "@/lib/utils";
import { flattenSets } from "./albumTree";
import { addTag, TagEditor } from "./TagEditor";
import { VISIBILITIES } from "@/lib/options";

export type CollectionKind = "standard" | "set";

export interface NewCollection {
  title: string;
  description: string;
  summary: string;
  album_type: CollectionKind;
  visibility: Visibility;
  parent_id: number | null;
  tags: string[];
  /** Existing categories that are checked. */
  categoryIds: number[];
  /** Categories to create (entered in the dialog), then to link. */
  newCategories: string[];
}

/** Sets (albums grouping other albums), flattened for the parent choice. */
export function CollectionDialog(props: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  tree: AlbumNode[];
  categories: Category[];
  /** Tags already in use: offered in one click. */
  recentTags: string[];
  /** Visibility offered at first ("Import" setting). */
  defaultVisibility: Visibility;
  /** Set in which the collection is created (the open one), if any. */
  defaultParent?: number | null;
  busy?: boolean;
  error?: string | null;
  onSubmit: (c: NewCollection) => void;
}) {
  const [kind, setKind] = createSignal<CollectionKind>("standard");
  const [title, setTitle] = createSignal("");
  const [touched, setTouched] = createSignal(false);
  const [description, setDescription] = createSignal("");
  const [summary, setSummary] = createSignal("");
  // Initial value only: every opening resets the form to the current default (effect below).
  const [visibility, setVisibility] = createSignal<Visibility>(untrack(() => props.defaultVisibility));
  const [parent, setParent] = createSignal("");
  const [tags, setTags] = createSignal<string[]>([]);
  const [checked, setChecked] = createSignal<Set<number>>(new Set());
  const [newCategories, setNewCategories] = createSignal<string[]>([]);
  const [categoryDraft, setCategoryDraft] = createSignal("");
  const [more, setMore] = createSignal(false);
  const blank = () => title().trim().length === 0;

  // Blank form on every opening (closed → open). The defaults are read in the compute phase: the apply phase only
  // gets plain values (a prop backed by a query must not be read there, see docs/BACKOFFICE.md).
  createEffect(
    () => ({ open: props.open, visibility: props.defaultVisibility, parent: props.defaultParent ?? null }),
    (next, prev) => {
      if (!next.open || prev?.open) return;
      setKind("standard");
      setTitle("");
      setTouched(false);
      setDescription("");
      setSummary("");
      setVisibility(next.visibility);
      setParent(next.parent ? String(next.parent) : "");
      setTags([]);
      setChecked(new Set<number>());
      setNewCategories([]);
      setCategoryDraft("");
      setMore(false);
    },
  );

  const addCategory = () => {
    const t = categoryDraft().trim();
    setCategoryDraft("");
    if (!t || t.length > 100) return;
    const known = props.categories.find((c) => c.title.toLowerCase() === t.toLowerCase());
    if (known) return setChecked(new Set(checked()).add(known.id));
    if (!newCategories().some((c) => c.toLowerCase() === t.toLowerCase())) setNewCategories([...newCategories(), t]);
  };

  const submit = (e: Event) => {
    e.preventDefault();
    setTouched(true);
    if (blank()) return;
    props.onSubmit({
      title: title().trim(),
      description: description().trim(),
      summary: summary().trim(),
      album_type: kind(),
      visibility: visibility(),
      parent_id: parent() ? Number(parent()) : null,
      tags: tags(),
      categoryIds: [...checked()],
      newCategories: newCategories(),
    });
  };

  const choice = (value: CollectionKind, icon: JSX.Element, label: string, hint: string) => (
    <button
      type="button"
      role="radio"
      aria-checked={aria(kind() === value)}
      onClick={() => setKind(value)}
      class={cn(
        "flex flex-1 items-start gap-2 rounded-md border px-3 py-2 text-left transition-colors",
        kind() === value ? "border-primary bg-background" : "border-border bg-panel-2 hover:bg-accent",
      )}
    >
      <span class={cn("mt-0.5", kind() === value ? "text-primary" : "text-muted-foreground")}>{icon}</span>
      <span>
        <span class="block text-[13px] font-medium">{label}</span>
        <span class="block text-xs text-muted-foreground">{hint}</span>
      </span>
    </button>
  );

  return (
    <Dialog open={props.open} onOpenChange={props.onOpenChange}>
      <DialogContent class="max-w-xl">
        <form onSubmit={submit} novalidate>
          <DialogHeader>
            <DialogTitle>New collection</DialogTitle>
            <DialogDescription>An album groups photos; a set groups albums and other sets.</DialogDescription>
          </DialogHeader>
          <div class="max-h-[62vh] space-y-4 overflow-y-auto px-5 py-4">
            <div role="radiogroup" aria-label="Collection type" class="flex gap-2">
              {choice("standard", <Images class="size-4" />, "Album", "To group photos")}
              {choice("set", <Layers class="size-4" />, "Set", "To group albums and sets")}
            </div>
            <div class="grid grid-cols-[90px_1fr] items-start gap-x-3 gap-y-3">
              <Label for="col-title" class="pt-2">
                Title
              </Label>
              <div>
                <Input
                  id="col-title"
                  value={title()}
                  onInput={(e) => setTitle(e.currentTarget.value)}
                  onBlur={() => setTouched(true)}
                  placeholder="Enter a title"
                  autofocus
                  aria-invalid={aria(touched() && blank())}
                  aria-describedby="col-title-error"
                  class={cn(touched() && blank() && "border-destructive")}
                />
                <Show when={touched() && blank()}>
                  <p id="col-title-error" class="mt-1 text-xs text-destructive" role="alert">
                    This field cannot be empty.
                  </p>
                </Show>
              </div>
              <Label for="col-desc" class="pt-2">
                Description
              </Label>
              <Textarea
                id="col-desc"
                value={description()}
                onInput={(e) => setDescription(e.currentTarget.value)}
                placeholder="Enter a description"
                rows={2}
              />
            </div>
            <button
              type="button"
              class="text-[11px] font-medium uppercase tracking-wider text-muted-foreground hover:text-foreground"
              onClick={() => setMore(!more())}
              aria-expanded={aria(more())}
            >
              {more() ? "▾" : "▸"} More properties
            </button>
            <Show when={more()}>
              <div class="grid grid-cols-[90px_1fr] items-start gap-x-3 gap-y-3">
                <Label for="col-vis" class="pt-2">
                  Visibility
                </Label>
                <Select id="col-vis" value={visibility()} onChange={(e) => setVisibility(e.currentTarget.value as Visibility)}>
                  <For each={VISIBILITIES} keyed={(v) => v.value}>
                    {(v) => <option value={v().value}>{v().label}</option>}
                  </For>
                </Select>
                <Label for="col-parent" class="pt-2">
                  In the set
                </Label>
                <Select id="col-parent" value={parent()} onChange={(e) => setParent(e.currentTarget.value)}>
                  <option value="">None (at the root)</option>
                  <For each={flattenSets(props.tree)} keyed={(s) => s.id}>
                    {(s) => <option value={s().id}>{s().label}</option>}
                  </For>
                </Select>
                <Label for="col-summary" class="pt-2">
                  Summary
                </Label>
                <Input
                  id="col-summary"
                  value={summary()}
                  onInput={(e) => setSummary(e.currentTarget.value)}
                  placeholder="Short version of the description"
                />
                <Label class="pt-2">Tags</Label>
                <div>
                  <TagEditor tags={tags()} suggestions={props.recentTags} onChange={setTags} />
                  <Show when={props.recentTags.filter((t) => !tags().some((x) => x.toLowerCase() === t.toLowerCase())).length > 0}>
                    <p class="mt-2 text-[11px] uppercase tracking-wider text-muted-foreground">Recent tags: click to add</p>
                    <div class="mt-1 flex max-h-20 flex-wrap gap-x-3 gap-y-1 overflow-y-auto">
                      <For each={props.recentTags.filter((t) => !tags().some((x) => x.toLowerCase() === t.toLowerCase())).slice(0, 24)}>
                        {(t) => (
                          <button
                            type="button"
                            class="flex items-center gap-1 text-xs text-muted-foreground hover:text-foreground"
                            onClick={() => setTags(addTag(tags(), t))}
                          >
                            <Tag class="size-3" /> {t}
                          </button>
                        )}
                      </For>
                    </div>
                  </Show>
                </div>
                <Label class="pt-2">Categories</Label>
                <div>
                  <div class="grid grid-cols-2 gap-x-4 gap-y-1.5">
                    <For each={props.categories} keyed={(c) => c.id}>
                      {(c) => (
                        <Checkbox
                          checked={checked().has(c().id)}
                          onChange={(v) =>
                            setChecked((s) => {
                              const n = new Set(s);
                              if (v) n.add(c().id);
                              else n.delete(c().id);
                              return n;
                            })
                          }
                        >
                          {c().title}
                        </Checkbox>
                      )}
                    </For>
                    <For each={newCategories()}>
                      {(c) => (
                        <Checkbox checked onChange={(v) => !v && setNewCategories(newCategories().filter((x) => x !== c))}>
                          {c} <span class="text-xs text-muted-foreground">(new)</span>
                        </Checkbox>
                      )}
                    </For>
                  </div>
                  <div class="mt-2 flex gap-2">
                    <Input
                      value={categoryDraft()}
                      onInput={(e) => setCategoryDraft(e.currentTarget.value)}
                      onKeyDown={(e) => {
                        if (e.key !== "Enter") return;
                        e.preventDefault();
                        addCategory();
                      }}
                      placeholder="New category"
                      aria-label="New category"
                    />
                    <Button type="button" variant="secondary" onClick={addCategory}>
                      Add
                    </Button>
                  </div>
                </div>
              </div>
            </Show>
            <Show when={props.error}>
              <p class="rounded-md border border-destructive/50 px-3 py-2 text-destructive" role="alert">
                {props.error}
              </p>
            </Show>
          </div>
          <DialogFooter>
            <Button variant="secondary" onClick={() => props.onOpenChange(false)}>
              Cancel
            </Button>
            <Button type="submit" disabled={blank() || props.busy}>
              {kind() === "set" ? "Create the set" : "Create the album"}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}
