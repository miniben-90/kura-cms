import { Copy, ExternalLink, Heart, ImagePlay, Star, X } from "@lucide/solid";
import { createMemo, createSignal, For, Show, untrack } from "solid-js";
import { LoadingImage } from "@/components/ui/loading-image";
import { type AlbumNode, type Photo } from "@/api/client";
import { Button } from "@/components/ui/button";
import { Input, Select, Textarea } from "@/components/ui/input";
import { notify } from "@/components/ui/toast";
import { formatBytes, formatDay } from "@/lib/dates";
import { LICENSES } from "@/lib/license";
import { cn, aria } from "@/lib/utils";
import { coverState, toggleCover } from "./cover";
import { viewPath } from "./model";
import { albumQuery, categoriesQuery, photoQuery, tagsQuery, useLibraryActions } from "./queries";
import { TagEditor } from "./TagEditor";
import { Translatable } from "./TranslationFields";
import { appHref } from "@/lib/path";
import { DOWNLOADS, VISIBILITIES } from "@/lib/options";
import { albumTitles } from "./albumTree";
import { CategoryField } from "./CategoryField";
import { Section, Field, useSaver, SaveState } from "./inspectorParts";
import type { CoverContext } from "./cover";

/**
 * "Cover of the set": a set has no photos of its own, its cover is chosen from one of its collections.
 * Same button as for the album (toggle); "default" if the set already uses this photo without an explicit choice.
 */
function SetCoverButton(props: {
  set: { id: number; title: string };
  photoId: number;
  save: (fn: () => Promise<unknown>) => Promise<void>;
}) {
  const lib = useLibraryActions();
  const detail = albumQuery(() => props.set.id);
  const covers = () => detail.data?.cover_photo_ids ?? [];
  const inherited = () => (detail.data?.cover && detail.data.cover.source !== "chosen" ? detail.data.cover.photo.id : null);
  const st = () => coverState(props.photoId, covers(), inherited());
  return (
    <Show when={detail.data}>
      <Button
        size="sm"
        class="mt-1 w-full"
        variant={st() === "cover" ? "default" : "secondary"}
        aria-pressed={aria(st() === "cover")}
        data-testid="set-cover-button"
        title={
          st() === "default" ? `Default cover of the set "${props.set.title}": none is chosen` : `Cover of the set "${props.set.title}"`
        }
        onClick={() => props.save(() => lib.setCovers(props.set.id, toggleCover(props.photoId, covers())))}
      >
        <ImagePlay class="size-3.5" />
        <span class="truncate">
          {st() === "cover" ? `Cover of the set "${props.set.title}"` : `Set as cover of the set "${props.set.title}"`}
        </span>
      </Button>
    </Show>
  );
}

