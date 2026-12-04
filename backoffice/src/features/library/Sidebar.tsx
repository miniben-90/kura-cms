import { Bookmark, Camera, ChevronRight, CircleMinus, Clock, EyeOff, Heart, Images, Layers, Plus, Star, Tags, Trash2 } from "@lucide/solid";
import { createMemo, createSignal, For, Show, untrack } from "solid-js";
import type { AlbumNode, ArchiveYear, Category, Visibility } from "@/api/client";
import { Tip } from "@/components/ui/tooltip";
import { monthName } from "@/lib/dates";
import { cn, aria } from "@/lib/utils";
import { libraryDnd } from "./dnd";
import { sameView, viewPath, type LibraryView } from "./model";
import type { JSX } from "@solidjs/web";
import { appHref } from "@/lib/path";
import { ancestorsOf, descendantIds } from "./albumTree";
import { Heading, Row, type DropMark } from "./SidebarRow";

const VIS_LABEL: Record<Visibility, string> = { public: "Public", unlisted: "Unlisted", private: "Private" };

/** Expanded entries of the tree (`a:<id>` for an album or set), kept while the application runs. */
const [expanded, setExpanded] = createSignal<Set<string>>(new Set());

/** Expands a set in the tree (after putting an album in it, to show the result). */
export function expandSet(id: number) {
  setExpanded((s) => new Set(s).add(`a:${id}`));
}

