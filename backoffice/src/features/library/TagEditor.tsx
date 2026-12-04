import { X } from "@lucide/solid";
import { createSignal, For, createUniqueId } from "solid-js";

/** Normalizes a tag entry: collapsed spaces; empty if nothing usable. */
export function cleanTag(raw: string): string {
  return raw.split(/\s+/).filter(Boolean).join(" ").slice(0, 60);
}

/** Adds `raw` to `tags` without duplicates (case ignored); returns the same list if nothing changes. */
export function addTag(tags: string[], raw: string): string[] {
  const tag = cleanTag(raw);
  if (!tag || tags.some((t) => t.toLowerCase() === tag.toLowerCase())) return tags;
  return [...tags, tag];
}

export function TagEditor(props: { tags: string[]; suggestions?: string[]; onChange: (tags: string[]) => void; label?: string }) {
  const [draft, setDraft] = createSignal("");
  const listId = createUniqueId();
  const commit = () => {
    const next = addTag(props.tags, draft());
    setDraft("");
    if (next !== props.tags) props.onChange(next);
  };
  return (
    <div class="flex flex-wrap items-center gap-1 rounded-md border border-border bg-background p-1 focus-within:border-ring">
      <For each={props.tags} keyed={(t) => t}>
        {(t) => (
          <span class="inline-flex items-center gap-1 rounded-full bg-accent px-2 py-0.5 text-xs">
            {t}
            <button
              class="text-muted-foreground hover:text-foreground"
              onClick={() => props.onChange(props.tags.filter((x) => x !== t()))}
              aria-label={`Remove the tag ${t()}`}
            >
              <X class="size-3" />
            </button>
          </span>
        )}
      </For>
      <input
        class="min-w-16 flex-1 bg-transparent px-1 py-0.5 text-[13px] placeholder:text-muted-foreground focus:outline-none"
        value={draft()}
        list={listId}
        placeholder={props.tags.length ? "" : "Add a tag…"}
        aria-label={props.label ?? "Add a tag"}
        onInput={(e) => setDraft(e.currentTarget.value)}
        onKeyDown={(e) => {
          if (e.key === "Enter" || e.key === ",") {
            e.preventDefault();
            commit();
          } else if (e.key === "Backspace" && !draft() && props.tags.length) {
            props.onChange(props.tags.slice(0, -1));
          }
        }}
        onBlur={commit}
      />
      <datalist id={listId}>
        <For each={(props.suggestions ?? []).filter((s) => !props.tags.some((t) => t.toLowerCase() === s.toLowerCase())).slice(0, 50)}>
          {(s) => <option value={s} />}
        </For>
      </datalist>
    </div>
  );
}
