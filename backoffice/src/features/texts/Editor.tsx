import { useNavigate, useParams } from "@solidjs/router";
import {
  ArrowLeft,
  Bold,
  CloudOff,
  Eye,
  Italic,
  LayoutList,
  Link2,
  Pencil,
  Redo2,
  SlidersHorizontal,
  Smartphone,
  Monitor,
  Strikethrough,
  Underline,
  Undo2,
  Eraser,
  X,
} from "@lucide/solid";
import { createEffect, createMemo, createSignal, For, onCleanup, Show, snapshot, untrack } from "solid-js";
import type { JSX } from "@solidjs/web";
import { ApiError } from "@/api/client";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Sheet, SheetContent } from "@/components/ui/sheet";
import { notify } from "@/components/ui/toast";
import { useAutosave } from "./autosave";
import { isSafeLink, type FromCanvas } from "./bridge";
import { Canvas, type CanvasHandle } from "./Canvas";
import {
  BLOCK_LABEL,
  PALETTE,
  blockById,
  canUndo,
  canRedo,
  createHistory,
  duplicateBlock,
  insertAfter,
  insertBlock,
  moveBlock,
  moveBy,
  newBlock,
  record,
  redo,
  removeBlock,
  splitParagraph,
  summaryOf,
  undo,
  updateBlock,
  type BlockType,
  type Doc,
} from "./doc";
import { BlockInspector } from "./Inspector";
import { Palette } from "./Palette";
import { PublishDialog } from "./PublishDialog";
import {
  canvasUrl,
  createDocQuery,
  createTextQuery,
  useInvalidateTexts,
  patchText,
  publishText,
  renderDoc,
  saveDoc,
  unpublishText,
  type TextItem,
} from "./queries";
import { publishLabel, textStatus } from "./status";
import { createMediaQuery, DESKTOP, WIDE } from "@/lib/media";
import { appHref } from "@/lib/path";

const TEXTUAL: BlockType[] = ["heading", "paragraph", "quote", "list", "media_text"];
const SAVE_DELAY = 1200;

export default function Editor() {
  const params = useParams();
  const id = createMemo(() => Number(params.id));
  const doc = createDocQuery(id);
  const text = createTextQuery(id);
  return (
    <Show when={Number.isFinite(id())} fallback={<p class="p-6 text-sm">Text not found.</p>}>
      <Show when={doc.isError || text.isError}>
        <p class="p-6 text-sm text-destructive">Could not load this text.</p>
      </Show>
      <Show when={doc.data} keyed={false}>
        {(d) => (
          <Show when={text.data} keyed={false}>
            {(t) => <EditorBody id={id()} text={t} initial={d().doc} serverUnpublished={d().unpublished_changes} />}
          </Show>
        )}
      </Show>
    </Show>
  );
}