export function Sidebar(props: {
  view: LibraryView;
  tree: AlbumNode[];
  archive: ArchiveYear[];
  /** Items in the trash. */
  trashCount?: number;
  /** Every category, with what it holds (`usage`). */
  categories: Category[];
  onCreate: () => void;
  /** A category typed in the column: created (or found), then shown. */
  onCreateCategory: (title: string) => void;
  /** Files dropped from the desktop on an album of the column. */
  onFilesDrop?: (albumId: number, title: string, files: File[], folders: number) => void;
}) {
  const [fileOver, setFileOver] = createSignal<number | null>(null);
  const [open, setOpen] = createSignal<Record<string, boolean>>({
    date: true,
    collections: true,
    categories: true,
    "g:public": true,
    "g:unlisted": true,
    "g:private": true,
  });
  const isOpen = (key: string) => open()[key] ?? false;
  const toggle = (key: string) => setOpen((o) => ({ ...o, [key]: !isOpen(key) }));
  const toggleNode = (key: string) =>
    setExpanded((s) => {
      const next = new Set(s);
      if (!next.delete(key)) next.add(key);
      return next;
    });

  // The ancestors of the shown album are always expanded.
  const forced = createMemo(() => {
    const v = props.view;
    if (v.kind === "album") return new Set((ancestorsOf(props.tree, v.id) ?? []).map((i) => `a:${i}`));
    if (v.kind === "date") return new Set([`y:${v.year}`]);
    return new Set<string>();
  });
  const isExpanded = (key: string) => expanded().has(key) || forced().has(key);
  const groups = createMemo(() =>
    (["public", "unlisted", "private"] as Visibility[]).map((v) => ({
      visibility: v,
      nodes: props.tree.filter((n) => n.visibility === v),
    })),
  );

  const [newCategory, setNewCategory] = createSignal<string | null>(null);
  const submitCategory = () => {
    const title = newCategory()?.trim();
    setNewCategory(null);
    if (title) props.onCreateCategory(title);
  };

  const restoreOver = () => {
    const t = libraryDnd.state()?.target;
    return t?.kind === "restore" && t.albumId === null;
  };
  const simple = (kind: LibraryView["kind"], href: string, icon: JSX.Element, label: string) => (
    <Row
      href={href}
      active={props.view.kind === kind}
      icon={icon}
      label={label}
      restoreDrop={kind === "all"}
      drop={kind === "all" && restoreOver() ? "inside" : null}
    />
  );

  const trashOver = () => libraryDnd.state()?.target?.kind === "trash";

  const dropFor = (id: number): DropMark => {
    const t = libraryDnd.state()?.target;
    if (!t || t.kind === "photo-slot" || t.kind === "trash") return null;
    if (t.kind === "restore") return t.albumId === id ? "inside" : null;
    if (t.layout !== "row") return null;
    if (t.kind === "album-move" && t.rowId === id) return t.pos;
    if (t.kind === "album-add" && t.albumId === id) return "inside";
    return null;
  };
  const beingDragged = (id: number) => {
    const p = libraryDnd.state()?.payload;
    return p?.kind === "album" && p.id === id;
  };

  const renderNode = (n: AlbumNode, depth: number, siblings: () => AlbumNode[], parentId: number | null): JSX.Element => {
    // Accessors: a node keeps its identity when the tree is refetched (store reconciled by id), its children change.
    const key = () => `a:${n.id}`;
    const hasChildren = () => n.children.length > 0;
    const active = () => props.view.kind === "album" && props.view.id === n.id;
    const next = () => siblings()[siblings().indexOf(n) + 1]?.id ?? null;
    return (
      <>
        <Row
          href={viewPath({ kind: "album", id: n.id })}
          active={active()}
          icon={n.album_type === "set" ? <Layers /> : <Images />}
          label={n.title || "Untitled"}
          depth={depth}
          open={isExpanded(key())}
          onToggle={hasChildren() ? () => toggleNode(key()) : undefined}
          dnd={{
            id: n.id,
            type: n.album_type === "set" ? "set" : "standard",
            parentId,
            nextSibling: next(),
            group: n.visibility,
            payload: () => ({
              kind: "album",
              id: n.id,
              label: n.title || "Untitled",
              visibility: n.visibility,
              descendants: descendantIds(n),
            }),
          }}
          drop={dropFor(n.id)}
          dimmed={beingDragged(n.id)}
          fileOver={fileOver() === n.id}
          onFileOver={(over) => setFileOver(over ? n.id : fileOver() === n.id ? null : fileOver())}
          onFiles={(files, folders) => props.onFilesDrop?.(n.id, n.title || "Untitled", files, folders)}
        />
        <Show when={hasChildren() && isExpanded(key())}>
          {/* Keyed by id on a store reconciled by id: a row keeps the same node proxy for its whole life, read once
              (`untrack`; `renderNode` reads its fields reactively). */}
          <For each={n.children} keyed={(c) => c.id}>
            {(c) =>
              renderNode(
                untrack(c),
                depth + 1,
                () => n.children,
                untrack(() => n.id),
              )
            }
          </For>
        </Show>
      </>
    );
  };

  return (
    <aside class="flex h-full min-h-0 flex-col" aria-label="Library">
      <nav class="min-h-0 flex-1 overflow-y-auto px-2 pb-3 pt-3" data-autoscroll="">
        {simple("all", "/library", <Camera />, "Content")}
        {simple("last-import", viewPath({ kind: "last-import" }), <Clock />, "Latest import")}
        {simple("favorites", viewPath({ kind: "favorites" }), <Heart />, "Favorites")}
        {simple("featured", viewPath({ kind: "featured" }), <Star />, "Featured")}
        {simple("unlisted", viewPath({ kind: "unlisted" }), <EyeOff />, "Unlisted")}
        {simple("private", viewPath({ kind: "private" }), <CircleMinus />, "Private")}
        <Row
          href={viewPath({ kind: "tags" })}
          active={props.view.kind === "tags" || props.view.kind === "tag"}
          icon={<Tags />}
          label="Tags"
        />

        <Show when={props.archive.length > 0}>
          <Heading label="Publication date" open={isOpen("date")} onToggle={() => toggle("date")} />
          <Show when={isOpen("date")}>
            <For each={props.archive} keyed={(y) => y.count + y.year}>
              {(y) => {
                const key = () => `y:${y().year}`;
                return (
                  <>
                    <Row
                      href={viewPath({ kind: "date", year: y().year })}
                      active={sameView(props.view, { kind: "date", year: y().year })}
                      icon={<span class="text-[10px] font-semibold">{String(y().year).slice(2)}</span>}
                      label={String(y().year)}
                      count={y().count}
                      open={isExpanded(key())}
                      onToggle={() => toggleNode(key())}
                    />
                    <Show when={isExpanded(key())}>
                      <For each={y().months} keyed={(m) => m.count + m.month}>
                        {(m) => (
                          <Row
                            href={viewPath({ kind: "date", year: y().year, month: m().month })}
                            active={sameView(props.view, { kind: "date", year: y().year, month: m().month })}
                            icon={<span class="text-[10px]">{String(m().month).padStart(2, "0")}</span>}
                            label={monthName(m().month)}
                            depth={2}
                            count={m().count}
                            muted
                          />
                        )}
                      </For>
                    </Show>
                  </>
                );
              }}
            </For>
          </Show>
        </Show>

        <Heading label="Collections" open={isOpen("collections")} onToggle={() => toggle("collections")} />
        <Show when={isOpen("collections")}>
          {simple("featured-albums", viewPath({ kind: "featured-albums" }), <Star />, "Featured albums")}
          <For each={groups()} keyed={(g) => g.visibility}>
            {(g) => (
              <>
                <div class="mt-1 flex items-center">
                  <button
                    class="flex h-6 w-4 shrink-0 items-center justify-center text-muted-foreground hover:text-foreground"
                    onClick={() => toggle(`g:${g().visibility}`)}
                    aria-expanded={aria(isOpen(`g:${g().visibility}`))}
                    aria-label={isOpen(`g:${g().visibility}`) ? "Collapse" : "Expand"}
                  >
                    <span class={cn("inline-flex transition-transform", isOpen(`g:${g().visibility}`) && "rotate-90")}>
                      <ChevronRight class="size-3" />
                    </span>
                  </button>
                  <a
                    href={appHref(viewPath({ kind: "group", visibility: g().visibility }))}
                    draggable="false"
                    class={cn(
                      "flex min-w-0 flex-1 items-center gap-2 rounded-md px-2 py-1 text-[12px] transition-colors hover:bg-accent/50",
                      props.view.kind === "group" && props.view.visibility === g().visibility
                        ? "font-semibold text-foreground"
                        : "text-muted-foreground hover:text-foreground",
                    )}
                    aria-current={props.view.kind === "group" && props.view.visibility === g().visibility ? "page" : undefined}
                  >
                    {VIS_LABEL[g().visibility]}
                    <span class="ml-auto text-[11px] font-normal">{g().nodes.length}</span>
                  </a>
                </div>
                <Show when={isOpen(`g:${g().visibility}`)}>
                  <For each={g().nodes} keyed={(n) => n.id}>
                    {(n) => renderNode(untrack(n), 1, () => g().nodes, null)}
                  </For>
                </Show>
              </>
            )}
          </For>
          <Show when={props.tree.length === 0}>
            <p class="px-3 py-2 text-xs text-muted-foreground">No collections. Create an album with the + button.</p>
          </Show>
        </Show>

        <Heading label="Categories" open={isOpen("categories")} onToggle={() => toggle("categories")} />
        <Show when={isOpen("categories")}>
          <For each={props.categories} keyed={(c) => c.id}>
            {(c) => (
              <Row
                href={viewPath({ kind: "category", slug: c().slug })}
                active={props.view.kind === "category" && props.view.slug === c().slug}
                icon={<Bookmark />}
                label={c().title}
                count={c().usage?.photos}
              />
            )}
          </For>
          <Show
            when={newCategory() !== null}
            fallback={
              <button
                type="button"
                class="flex w-full items-center gap-2 rounded-md px-2 py-1 text-[12px] text-muted-foreground transition-colors hover:bg-accent/50 hover:text-foreground"
                onClick={() => setNewCategory("")}
              >
                <Plus class="size-4" /> New category…
              </button>
            }
          >
            <input
              class="mx-1 my-0.5 h-7 w-[calc(100%-0.5rem)] rounded-md border border-border bg-background px-2 text-[12px] outline-none focus-visible:ring-2 focus-visible:ring-ring"
              autofocus
              maxlength={255}
              placeholder="Name of the category"
              aria-label="New category"
              value={newCategory() ?? ""}
              onInput={(e) => setNewCategory(e.currentTarget.value)}
              onKeyDown={(e) => {
                if (e.key === "Enter") submitCategory();
                if (e.key === "Escape") setNewCategory(null);
              }}
              onBlur={submitCategory}
            />
          </Show>
        </Show>
      </nav>
      <div class="flex shrink-0 items-center gap-2 border-t border-border px-2 py-2">
        <Tip label="New collection" placement="top">
          <button
            class="flex size-9 items-center justify-center rounded-md border border-border bg-background hover:bg-accent"
            onClick={props.onCreate}
            aria-label="New collection"
          >
            <Plus class="size-5" />
          </button>
        </Tip>
        <a
          href={appHref(viewPath({ kind: "trash" }))}
          draggable="false"
          data-trash-drop=""
          aria-label="Trash"
          aria-current={props.view.kind === "trash" ? "page" : undefined}
          class={cn(
            "flex min-w-0 flex-1 items-center gap-2 rounded-md px-2 py-2 text-[13px] transition-colors hover:bg-accent/50",
            props.view.kind === "trash" ? "font-semibold text-foreground" : "text-foreground/80 hover:text-foreground",
            trashOver() && "bg-destructive/15 ring-2 ring-destructive/80",
          )}
        >
          <span class={cn("inline-flex", props.view.kind === "trash" ? "text-primary" : "text-muted-foreground")}>
            <Trash2 class="size-4" />
          </span>{" "}
          <span>Trash</span>
          <Show when={(props.trashCount ?? 0) > 0}>
            <span class="ml-auto text-[11px] font-normal text-muted-foreground" data-testid="trash-count">
              {props.trashCount}
            </span>
          </Show>
        </a>
      </div>
    </aside>
  );
}