export function SinglePhoto(props: { photo: Photo; tree: AlbumNode[]; cover?: CoverContext | null }) {
  const lib = useLibraryActions();
  const { state, save } = useSaver();
  const detail = photoQuery(() => props.photo.id);
  const categories = categoriesQuery();
  const tags = tagsQuery();
  const p = () => detail.data ?? props.photo;
  const titles = createMemo(() => albumTitles(props.tree));

  // Initial values, read once: the component is created anew for each photo (keyed by its id in `Inspector`), and a
  // reload of the same photo keeps what is being typed. No reset effect (it made readers see the old photo's values
  // for one flush: EFFECT_RELAY_TEAR).
  const [title, setTitle] = createSignal(untrack(() => props.photo.title ?? ""));
  const [caption, setCaption] = createSignal(untrack(() => props.photo.caption ?? ""));

  const patch = (body: Record<string, unknown>) => save(() => lib.patchPhoto(props.photo.id, body));
  const publicUrl = () => `${window.location.origin}/photos/${p().slug}`;
  const isPublic = () => p().visibility === "public";
  const detailTags = () => detail.data?.tags ?? [];
  const detailCategories = () => detail.data?.categories ?? [];
  const albumIds = () => detail.data?.album_ids ?? [];

  const copy = async () => {
    try {
      await navigator.clipboard.writeText(publicUrl());
      notify("Link copied");
    } catch {
      notify("Could not copy the link", "error");
    }
  };

  return (
    <>
      <div class="border-b border-border p-3">
        <div class="relative flex aspect-[16/10] items-center justify-center overflow-hidden rounded-sm bg-black">
          <LoadingImage src={p().urls.medium} alt={p().title || "Preview"} class="max-h-full max-w-full object-contain" />
        </div>
        <div class="mt-2 flex items-center gap-1">
          <Button
            size="sm"
            variant={p().favorite ? "default" : "secondary"}
            aria-pressed={aria(p().favorite)}
            onClick={() => patch({ favorite: !p().favorite })}
          >
            <span class={cn("inline-flex", p().favorite && "[&>svg]:fill-current")}>
              <Heart class="size-3.5" />
            </span>{" "}
            Favorite
          </Button>
          <Button
            size="sm"
            variant={p().featured ? "default" : "secondary"}
            aria-pressed={aria(p().featured)}
            onClick={() => patch({ featured: !p().featured })}
          >
            <span class={cn("inline-flex", p().featured && "[&>svg]:fill-current")}>
              <Star class="size-3.5" />
            </span>{" "}
            Featured
          </Button>
          <SaveState state={state()} />
        </div>
        <Show when={p().featured_at}>
          {(at) => (
            <p class="mt-1 text-xs text-muted-foreground" data-testid="featured-since">
              Featured since {formatDay(at())}
            </p>
          )}
        </Show>
        <Show when={props.cover}>
          {(c) => {
            const st = () => coverState(props.photo.id, c().covers, c().firstId);
            return (
              <div class="mt-2">
                <Button
                  size="sm"
                  class="w-full"
                  variant={st() === "cover" ? "default" : "secondary"}
                  aria-pressed={aria(st() === "cover")}
                  data-testid="cover-button"
                  onClick={() => save(() => lib.setCovers(c().albumId, toggleCover(props.photo.id, c().covers)))}
                >
                  <ImagePlay class="size-3.5" /> {st() === "cover" ? "Album cover" : "Set as cover"}
                </Button>
                <Show when={st() === "default"}>
                  <p class="mt-1 text-[11px] text-muted-foreground">Default cover: none is chosen, the first photo is used.</p>
                </Show>
                <Show when={st() === "cover"}>
                  <p class="mt-1 text-[11px] text-muted-foreground">Click again to remove it (the first photo becomes the cover again).</p>
                </Show>
                <For each={c().sets} keyed={(p) => p.id}>
                  {(set) => <SetCoverButton set={set()} photoId={props.photo.id} save={save} />}
                </For>
              </div>
            );
          }}
        </Show>
      </div>

      <Section title="Properties">
        <Field label="File">
          <span class="block truncate text-[13px] text-foreground/80" title={p().filename ?? ""}>
            {p().filename ?? "—"}
          </span>
        </Field>
        <Field label="Dimensions">
          <span class="text-[13px] text-foreground/80">
            {p().width && p().height ? `${p().width} × ${p().height}` : "—"} · {formatBytes(p().filesize)}
          </span>
        </Field>
        <Field label="Captured">
          <span class="text-[13px] text-foreground/80">{formatDay(p().captured_at)}</span>
        </Field>
        <Field label="Id">
          <span class="text-[13px] text-foreground/80">{p().id}</span>
        </Field>
        <Translatable
          kind="photos"
          id={props.photo.id}
          save={save}
          fields={[
            { key: "title", label: "Title", base: p().title },
            { key: "caption", label: "Caption", base: p().caption, rows: 4 },
          ]}
        >
          <Field label="Title" for="ins-title">
            <Input
              id="ins-title"
              value={title()}
              onInput={(e) => setTitle(e.currentTarget.value)}
              onBlur={() => title() !== (p().title ?? "") && patch({ title: title().trim() || null })}
              onKeyDown={(e) => e.key === "Enter" && e.currentTarget.blur()}
            />
          </Field>
          <Field label="Caption" for="ins-caption" top>
            <Textarea
              id="ins-caption"
              rows={4}
              value={caption()}
              onInput={(e) => setCaption(e.currentTarget.value)}
              onBlur={() => caption() !== (p().caption ?? "") && patch({ caption: caption().trim() || null })}
            />
          </Field>
        </Translatable>
        <CategoryField
          selected={detailCategories()}
          all={categories.data ?? []}
          onChange={(ids) => void save(() => lib.setCategories(p().id, ids))}
        />
        <Field label="Tags" top>
          <TagEditor
            tags={detailTags()}
            suggestions={(tags.data ?? []).map((t) => t.name)}
            onChange={(next) => save(() => lib.setTags(p().id, next))}
          />
        </Field>
        <Field label="Albums" top>
          <ul class="space-y-0.5">
            <For each={albumIds()} fallback={<li class="text-xs text-muted-foreground">— none —</li>}>
              {(id) => (
                <li class="flex items-center gap-1 text-[13px]">
                  <a href={appHref(viewPath({ kind: "album", id }))} class="min-w-0 flex-1 truncate text-foreground/80 hover:text-primary">
                    {titles().get(id) ?? `Album ${id}`}
                  </a>
                  <button
                    class="text-muted-foreground hover:text-destructive"
                    aria-label={`Remove from the album ${titles().get(id) ?? id}`}
                    onClick={() => save(() => lib.removeFromAlbum(id, [p().id]))}
                  >
                    <X class="size-3.5" />
                  </button>
                </li>
              )}
            </For>
          </ul>
        </Field>
      </Section>

      <Section title="Rights">
        <Field label="License" for="ins-license">
          <Select id="ins-license" value={p().license} onChange={(e) => patch({ license: e.currentTarget.value })}>
            <For each={LICENSES} keyed={(l) => l.value}>
              {(l) => <option value={l().value}>{l().label}</option>}
            </For>
          </Select>
        </Field>
      </Section>

      <Section title="Site">
        <Field label="Visibility" for="ins-vis">
          <Select id="ins-vis" value={p().visibility} onChange={(e) => patch({ visibility: e.currentTarget.value })}>
            <For each={VISIBILITIES} keyed={(v) => v.value}>
              {(v) => <option value={v().value}>{v().label}</option>}
            </For>
          </Select>
        </Field>
        <Field label="Download" for="ins-dl">
          <Select id="ins-dl" value={p().max_download} onChange={(e) => patch({ max_download: e.currentTarget.value })}>
            <For each={DOWNLOADS} keyed={(d) => d.value}>
              {(d) => <option value={d().value}>{d().label}</option>}
            </For>
          </Select>
        </Field>
        <Field label="Link" top>
          <Show when={p().slug} fallback={<span class="text-xs text-muted-foreground">No address yet.</span>}>
            <div class="rounded-md border border-border bg-background px-2 py-1.5 text-xs text-muted-foreground break-all select-all">
              {publicUrl()}
            </div>
            <div class="mt-1 flex items-center gap-3 text-xs">
              <button class="flex items-center gap-1 text-primary hover:underline" onClick={copy}>
                <Copy class="size-3" /> copy
              </button>
              <a class="flex items-center gap-1 text-primary hover:underline" href={publicUrl()} target="_blank" rel="noopener">
                <ExternalLink class="size-3" /> view
              </a>
            </div>
            <Show when={!isPublic()}>
              <p class="mt-1 text-xs text-muted-foreground">This photo is not public: the link will not work for visitors.</p>
            </Show>
          </Show>
        </Field>
      </Section>
    </>
  );
}