function EditorBody(props: { id: number; text: () => TextItem; initial: Doc; serverUnpublished: boolean }) {
  const nav = useNavigate();
  const invalidateTexts = useInvalidateTexts();
  // Initial values (one-time reads, intentional). The document is copied (`snapshot`): the query data is a store
  // reconciled in place on refetch, and the undo history must keep plain, unchanging documents.
  const id = untrack(() => props.id);

  const [h, setH] = createSignal(createHistory(untrack(() => snapshot(props.initial))));
  const [selected, setSelected] = createSignal<string | null>(null);
  const [title, setTitle] = createSignal(untrack(() => props.text().title ?? ""));
  const [preview, setPreview] = createSignal(false);
  const [mobile, setMobile] = createSignal(false);
  const [ready, setReady] = createSignal(false);
  const [publishOpen, setPublishOpen] = createSignal(false);
  const [publishing, setPublishing] = createSignal(false);
  const [linkOpen, setLinkOpen] = createSignal(false);
  const [linkUrl, setLinkUrl] = createSignal("");
  const [changedSincePublish, setChanged] = createSignal(untrack(() => props.serverUnpublished));
  // ---- Small screens (`docs/TEXTS.md`, "Small screens"): the side columns become sheets on a tablet; a phone edits the text
  // of the blocks only (`limited`: no palette, structure, block settings nor block toolbar in the canvas).
  const wide = createMediaQuery(WIDE);
  const desktop = createMediaQuery(DESKTOP);
  const limited = () => !wide();
  const [blocksOpen, setBlocksOpen] = createSignal(false);
  const [settingsOpen, setSettingsOpen] = createSignal(false);
  const [hint, setHint] = createSignal(true);

  const current = () => h().present;
  let canvas: CanvasHandle | undefined;
  let seq = 0;
  let titleTimer: ReturnType<typeof setTimeout> | undefined;

  const status = () => textStatus(props.text());
  const unpublished = () => changedSincePublish() || !!props.text().unpublished_changes;

  // ---- Autosave ------------------------------------------------------------
  const autosave = useAutosave({
    current,
    save: (doc: Doc) => saveDoc(id, doc),
    delay: SAVE_DELAY,
    onSaved: () => invalidateTexts(id, { listsToo: false }),
    onError: (e) => notify(e instanceof ApiError ? e.message : "Could not save", "error"),
  });
  const saveState = autosave.state;
  const flush = autosave.flush;
  const markDirty = () => {
    setChanged(true);
    autosave.markDirty();
  };

  // ---- Canvas rendering --------------------------------------------------------------
  // The document to render is passed in: with Solid 2, `current()` read right after `setH` (same tick) still returns
  // the previous document, and the canvas would always be one change behind.
  const requestRender = (doc: Doc, focus?: { id: string; atStart: boolean }) => {
    seq += 1;
    const mine = seq;
    renderDoc(doc)
      .then((r) => {
        if (mine === seq && ready() && !preview()) canvas?.post({ t: "render", html: r.html, selectedId: selected(), focus });
      })
      .catch(() => notify("Preview unavailable", "error"));
  };

  const commit = (
    next: Doc,
    o: { key?: string; render?: boolean; select?: string | null; focus?: { id: string; atStart: boolean } } = {},
  ) => {
    const before = h();
    const after = record(before, next, o.key ?? null);
    if (after === before) return;
    setH(after);
    if (o.select !== undefined) setSelected(o.select);
    markDirty();
    if (o.render === false)
      seq += 1; // a pending render would overwrite the typing in progress
    else requestRender(after.present, o.focus);
  };

  const travel = (fn: typeof undo) => {
    const next = fn(h());
    if (next === h()) return;
    setH(next);
    if (selected() && !blockById(next.present, selected())) setSelected(null);
    markDirty();
    requestRender(next.present);
  };

  // ---- Block actions -----------------------------------------------------------
  const add = (type: BlockType, before?: string | null) => {
    const block = newBlock(type);
    const d = current();
    const next = before !== undefined ? insertBlock(d, block, before) : insertAfter(d, block, selected());
    commit(next, { select: block.id, focus: TEXTUAL.includes(type) ? { id: block.id, atStart: true } : undefined });
  };

  const onCanvas = (m: FromCanvas) => {
    const d = current();
    switch (m.t) {
      case "ready":
        setReady(true);
        requestRender(d);
        break;
      case "select":
        setSelected(m.id);
        break;
      case "field":
        commit(updateBlock(d, m.id, { [m.field]: m.value }), { key: `f:${m.id}:${m.field}`, render: false });
        break;
      case "split": {
        const r = splitParagraph(d, m.id, m.before, m.after);
        if (r) commit(r.doc, { select: r.newId, focus: { id: r.newId, atStart: true } });
        break;
      }
      case "remove-empty": {
        const at = d.blocks.findIndex((b) => b.id === m.id);
        const prev = d.blocks[at - 1];
        commit(removeBlock(d, m.id), {
          select: prev?.id ?? null,
          focus: prev && TEXTUAL.includes(prev.type) ? { id: prev.id, atStart: false } : undefined,
        });
        break;
      }
      case "action":
        if (m.action === "up") commit(moveBy(d, m.id, -1), { select: m.id });
        else if (m.action === "down") commit(moveBy(d, m.id, 1), { select: m.id });
        else if (m.action === "duplicate") {
          const next = duplicateBlock(d, m.id);
          const copy = next.blocks[d.blocks.findIndex((b) => b.id === m.id) + 1];
          commit(next, { select: copy?.id ?? m.id });
        } else commit(removeBlock(d, m.id), { select: null });
        break;
      case "drop":
        if (m.kind === "new") {
          if (PALETTE.some((p) => p.type === m.type)) add(m.type as BlockType, m.before);
        } else commit(moveBlock(d, m.id, m.before), { select: m.id });
        break;
      case "key":
        if (m.key === "undo") travel(undo);
        else if (m.key === "redo") travel(redo);
        else void flush();
        break;
    }
  };

  // Shortcuts when the focus is in the editor (outside input fields).
  const onKey = (e: KeyboardEvent) => {
    const t = e.target as HTMLElement | null;
    if (t && (t.tagName === "INPUT" || t.tagName === "TEXTAREA" || t.tagName === "SELECT" || t.isContentEditable)) return;
    if (!(e.ctrlKey || e.metaKey)) return;
    const k = e.key.toLowerCase();
    const action =
      k === "z" ? () => travel(e.shiftKey ? redo : undo) : k === "y" ? () => travel(redo) : k === "s" ? () => void flush() : null;
    if (!action) return;
    e.preventDefault();
    action();
  };
  const onBeforeUnload = (e: BeforeUnloadEvent) => {
    if (saveState() === "dirty" || saveState() === "saving" || saveState() === "error") e.preventDefault();
  };
  window.addEventListener("keydown", onKey);
  window.addEventListener("beforeunload", onBeforeUnload);
  onCleanup(() => {
    window.removeEventListener("keydown", onKey);
    window.removeEventListener("beforeunload", onBeforeUnload);
    clearTimeout(titleTimer);
  });

  // Selection from the "Structure" column: the canvas scrolls to the block.
  // Signals are read in the compute function (Solid 2: a read in the apply function is not tracked).
  createEffect(
    () => ({ id: selected(), live: ready() && !preview() }),
    ({ id, live }) => {
      if (live) canvas?.post({ t: "select", id });
    },
    { defer: true },
  );

  // The canvas learns the editing mode once loaded (again after a preview) and on rotation.
  createEffect(
    () => ({ limited: limited(), live: ready() && !preview() }),
    ({ limited, live }) => {
      if (live) canvas?.post({ t: "mode", limited });
    },
  );

  // ---- Title -----------------------------------------------------------------------------
  const onTitle = (v: string) => {
    setTitle(v);
    canvas?.post({ t: "title", value: v });
    clearTimeout(titleTimer);
    titleTimer = setTimeout(() => {
      void patchText(id, { title: v.trim() || null })
        .then(() => invalidateTexts(id))
        .catch((e: unknown) => notify(e instanceof ApiError ? e.message : "Title not saved", "error"));
    }, 700);
  };

  // ---- Publication --------------------------------------------------------------------------
  const publish = async (at: string | null) => {
    setPublishing(true);
    try {
      clearTimeout(titleTimer);
      await patchText(id, { title: title().trim() || null });
      if (!(await flush())) throw new ApiError(0, "save", "Could not save the draft");
      await publishText(id, at);
      setChanged(false);
      invalidateTexts(id);
      setPublishOpen(false);
      notify(at && Date.parse(at) > Date.now() ? "Publication scheduled" : "Text published");
    } catch (e) {
      notify(e instanceof ApiError ? e.message : "Could not publish", "error");
    } finally {
      setPublishing(false);
    }
  };
  const unpublish = async () => {
    try {
      await unpublishText(id);
      invalidateTexts(id);
      notify("Text removed from the site");
    } catch (e) {
      notify(e instanceof ApiError ? e.message : "Action failed", "error");
    }
  };

  const togglePreview = async () => {
    if (!preview()) {
      if (!(await flush())) {
        notify("Save before showing the preview", "error");
        return;
      }
      setReady(false);
      setPreview(true);
    } else {
      setReady(false);
      setPreview(false);
    }
  };

  const exec = (command: "bold" | "italic" | "underline" | "strikeThrough" | "removeFormat" | "unlink") =>
    canvas?.post({ t: "exec", command });
  const applyLink = () => {
    const url = linkUrl().trim();
    if (!isSafeLink(url)) return notify("Invalid address (http, https, mailto or /path)", "error");
    canvas?.post({ t: "exec", command: "createLink", value: url });
    setLinkOpen(false);
  };

  const sel = () => blockById(current(), selected());
  const pub = () => publishLabel(status(), unpublished());
  const saveLabel = () => ({ saved: "Saved", dirty: "Unsaved changes…", saving: "Saving…", error: "Save failed" })[saveState()];

  const FormatBtn = (p: { label: string; onClick: () => void; children: JSX.Element }) => (
    <Button
      variant="ghost"
      size="icon-sm"
      title={p.label}
      aria-label={p.label}
      disabled={preview()}
      onMouseDown={(e) => e.preventDefault()}
      onClick={p.onClick}
    >
      {p.children}
    </Button>
  );

  /** Palette and structure: a column on a desktop, a sheet on a tablet (`onDone` closes it once a block is added or chosen). */
  const BlocksPanel = (p: { onDone?: () => void }) => (
    <Show when={!preview()}>
      <h2 class="px-4 pt-3 text-xs font-medium uppercase tracking-wide text-muted-foreground">Add</h2>
      <Palette
        onAdd={(t) => {
          add(t);
          p.onDone?.();
        }}
      />
      <h2 class="px-4 pt-2 text-xs font-medium uppercase tracking-wide text-muted-foreground">Structure</h2>
      <ol class="p-2" data-testid="structure">
        <For each={current().blocks} fallback={<li class="px-2 py-1 text-xs text-muted-foreground">No blocks</li>}>
          {(b) => (
            <li>
              <button
                type="button"
                class={[
                  "flex w-full items-baseline gap-2 rounded px-2 py-1 text-left text-xs hover:bg-accent max-lg:py-2.5 max-lg:text-[13px]",
                  { "bg-accent": selected() === b.id },
                ]}
                onClick={() => {
                  setSelected(b.id);
                  p.onDone?.();
                }}
              >
                <span class="shrink-0 font-medium">{BLOCK_LABEL[b.type]}</span>
                <span class="truncate text-muted-foreground">{summaryOf(b)}</span>
              </button>
            </li>
          )}
        </For>
      </ol>
    </Show>
  );
  /** Settings of the selected block: a column on a desktop, a sheet on a tablet. */
  const SettingsPanel = () => (
    <Show when={!preview()}>
      <BlockInspector
        block={sel()}
        onChange={(patch) => {
          const id = selected();
          if (id) commit(updateBlock(current(), id, patch), { key: `p:${id}:${Object.keys(patch).join()}` });
        }}
        onDelete={() => {
          const id = selected();
          if (id) commit(removeBlock(current(), id), { select: null });
          setSettingsOpen(false);
        }}
      />
    </Show>
  );

  return (
    <div class="flex h-full min-h-0 flex-col">
      {/* Phone: back, title and actions on a first row, formatting and the save state on a second one. */}
      <header class="flex flex-wrap items-center gap-2 border-b border-border bg-panel px-3 py-2">
        <Button variant="ghost" size="icon-sm" aria-label="Back to the list" onClick={() => void flush().then(() => nav(appHref("/text")))}>
          <ArrowLeft />
        </Button>
        <Input
          class="w-64 max-w-full max-md:w-auto max-md:min-w-0 max-md:flex-1"
          placeholder="Text title"
          aria-label="Title"
          value={title()}
          onInput={(e) => onTitle(e.currentTarget.value)}
        />
        <div class="contents max-md:order-1 max-md:flex max-md:w-full max-md:items-center max-md:gap-1 max-md:overflow-x-auto">
          <span
            class="text-xs text-muted-foreground max-md:order-last max-md:ml-auto max-md:shrink-0"
            role="status"
            data-testid="save-state"
          >
            {saveLabel()}
          </span>
          <div class="mx-2 hidden h-5 w-px bg-border md:block" />
          <FormatBtn label="Bold" onClick={() => exec("bold")}>
            <Bold />
          </FormatBtn>
          <FormatBtn label="Italic" onClick={() => exec("italic")}>
            <Italic />
          </FormatBtn>
          <FormatBtn label="Underline" onClick={() => exec("underline")}>
            <Underline />
          </FormatBtn>
          <FormatBtn label="Strikethrough" onClick={() => exec("strikeThrough")}>
            <Strikethrough />
          </FormatBtn>
          <FormatBtn
            label="Link"
            onClick={() => {
              setLinkUrl("https://");
              setLinkOpen(true);
            }}
          >
            <Link2 />
          </FormatBtn>
          <FormatBtn label="Clear formatting" onClick={() => exec("removeFormat")}>
            <Eraser />
          </FormatBtn>
          <div class="mx-2 hidden h-5 w-px bg-border md:block" />
          <Button
            variant="ghost"
            size="icon-sm"
            title="Undo (Ctrl+Z)"
            aria-label="Undo"
            disabled={!canUndo(h()) || preview()}
            onClick={() => travel(undo)}
          >
            <Undo2 />
          </Button>
          <Button
            variant="ghost"
            size="icon-sm"
            title="Redo (Ctrl+Y)"
            aria-label="Redo"
            disabled={!canRedo(h()) || preview()}
            onClick={() => travel(redo)}
          >
            <Redo2 />
          </Button>
        </div>
        <div class="ml-auto flex items-center gap-2 max-md:ml-0 max-md:gap-1">
          <Show when={wide() && !desktop()}>
            <Button variant="outline" disabled={preview()} onClick={() => setBlocksOpen(true)}>
              <LayoutList /> Blocks
            </Button>
            <Button variant="outline" disabled={preview()} onClick={() => setSettingsOpen(true)}>
              <SlidersHorizontal /> Block settings
            </Button>
          </Show>
          <Show when={wide()}>
            <Button
              variant="ghost"
              size="icon-sm"
              title={mobile() ? "Desktop view" : "Mobile view"}
              aria-label="Toggle mobile / desktop"
              onClick={() => setMobile(!mobile())}
            >
              <Show when={mobile()} fallback={<Smartphone />}>
                <Monitor />
              </Show>
            </Button>
          </Show>
          <Button variant="outline" class="max-lg:px-2.5" title={preview() ? "Edit" : "Preview"} onClick={() => void togglePreview()}>
            <Show
              when={preview()}
              fallback={
                <>
                  <Eye /> <span class="max-lg:sr-only">Preview</span>
                </>
              }
            >
              <Pencil /> <span class="max-lg:sr-only">Edit</span>
            </Show>
          </Button>
          <Show when={status() !== "draft"}>
            <Button variant="outline" class="max-lg:px-2.5" title="Remove from the site" onClick={() => void unpublish()}>
              <CloudOff class="lg:hidden" /> <span class="max-lg:sr-only">Remove from the site</span>
            </Button>
          </Show>
          <Button disabled={pub().disabled} onClick={() => setPublishOpen(true)}>
            {pub().label}
          </Button>
        </div>
      </header>

      <Show when={limited() && hint() && !preview()}>
        <div
          class="flex items-center gap-2 border-b border-border bg-panel px-3 py-1.5 text-xs text-muted-foreground"
          data-testid="limited-hint"
        >
          <span>On a phone you edit the text of the blocks. Adding, moving or setting blocks needs a larger screen.</span>
          <button
            type="button"
            class="ml-auto flex size-8 shrink-0 items-center justify-center rounded-md hover:text-foreground"
            aria-label="Hide this hint"
            onClick={() => setHint(false)}
          >
            <X class="size-4" />
          </button>
        </div>
      </Show>

      <div class="flex min-h-0 flex-1">
        <Show when={desktop()}>
          <aside class="flex w-60 shrink-0 flex-col overflow-y-auto border-r border-border bg-panel" aria-label="Blocks">
            <BlocksPanel />
          </aside>
        </Show>

        <main class="flex min-w-0 flex-1 justify-center bg-background">
          <div class={["h-full transition-[width]", mobile() && wide() ? "w-[390px] border-x border-border" : "w-full"]}>
            <Canvas
              src={canvasUrl(id, !preview())}
              edit={!preview()}
              title={preview() ? "Text preview" : "Page being edited"}
              onMessage={(m) => (preview() ? undefined : onCanvas(m))}
              handle={(c) => (canvas = c)}
            />
          </div>
        </main>

        <Show when={desktop()}>
          <aside class="w-72 shrink-0 overflow-y-auto border-l border-border bg-panel" aria-label="Block settings">
            <SettingsPanel />
          </aside>
        </Show>
      </div>

      <Sheet open={blocksOpen() && wide() && !desktop() && !preview()} onOpenChange={setBlocksOpen}>
        <SheetContent side="left" title="Blocks">
          <BlocksPanel onDone={() => setBlocksOpen(false)} />
        </SheetContent>
      </Sheet>
      <Sheet open={settingsOpen() && wide() && !desktop() && !preview()} onOpenChange={setSettingsOpen}>
        <SheetContent side="right" title="Block settings">
          <div aria-label="Block settings">
            <SettingsPanel />
          </div>
        </SheetContent>
      </Sheet>

      <PublishDialog
        open={publishOpen()}
        onOpenChange={setPublishOpen}
        current={props.text().published_at}
        busy={publishing()}
        alreadyPublished={status() !== "draft" && unpublished()}
        onPublish={(at) => void publish(at)}
      />

      <Dialog open={linkOpen()} onOpenChange={setLinkOpen}>
        <DialogContent class="max-w-md">
          <DialogHeader>
            <DialogTitle>Add a link</DialogTitle>
          </DialogHeader>
          <div class="p-4">
            <Input
              aria-label="Link address"
              value={linkUrl()}
              onInput={(e) => setLinkUrl(e.currentTarget.value)}
              onKeyDown={(e) => e.key === "Enter" && applyLink()}
            />
            <p class="mt-2 text-xs text-muted-foreground">First select the text to turn into a link in the page.</p>
          </div>
          <DialogFooter>
            <Button variant="secondary" onClick={() => exec("unlink")}>
              Remove the link
            </Button>
            <Button onClick={applyLink}>Add</Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </div>
  );
}
