import { plural } from "@/lib/text";
/** Document of a text: a sequence of blocks. Mirror of the server (`server/api/src/blocks`), which validates and cleans everything. */

export type Align = "left" | "center" | "right";
export type ImageSize = "small" | "medium" | "large" | "full";
export type Side = "left" | "right";
export type ButtonStyle = "solid" | "outline";

export type Block =
  | { id: string; type: "heading"; level: 2 | 3 | 4; html: string }
  | { id: string; type: "paragraph"; html: string; align: Align }
  | { id: string; type: "image"; photo_id: number | null; caption: string; size: ImageSize; align: Align; link: string | null }
  | { id: string; type: "gallery"; photo_ids: number[]; columns: 2 | 3 | 4 }
  | { id: string; type: "quote"; html: string; cite: string }
  | { id: string; type: "list"; ordered: boolean; items: string[] }
  | { id: string; type: "button"; label: string; url: string; style: ButtonStyle; align: Align }
  | { id: string; type: "separator" }
  | { id: string; type: "media_text"; photo_id: number | null; side: Side; html: string }
  | { id: string; type: "markdown"; source: string };

export type BlockType = Block["type"];

type KeysOfUnion<T> = T extends unknown ? keyof T : never;
type FieldOf<T, K extends PropertyKey> = T extends Record<K, infer V> ? V : never;
/** Every field a block may have, typed; a field the block does not have reads as `undefined` (settings panel). */
export type BlockFields = { [K in KeysOfUnion<Block>]?: FieldOf<Block, K> };

export interface Doc {
  version: 1;
  blocks: Block[];
}

export const emptyDoc = (): Doc => ({ version: 1, blocks: [] });

/** Blocks offered in the palette. `markdown` is not there: it only exists for old texts. */
export const PALETTE: { type: Exclude<BlockType, "markdown">; label: string; hint: string }[] = [
  { type: "heading", label: "Heading", hint: "A subheading" },
  { type: "paragraph", label: "Paragraph", hint: "Some text" },
  { type: "image", label: "Image", hint: "A photo of the library" },
  { type: "gallery", label: "Gallery", hint: "Several photos in a grid" },
  { type: "media_text", label: "Image + text", hint: "A photo next to a text" },
  { type: "quote", label: "Quote", hint: "A highlighted sentence" },
  { type: "list", label: "List", hint: "Bulleted or numbered" },
  { type: "button", label: "Button", hint: "A clearly visible link" },
  { type: "separator", label: "Separator", hint: "A separator line" },
];

export const BLOCK_LABEL: Record<BlockType, string> = {
  heading: "Heading",
  paragraph: "Paragraph",
  image: "Image",
  gallery: "Gallery",
  media_text: "Image + text",
  quote: "Quote",
  list: "List",
  button: "Button",
  separator: "Separator",
  markdown: "Markdown (old content)",
};

let counter = 0;
/** Block id: letters, digits, `_` and `-` only (server rule). */
export function uid(): string {
  counter += 1;
  return `b${Date.now().toString(36)}${counter.toString(36)}${Math.random().toString(36).slice(2, 6)}`;
}

export function newBlock(type: BlockType, id: string = uid()): Block {
  switch (type) {
    case "heading":
      return { id, type, level: 2, html: "" };
    case "paragraph":
      return { id, type, html: "", align: "left" };
    case "image":
      return { id, type, photo_id: null, caption: "", size: "medium", align: "center", link: null };
    case "gallery":
      return { id, type, photo_ids: [], columns: 3 };
    case "quote":
      return { id, type, html: "", cite: "" };
    case "list":
      return { id, type, ordered: false, items: [""] };
    case "button":
      return { id, type, label: "Learn more", url: "", style: "solid", align: "left" };
    case "separator":
      return { id, type };
    case "media_text":
      return { id, type, photo_id: null, side: "left", html: "" };
    case "markdown":
      return { id, type, source: "" };
  }
}

const indexOf = (doc: Doc, id: string) => doc.blocks.findIndex((b) => b.id === id);
export const blockById = (doc: Doc, id: string | null): Block | undefined =>
  id === null ? undefined : doc.blocks.find((b) => b.id === id);

/** Inserts `block` before the block `beforeId` (`null`: at the end). An unknown `beforeId` places the block at the end. */
export function insertBlock(doc: Doc, block: Block, beforeId: string | null): Doc {
  const at = beforeId === null ? -1 : indexOf(doc, beforeId);
  const blocks = [...doc.blocks];
  blocks.splice(at < 0 ? blocks.length : at, 0, block);
  return { ...doc, blocks };
}

/** Inserts just after the block `afterId` (`null`: at the end). */
export function insertAfter(doc: Doc, block: Block, afterId: string | null): Doc {
  const at = afterId === null ? -1 : indexOf(doc, afterId);
  const blocks = [...doc.blocks];
  blocks.splice(at < 0 ? blocks.length : at + 1, 0, block);
  return { ...doc, blocks };
}

export function removeBlock(doc: Doc, id: string): Doc {
  return indexOf(doc, id) < 0 ? doc : { ...doc, blocks: doc.blocks.filter((b) => b.id !== id) };
}

