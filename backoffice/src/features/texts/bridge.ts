/**
 * Messages between the editor (this application) and the canvas (the theme page in the iframe, `canvas.js`).
 * Only **same-origin** messages, sent by **the iframe window**, are taken into account.
 */

export const FIELDS = ["html", "caption", "cite", "items"] as const;
export type Field = (typeof FIELDS)[number];

export type FromCanvas =
  | { t: "ready" }
  | { t: "select"; id: string | null }
  | { t: "field"; id: string; field: Field; value: string | string[] }
  | { t: "split"; id: string; before: string; after: string }
  | { t: "remove-empty"; id: string }
  | { t: "action"; id: string; action: "up" | "down" | "duplicate" | "delete" }
  | { t: "drop"; kind: "new"; type: string; before: string | null }
  | { t: "drop"; kind: "move"; id: string; before: string | null }
  | { t: "key"; key: "undo" | "redo" | "save" };

export type ToCanvas =
  | { t: "render"; html: string; selectedId: string | null; focus?: { id: string; atStart: boolean } }
  | { t: "select"; id: string | null }
  | { t: "exec"; command: "bold" | "italic" | "underline" | "strikeThrough" | "removeFormat" | "createLink" | "unlink"; value?: string }
  | { t: "focus"; id: string; atStart: boolean }
  | { t: "title"; value: string }
  /** Limited editing (a phone): text only, no block toolbar nor drop (`docs/TEXTS.md`, "Small screens"). */
  | { t: "mode"; limited: boolean };

const isId = (v: unknown): v is string => typeof v === "string" && /^[A-Za-z0-9_-]{1,40}$/.test(v);
const isBefore = (v: unknown): v is string | null => v === null || isId(v);

/** Checks a received message: an unexpected shape is ignored (`null`). */
export function parseFromCanvas(data: unknown): FromCanvas | null {
  if (!data || typeof data !== "object" || (data as { kura?: unknown }).kura !== 1) return null;
  const m = data as Record<string, unknown>;
  switch (m.t) {
    case "ready":
      return { t: "ready" };
    case "select":
      return m.id === null || isId(m.id) ? { t: "select", id: m.id } : null;
    case "field": {
      if (!isId(m.id) || !(FIELDS as readonly unknown[]).includes(m.field)) return null;
      const field = m.field as Field;
      if (field === "items")
        return Array.isArray(m.value) && m.value.every((x) => typeof x === "string")
          ? { t: "field", id: m.id, field, value: m.value }
          : null;
      return typeof m.value === "string" ? { t: "field", id: m.id, field, value: m.value } : null;
    }
    case "split":
      return isId(m.id) && typeof m.before === "string" && typeof m.after === "string"
        ? { t: "split", id: m.id, before: m.before, after: m.after }
        : null;
    case "remove-empty":
      return isId(m.id) ? { t: "remove-empty", id: m.id } : null;
    case "action":
      return isId(m.id) && (m.action === "up" || m.action === "down" || m.action === "duplicate" || m.action === "delete")
        ? { t: "action", id: m.id, action: m.action }
        : null;
    case "drop":
      if (!isBefore(m.before)) return null;
      if (m.kind === "new") return typeof m.type === "string" ? { t: "drop", kind: "new", type: m.type, before: m.before } : null;
      if (m.kind === "move") return isId(m.id) ? { t: "drop", kind: "move", id: m.id, before: m.before } : null;
      return null;
    case "key":
      return m.key === "undo" || m.key === "redo" || m.key === "save" ? { t: "key", key: m.key } : null;
    default:
      return null;
  }
}

/** Does the message really come from the iframe window, on our origin? */
export function isTrusted(
  e: { origin: string; source: unknown },
  frame: Window | null | undefined,
  origin: string = window.location.origin,
): boolean {
  return !!frame && e.source === frame && e.origin === origin;
}

/** Address accepted for a link set by the toolbar: same rule as the server. */
export function isSafeLink(url: string): boolean {
  const u = url.trim();
  // Control characters are what this check rejects (they could hide a scheme): the range is intended.
  // eslint-disable-next-line no-control-regex
  if (!u || u.length > 2000 || /[\s\u0000-\u001f]/.test(u)) return false;
  return /^(https?:\/\/|mailto:)/i.test(u) || (u.startsWith("/") && !u.startsWith("//")) || u.startsWith("#");
}
