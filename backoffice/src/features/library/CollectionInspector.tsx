import { Copy, ExternalLink, Trash2, X } from "@lucide/solid";
import { createMemo, createSignal, For, Show, untrack } from "solid-js";
import { LoadingImage } from "@/components/ui/loading-image";
import { errorMessage, type AlbumDetail, type AlbumNode } from "@/api/client";
import { Button } from "@/components/ui/button";
import { Input, Select, Textarea } from "@/components/ui/input";
import { notify } from "@/components/ui/toast";
import { formatDay, fromLocalInput, toLocalInput } from "@/lib/dates";
import { cn } from "@/lib/utils";
import { ConfirmDialog } from "@/components/ui/confirm-dialog";
import { coverOrigin, publicCoverStatus } from "./cover";
import { CategoryField } from "./CategoryField";
import { CollectionPlace } from "./CollectionPlace";
import { Field, SaveState, Section, useSaver } from "./inspectorParts";
import { categoriesQuery, photoQuery, tagsQuery, useLibraryActions } from "./queries";
import { TagEditor } from "./TagEditor";
import { VISIBILITIES } from "@/lib/options";
import { plural } from "@/lib/text";
import { albumTitles } from "./albumTree";
import { Translatable } from "./TranslationFields";

function CoverThumb(props: { id: number; onRemove: () => void }) {
  const photo = photoQuery(() => props.id);
  return (
    <div class="group relative flex aspect-square items-center justify-center overflow-hidden bg-black">
      <Show when={photo.data}>{(p) => <LoadingImage src={p().urls.small} alt="" class="max-h-full max-w-full object-contain" />}</Show>
      <button
        class="absolute right-0.5 top-0.5 hidden rounded-full bg-black/70 p-0.5 text-white group-hover:block"
        onClick={props.onRemove}
        aria-label="Remove this cover"
      >
        <X class="size-3" />
      </button>
    </div>
  );
}

export const publicLink = (album: { slug?: string | null }) => (album.slug ? `${window.location.origin}/albums/${album.slug}` : null);