/** Places the block `id` before `beforeId` (`null`: at the end). No effect if nothing changes. */
export function moveBlock(doc: Doc, id: string, beforeId: string | null): Doc {
  const from = indexOf(doc, id);
  if (from < 0 || beforeId === id) return doc;
  const blocks = [...doc.blocks];
  const [moved] = blocks.splice(from, 1);
  if (!moved) return doc;
  const to = beforeId === null ? -1 : blocks.findIndex((b) => b.id === beforeId);
  blocks.splice(to < 0 ? blocks.length : to, 0, moved);
  const same = blocks.every((b, i) => b.id === doc.blocks[i]?.id);
  return same ? doc : { ...doc, blocks };
}

/** Moves up (`-1`) or down (`+1`) one step. */
export function moveBy(doc: Doc, id: string, delta: -1 | 1): Doc {
  const from = indexOf(doc, id);
  const to = from + delta;
  if (from < 0 || to < 0 || to >= doc.blocks.length) return doc;
  const blocks = [...doc.blocks];
  const [a, b] = [blocks[from], blocks[to]];
  if (!a || !b) return doc;
  blocks[from] = b;
  blocks[to] = a;
  return { ...doc, blocks };
}

/** Copies the block just after itself, with a new id. */
export function duplicateBlock(doc: Doc, id: string, newId: string = uid()): Doc {
  const block = blockById(doc, id);
  if (!block) return doc;
  return insertAfter(doc, structuredClone<Block>({ ...block, id: newId }), id);
}

/** Changes the properties of a block (the type and the id do not change). */
export function updateBlock(doc: Doc, id: string, patch: Record<string, unknown>): Doc {
  const current = blockById(doc, id);
  if (!current) return doc;
  const next = { ...current, ...patch, id: current.id, type: current.type } as Block;
  const changed = Object.keys(patch).some((k) => JSON.stringify((current as Record<string, unknown>)[k]) !== JSON.stringify(patch[k]));
  if (!changed) return doc;
  return { ...doc, blocks: doc.blocks.map((b) => (b === current ? next : b)) };
}

/** Enter in a paragraph: cuts it in two at the cursor. Returns the document and the id of the new paragraph. */
export function splitParagraph(
  doc: Doc,
  id: string,
  before: string,
  after: string,
  newId: string = uid(),
): { doc: Doc; newId: string } | null {
  const block = blockById(doc, id);
  if (block?.type !== "paragraph") return null;
  const first = updateBlock(doc, id, { html: before });
  const second: Block = { id: newId, type: "paragraph", html: after, align: block.align };
  return { doc: insertAfter(first, second, id), newId };
}

/** Photos referenced by a block. */
export function photoIdsOf(b: Block): number[] {
  switch (b.type) {
    case "image":
    case "media_text":
      return b.photo_id === null ? [] : [b.photo_id];
    case "gallery":
      return b.photo_ids;
    default:
      return [];
  }
}

/** The visible text of a block (for the "Structure" list). */
export function summaryOf(b: Block): string {
  const strip = (html: string) =>
    html
      .replace(/<[^>]*>/g, " ")
      .replace(/&nbsp;/g, " ")
      .replace(/\s+/g, " ")
      .trim();
  switch (b.type) {
    case "heading":
    case "paragraph":
    case "quote":
    case "media_text":
      return strip(b.html);
    case "list":
      return strip(b.items.join(", "));
    case "button":
      return b.label;
    case "image":
      return b.caption;
    case "gallery":
      return b.photo_ids.length ? plural(b.photo_ids.length, "photo") : "";
    case "markdown":
      return b.source.replace(/\s+/g, " ").trim();
    case "separator":
      return "";
  }
}

/** Reads a document coming from the server; an unreadable document becomes an empty document rather than an error. */
export function parseDoc(value: unknown): Doc {
  if (value && typeof value === "object" && Array.isArray((value as { blocks?: unknown }).blocks)) {
    return { version: 1, blocks: (value as { blocks: Block[] }).blocks };
  }
  return emptyDoc();
}

// ---------------------------------------------------------------------------
// History (undo / redo)
// ---------------------------------------------------------------------------

export interface History {
  past: Doc[];
  present: Doc;
  future: Doc[];
  /** Keystroke grouping: a series of close changes with the same key makes a single step. */
  key: string | null;
  at: number;
}

const MAX_HISTORY = 100;
const COALESCE_MS = 1000;

export const createHistory = (doc: Doc): History => ({ past: [], present: doc, future: [], key: null, at: 0 });

/** Records a new state. Same object as before: nothing changes. */
export function record(h: History, doc: Doc, key: string | null = null, now: number = Date.now()): History {
  if (doc === h.present) return h;
  if (key !== null && key === h.key && now - h.at < COALESCE_MS) return { ...h, present: doc, future: [], at: now };
  return { past: [...h.past, h.present].slice(-MAX_HISTORY), present: doc, future: [], key, at: now };
}

export const canUndo = (h: History) => h.past.length > 0;
export const canRedo = (h: History) => h.future.length > 0;

export function undo(h: History): History {
  const previous = h.past[h.past.length - 1];
  if (!previous) return h;
  return { past: h.past.slice(0, -1), present: previous, future: [h.present, ...h.future], key: null, at: 0 };
}

export function redo(h: History): History {
  const [next, ...rest] = h.future;
  if (!next) return h;
  return { past: [...h.past, h.present], present: next, future: rest, key: null, at: 0 };
}
