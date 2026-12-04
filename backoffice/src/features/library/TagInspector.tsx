import { ExternalLink, Images, Trash2 } from "@lucide/solid";
import { createSignal, Show, untrack } from "solid-js";
import type { Tag } from "@/api/client";
import { Button } from "@/components/ui/button";
import { ConfirmDialog } from "@/components/ui/confirm-dialog";
import { Input } from "@/components/ui/input";
import { notify } from "@/components/ui/toast";
import { useAsyncAction } from "@/lib/action";
import { appHref } from "@/lib/path";
import { usageText } from "./categories";
import { Field, SaveState, Section, useSaver } from "./inspectorParts";
import { viewPath } from "./model";
import { useLibraryActions } from "./queries";
import { renameOutcome, TAG_MAX } from "./tags";

/**
 * Inspector of the tag chosen on the Tags screen: name (typing another tag's name merges the two), what carries it,
 * its photos, its public page, deletion. Mounted once per tag (the name field starts from that tag's name).
 */
export function TagInspector(props: { tag: Tag; all: Tag[]; onMerged: (into: Tag) => void }) {
  const lib = useLibraryActions();
  const { state, save } = useSaver();
  const { busy, run } = useAsyncAction();
  // Mounted once per tag (keyed by id): the field starts from its name, read once.
  const [name, setName] = createSignal(untrack(() => props.tag.name));
  const [mergeInto, setMergeInto] = createSignal<Tag | null>(null);
  const [confirmDelete, setConfirmDelete] = createSignal(false);
  const t = () => props.tag;
  const holds = () => usageText(t().usage);

  const commit = () => {
    const out = renameOutcome(props.all, t(), name());
    switch (out.kind) {
      case "unchanged":
        setName(t().name);
        break;
      case "invalid":
        notify(out.reason, "error");
        setName(t().name);
        break;
      case "rename":
        setName(out.name);
        void save(() => lib.renameTag(t().id, out.name));
        break;
      case "merge":
        setMergeInto(out.into);
        break;
    }
  };
  const cancelMerge = () => {
    setMergeInto(null);
    setName(t().name);
  };
  const merge = (into: Tag) =>
    void run(async () => {
      await lib.mergeTag(t().id, into.id);
      setMergeInto(null);
      props.onMerged(into);
    }, `"${t().name}" merged into "${into.name}"`);
  const remove = () =>
    void run(async () => {
      await lib.deleteTag(t().id);
      setConfirmDelete(false);
    }, `Tag "${t().name}" deleted`);

  return (
    <>
      <div class="flex items-center border-b border-border px-4 py-2">
        <span class="text-[13px] font-medium">Tag</span>
        <SaveState state={state()} />
      </div>
      <Section title="Tag">
        <Field label="Name" for="tag-ins-name">
          <Input
            id="tag-ins-name"
            maxlength={TAG_MAX}
            value={name()}
            onInput={(e) => setName(e.currentTarget.value)}
            onBlur={commit}
            onKeyDown={(e) => {
              if (e.key === "Enter") e.currentTarget.blur();
              if (e.key === "Escape") setName(t().name);
            }}
          />
        </Field>
        <Field label="Content">
          <span class="text-[13px] text-foreground/80" data-testid="tag-usage">
            {holds() ?? "Nothing carries it"}
          </span>
        </Field>
        <Field label="Photos">
          <a
            href={appHref(viewPath({ kind: "tag", name: t().name }))}
            draggable="false"
            onDragStart={(e) => e.preventDefault()}
            class="inline-flex items-center gap-1 text-[13px] text-primary hover:underline"
          >
            <Images class="size-3.5" /> Show its photos
          </a>
        </Field>
        <Field label="Public page">
          <a
            href={`/tags/${encodeURIComponent(t().name)}`}
            target="_blank"
            rel="noopener"
            draggable="false"
            onDragStart={(e) => e.preventDefault()}
            class="inline-flex min-w-0 items-center gap-1 truncate text-[13px] text-primary hover:underline"
          >
            /tags/{t().name} <ExternalLink class="size-3 shrink-0" />
          </a>
        </Field>
        <p class="text-[11px] text-muted-foreground">
          The name is the address of the tag's page: renaming changes it. Typing the name of another tag merges the two. The site only lists
          a tag while public content carries it.
        </p>
      </Section>
      <div class="px-4 py-3">
        <Button
          variant="outline"
          size="sm"
          class="text-destructive hover:text-destructive"
          disabled={busy()}
          onClick={() => setConfirmDelete(true)}
        >
          <Trash2 class="size-3.5" /> Delete the tag
        </Button>
      </div>
      <Show when={mergeInto()}>
        {(into) => (
          <ConfirmDialog
            open
            onOpenChange={(open) => !open && cancelMerge()}
            title={`Merge "${t().name}" into "${into().name}"?`}
            confirmLabel="Merge"
            busy={busy()}
            onConfirm={() => merge(into())}
          >
            The tag "{into().name}" already exists. {holds() ? `${holds()} tagged "${t().name}" get "${into().name}" instead, ` : ""}
            and "{t().name}" is deleted. This cannot be undone.
          </ConfirmDialog>
        )}
      </Show>
      <ConfirmDialog
        open={confirmDelete()}
        onOpenChange={setConfirmDelete}
        title={`Delete the tag "${t().name}"?`}
        confirmLabel="Delete"
        busy={busy()}
        onConfirm={remove}
      >
        {holds() ? `It is removed from ${holds()}: they stay in the library and on the site. ` : ""}
        Its page on the site disappears. This cannot be undone.
      </ConfirmDialog>
    </>
  );
}
