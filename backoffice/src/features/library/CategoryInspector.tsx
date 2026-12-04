import { ExternalLink, Trash2 } from "@lucide/solid";
import { createSignal, untrack } from "solid-js";
import type { Category } from "@/api/client";
import { Button } from "@/components/ui/button";
import { ConfirmDialog } from "@/components/ui/confirm-dialog";
import { Input } from "@/components/ui/input";
import { Field, SaveState, Section, useSaver } from "./inspectorParts";
import { usageText } from "./categories";
import { Translatable } from "./TranslationFields";
import { useLibraryActions } from "./queries";

/**
 * Inspector of the category shown (`/library/category/<slug>`) when no photo is selected: title, what it holds, public
 * page, deletion. Mounted once per category (its title field starts from that category's title).
 */
export function CategoryInspector(props: { category: Category; onDeleted: () => void }) {
  const lib = useLibraryActions();
  const { state, save } = useSaver();
  // Mounted once per category (`InspectorPanel`): the field starts from its title, read once.
  const [title, setTitle] = createSignal(untrack(() => props.category.title));
  const [confirm, setConfirm] = createSignal(false);
  const [busy, setBusy] = createSignal(false);
  const c = () => props.category;
  const rename = () => {
    const t = title().trim();
    if (!t) setTitle(c().title);
    else if (t !== c().title) void save(() => lib.renameCategory(c().id, t));
  };
  const remove = async () => {
    setBusy(true);
    try {
      await lib.deleteCategory(c().id);
      setConfirm(false);
      props.onDeleted();
    } finally {
      setBusy(false);
    }
  };
  const holds = () => usageText(c().usage);
  return (
    <>
      <div class="flex items-center border-b border-border px-4 py-2">
        <span class="text-[13px] font-medium">Category</span>
        <SaveState state={state()} />
      </div>
      <Section title="Category">
        {/* Title per language (`docs/I18N.md`, categories): the default language here, the others in their tab. */}
        <Translatable kind="categories" id={c().id} fields={[{ key: "title", label: "Title", base: c().title }]} save={save}>
          <Field label="Title" for="cat-ins-title">
            <Input
              id="cat-ins-title"
              maxlength={255}
              value={title()}
              onInput={(e) => setTitle(e.currentTarget.value)}
              onBlur={rename}
              onKeyDown={(e) => e.key === "Enter" && e.currentTarget.blur()}
            />
          </Field>
        </Translatable>
        <Field label="Content">
          <span class="text-[13px] text-foreground/80" data-testid="category-usage">
            {holds() ?? "Nothing filed under it yet"}
          </span>
        </Field>
        <Field label="Public page">
          <a
            href={`/categories/${encodeURIComponent(c().slug)}`}
            target="_blank"
            rel="noopener"
            draggable="false"
            onDragStart={(e) => e.preventDefault()}
            class="inline-flex min-w-0 items-center gap-1 truncate text-[13px] text-primary hover:underline"
          >
            /categories/{c().slug} <ExternalLink class="size-3 shrink-0" />
          </a>
        </Field>
        <p class="text-[11px] text-muted-foreground">
          Renaming keeps the address of the page. The site only lists the category while public content is filed under it.
        </p>
      </Section>
      <div class="px-4 py-3">
        <Button variant="outline" size="sm" class="text-destructive hover:text-destructive" onClick={() => setConfirm(true)}>
          <Trash2 class="size-3.5" /> Delete the category
        </Button>
      </div>
      <ConfirmDialog
        open={confirm()}
        onOpenChange={setConfirm}
        title={`Delete the category "${c().title}"?`}
        confirmLabel="Delete"
        busy={busy()}
        onConfirm={() => void remove()}
      >
        {holds() ? `It is removed from ${holds()}: they stay in the library and on the site. ` : ""}
        Its page on the site disappears. This cannot be undone.
      </ConfirmDialog>
    </>
  );
}