/** Properties of an album or a set: what the inspector shows when no photo is selected. */
export function CollectionInspector(props: { album: AlbumDetail; tree: AlbumNode[]; onDeleted: (album: AlbumDetail) => void }) {
  const lib = useLibraryActions();
  const { state, save } = useSaver();
  const categories = categoriesQuery();
  const tags = tagsQuery();
  const a = () => props.album;
  const isSet = () => a().album_type === "set";
  // Initial values of the form, read once: the component is created anew for each collection (keyed by its id in
  // `InspectorPanel`), and a reload of the same collection keeps what is being typed. No reset effect.
  const [title, setTitle] = createSignal(untrack(() => a().title ?? ""));
  const [description, setDescription] = createSignal(untrack(() => a().description ?? ""));
  const [summary, setSummary] = createSignal(untrack(() => a().summary ?? ""));
  const [published, setPublished] = createSignal(untrack(() => toLocalInput(a().published_at)));
  const [confirmDelete, setConfirmDelete] = createSignal(false);

  const patch = (body: Record<string, unknown>) => save(() => lib.patchAlbum(a().id, body));
  const link = () => publicLink(a());
  const copy = async () => {
    const url = link();
    if (!url) return;
    try {
      await navigator.clipboard.writeText(url);
      notify("Link copied");
    } catch {
      notify("Could not copy the link", "error");
    }
  };
  const remove = async () => {
    try {
      await lib.deleteAlbum(a().id);
      setConfirmDelete(false);
      props.onDeleted(a());
      notify(isSet() ? "Set moved to the trash" : "Album moved to the trash");
    } catch (e) {
      setConfirmDelete(false);
      notify(errorMessage(e), "error"); // e.g. the set still contains albums
    }
  };
  const covers = createMemo(() => a().cover_photo_ids);
  const titles = createMemo(() => albumTitles(props.tree));
  const publicStatus = () => publicCoverStatus(a().cover?.photo.id, a().public_cover_photo_id);
  const howTo = () =>
    isSet()
      ? 'To choose one: open one of its collections, select a photo and click "Set as cover of the set" in the inspector.'
      : 'To choose one: open the album, select a photo and click "Set as cover" in the inspector.';

  return (
    <>
      <div class="flex items-center border-b border-border px-4 py-2">
        <span class="text-[13px] font-medium">{isSet() ? "Set" : "Album"}</span>
        <SaveState state={state()} />
      </div>

      <Section title="Cover">
        {/* Effective cover (computed by the server, same rule as the site) and its origin. */}
        <Show
          when={a().cover}
          fallback={
            <p class="text-xs text-muted-foreground" data-testid="cover-origin">
              {isSet() ? "No photo in its collections: no cover." : "Empty album: no cover."}
            </p>
          }
        >
          {(c) => (
            <>
              <div class="flex items-center gap-2">
                <div class="relative flex size-16 shrink-0 items-center justify-center overflow-hidden rounded-sm bg-black">
                  <LoadingImage
                    src={c().photo.urls.small}
                    alt=""
                    class="max-h-full max-w-full object-contain"
                    draggable="false"
                    onDragStart={(e) => e.preventDefault()}
                  />
                </div>
                <div class="min-w-0 text-xs">
                  <p class="truncate text-foreground/90">{c().photo.title || "Untitled"}</p>
                  <p class="text-muted-foreground" data-testid="cover-origin">
                    {coverOrigin(c().source, c().album_id, (id) => titles().get(id) ?? "Untitled")}
                  </p>
                </div>
              </div>
              {/* The site never shows a private photo: warn when it will not show this cover. */}
              <Show when={publicStatus() === "none" || publicStatus() === "other"}>
                <div
                  class="mt-2 rounded-md border border-amber-500/40 bg-amber-500/10 p-2 text-xs text-amber-200"
                  role="status"
                  data-testid="cover-public-warning"
                >
                  {publicStatus() === "none"
                    ? "This photo is not visible to the public: the site will show no cover."
                    : "This photo is not visible to the public: the site will show another photo."}
                  <Show when={c().photo.visibility !== "public"}>
                    <Button
                      size="sm"
                      variant="secondary"
                      class="mt-1.5 w-full"
                      onClick={() => save(() => lib.patchPhoto(c().photo.id, { visibility: "public" }))}
                    >
                      Make the photo public
                    </Button>
                  </Show>
                </div>
              </Show>
            </>
          )}
        </Show>
        <Show when={covers().length > 0}>
          <p class="mt-3 mb-1 text-[11px] text-muted-foreground">Chosen (hover to remove):</p>
          <div class="grid grid-cols-3 gap-1.5">
            <For each={covers().slice(0, 6)}>
              {(id) => (
                <CoverThumb
                  id={id}
                  onRemove={() =>
                    save(() =>
                      lib.setCovers(
                        a().id,
                        covers().filter((c) => c !== id),
                      ),
                    )
                  }
                />
              )}
            </For>
          </div>
        </Show>
        <p class="mt-2 text-[11px] text-muted-foreground">{howTo()}</p>
      </Section>

      <Section title="Properties">
        <Field label="Id">
          <span class="text-[13px] text-foreground/80">{a().id}</span>
        </Field>
        <Field label="Content">
          <span class="text-[13px] text-foreground/80">
            {isSet() ? plural(a().child_count, "collection") : plural(a().photo_count, "photo")}
          </span>
        </Field>
        <Translatable
          kind="albums"
          id={a().id}
          save={save}
          fields={[
            { key: "title", label: "Title", base: a().title },
            { key: "description", label: "Description", base: a().description, rows: 4 },
            { key: "summary", label: "Summary", base: a().summary, rows: 3 },
          ]}
        >
          <Field label="Title" for="col-ins-title">
            <Input
              id="col-ins-title"
              value={title()}
              onInput={(e) => setTitle(e.currentTarget.value)}
              onBlur={() => title() !== (a().title ?? "") && title().trim() && patch({ title: title().trim() })}
              onKeyDown={(e) => e.key === "Enter" && e.currentTarget.blur()}
            />
          </Field>
          <Field label="Description" for="col-ins-desc" top>
            <Textarea
              id="col-ins-desc"
              rows={4}
              value={description()}
              onInput={(e) => setDescription(e.currentTarget.value)}
              onBlur={() => description() !== (a().description ?? "") && patch({ description: description().trim() || null })}
            />
          </Field>
          <Field label="Summary" for="col-ins-summary" top>
            <Textarea
              id="col-ins-summary"
              rows={3}
              value={summary()}
              onInput={(e) => setSummary(e.currentTarget.value)}
              onBlur={() => summary() !== (a().summary ?? "") && patch({ summary: summary().trim() || null })}
              placeholder="Short version of the description"
            />
          </Field>
        </Translatable>
        <CategoryField
          selected={a().categories}
          all={categories.data ?? []}
          onChange={(ids) => void save(() => lib.setAlbumCategories(a().id, ids))}
        />
        <Field label="Tags" top>
          <TagEditor
            tags={a().tags}
            suggestions={(tags.data ?? []).map((t) => t.name)}
            onChange={(next) => save(() => lib.setAlbumTags(a().id, next))}
          />
        </Field>
      </Section>

      <Section title="Place">
        <CollectionPlace id={a().id} tree={props.tree} save={save} />
      </Section>

      <Section title="Site">
        <Field label="Visibility" for="col-ins-vis">
          <Select id="col-ins-vis" value={a().visibility} onChange={(e) => patch({ visibility: e.currentTarget.value })}>
            <For each={VISIBILITIES} keyed={(v) => v.value}>
              {(v) => <option value={v().value}>{v().label}</option>}
            </For>
          </Select>
        </Field>
        <Field label="Featured">
          <label class="flex items-center gap-2 text-[13px]">
            <input
              type="checkbox"
              checked={a().featured}
              onChange={(e) => patch({ featured: e.currentTarget.checked })}
              class="size-4 accent-[var(--primary)]"
            />{" "}
            Show among the featured albums
          </label>
          <Show when={a().featured_at}>
            {(at) => (
              <span class="mt-1 block text-xs text-muted-foreground" data-testid="featured-since">
                Featured since {formatDay(at())}
              </span>
            )}
          </Show>
        </Field>
        <Field label="Link" top>
          <Show when={link()} fallback={<span class="text-xs text-muted-foreground">No address yet.</span>}>
            <div class="select-all break-all rounded-md border border-border bg-background px-2 py-1.5 text-xs text-muted-foreground">
              {link()}
            </div>
            <div class="mt-1 flex items-center gap-3 text-xs">
              <button class="flex items-center gap-1 text-primary hover:underline" onClick={copy}>
                <Copy class="size-3" /> copy
              </button>
              <a class="flex items-center gap-1 text-primary hover:underline" href={link() ?? undefined} target="_blank" rel="noopener">
                <ExternalLink class="size-3" /> view
              </a>
            </div>
            <Show when={a().visibility !== "public"}>
              <p class="mt-1 text-xs text-muted-foreground">This collection is not public: the link will not work for visitors.</p>
            </Show>
          </Show>
        </Field>
      </Section>

      <Section title="History">
        <Field label="Published" for="col-ins-published">
          <input
            id="col-ins-published"
            type="datetime-local"
            value={published()}
            onInput={(e) => setPublished(e.currentTarget.value)}
            // The field's own value: `published()` may not show the `input` of the same task yet (Solid 2 applies writes
            // on a microtask), and a `change` right after it would save nothing.
            onChange={(e) => {
              const v = e.currentTarget.value;
              if (toLocalInput(a().published_at) !== v) void patch({ published_at: fromLocalInput(v) });
            }}
            class="h-8 w-full rounded-md border border-border bg-background px-2 text-[13px] focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring"
          />
        </Field>
        <Field label="Created">
          <span class="text-[13px] text-foreground/80">{formatDay(a().created_at)}</span>
        </Field>
        <Field label="Modified">
          <span class="text-[13px] text-foreground/80">{formatDay(a().modified_at)}</span>
        </Field>
      </Section>

      <div class="px-4 py-3">
        <Button variant="outline" size="sm" class={cn("text-destructive hover:text-destructive")} onClick={() => setConfirmDelete(true)}>
          <Trash2 class="size-3.5" /> Delete the {isSet() ? "set" : "album"}
        </Button>
      </div>
      <ConfirmDialog
        open={confirmDelete()}
        onOpenChange={setConfirmDelete}
        title={`Delete "${a().title || "Untitled"}"?`}
        confirmLabel="Delete"
        onConfirm={remove}
      >
        {isSet()
          ? "The set is moved to the trash and disappears from the site. The albums it contains must first be moved or deleted."
          : "The album is moved to the trash and disappears from the site. The photos it contains are not deleted: they stay in the library."}
      </ConfirmDialog>
    </>
  );
}

/** Summary of a collection group (Public, Unlisted, Private): what the inspector shows when it is opened. */
export function GroupInspector(props: { label: string; albums: number; sets: number; latestUpload?: string | null }) {
  return (
    <>
      <Section title="Properties">
        <Field label="Albums">
          <span class="text-[13px] text-foreground/80">{props.albums}</span>
        </Field>
        <Field label="Sets">
          <span class="text-[13px] text-foreground/80">{props.sets}</span>
        </Field>
        <Field label="View">
          <span class="text-[13px] text-foreground/80">{props.label}</span>
        </Field>
      </Section>
      <Section title="Site">
        <Field label="Link" top>
          <a class="flex items-center gap-1 text-xs text-primary hover:underline" href="/albums" target="_blank" rel="noopener">
            <ExternalLink class="size-3" /> see the albums page
          </a>
        </Field>
      </Section>
      <Show when={props.latestUpload}>
        <Section title="History">
          <Field label="Latest import">
            <span class="text-[13px] text-foreground/80">{formatDay(props.latestUpload)}</span>
          </Field>
        </Section>
      </Show>
    </>
  );
}
