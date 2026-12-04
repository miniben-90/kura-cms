import type { ThemeDetail } from "@/api/client";

/** A theme setting, as described by its `settings.schema.json`. */
export type ThemeField = NonNullable<ThemeDetail["schema"]["fields"]>[number];
const optionsOf = (f: ThemeField) => f.options ?? [];
export type ThemeValues = Record<string, unknown>;

/**
 * Why a theme cannot be removed from the administration, or `null` if it can: only installed themes (not those of the
 * server's folder), never the active one nor one that another theme inherits from (the server checks the same).
 */
export function removalBlock(
  theme: { name: string; origin: string; active: boolean },
  all: readonly { name: string; parent?: string | null }[],
): string | null {
  if (theme.origin !== "installed") return "This theme is in the server's themes folder: it can only be removed there.";
  if (theme.active) return "The active theme cannot be removed: activate another one first.";
  const children = all.filter((t) => t.parent === theme.name).map((t) => t.name);
  if (children.length > 0) return `Other themes inherit from it: ${children.join(", ")}.`;
  return null;
}

/** `1234567` → "1.2 MB" (sizes of a theme archive and its files). */
export function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${Math.round(bytes / 1024)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

/** Label of an option of a `select` setting, in the administration's language (the option itself when no catalog names it). */
export function optionLabel(field: ThemeField, option: string): string {
  const label = field.option_labels?.[option];
  return label?.trim() ? label : option;
}

const HEX_COLOR = /^#[0-9a-fA-F]{6}$/;

/** Stored value → text of an input (a value of another type, from an older schema, shows as empty). */
export function textValue(value: unknown): string {
  return typeof value === "string" || typeof value === "number" || typeof value === "boolean" ? String(value) : "";
}

/** Entered value → value of the right type (an empty numeric field stays empty: `fieldError` will report it). */
export function coerce(field: ThemeField, raw: string | boolean): unknown {
  if (field.type === "boolean") return Boolean(raw);
  if (field.type === "number") return raw === "" ? "" : Number(raw);
  return String(raw);
}

/** Check mirroring the server's (the server stays the authority): message, or `null` if the value is valid. */
export function fieldError(field: ThemeField, value: unknown): string | null {
  switch (field.type) {
    case "text":
      return typeof value === "string" && value.length <= 500 ? null : "Text of at most 500 characters.";
    case "color":
      return typeof value === "string" && HEX_COLOR.test(value) ? null : "Color in #rrggbb format.";
    case "boolean":
      return typeof value === "boolean" ? null : "True/false value expected.";
    case "select":
      return typeof value === "string" && optionsOf(field).includes(value) ? null : `Choose one of: ${optionsOf(field).join(", ")}.`;
    case "number": {
      if (typeof value !== "number" || !Number.isFinite(value)) return "Number expected.";
      if (field.min != null && value < field.min) return `At least ${field.min}.`;
      if (field.max != null && value > field.max) return `At most ${field.max}.`;
      return null;
    }
    default:
      return null;
  }
}

/** Errors of every field (key → message), empty if everything is valid. */
export function validateAll(fields: readonly ThemeField[], values: ThemeValues): Record<string, string> {
  const errors: Record<string, string> = {};
  for (const f of fields) {
    const e = fieldError(f, values[f.key]);
    if (e) errors[f.key] = e;
  }
  return errors;
}

const same = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b);

/**
 * Settings to save: only those that differ from the theme default. If the theme changes a default in a later
 * version, everything the user did not customize follows.
 */
export function payloadFor(fields: readonly ThemeField[], values: ThemeValues): ThemeValues {
  return Object.fromEntries(fields.filter((f) => !same(values[f.key], f.default)).map((f) => [f.key, values[f.key]]));
}

/** Same JSON value (key order included: payloads are built in a stable order). */
export const sameJson = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b);

/** Is there anything to save compared with the theme's current values? */
export function isDirty(fields: readonly ThemeField[], current: ThemeValues, edited: ThemeValues): boolean {
  return fields.some((f) => !same(current[f.key], edited[f.key]));
}

/**
 * Texts of the `translatable` fields in the other languages: `{"en": {"tagline": "…"}}` (the values hold the default
 * language; docs/I18N.md, "Theme settings").
 */
export type ThemeTranslations = Record<string, Record<string, string>>;

/** Stored translations (any JSON from the server) → only the texts, in a fresh object. */
export function readTranslations(raw: unknown): ThemeTranslations {
  const out: ThemeTranslations = {};
  if (!raw || typeof raw !== "object" || Array.isArray(raw)) return out;
  for (const [code, texts] of Object.entries(raw as Record<string, unknown>)) {
    if (!texts || typeof texts !== "object" || Array.isArray(texts)) continue;
    const kept = Object.entries(texts as Record<string, unknown>).filter((e): e is [string, string] => typeof e[1] === "string");
    if (kept.length > 0) out[code] = Object.fromEntries(kept);
  }
  return out;
}

/** The same translations with one text changed (an empty text removes it, and a language left without text). */
export function setTranslation(t: ThemeTranslations, code: string, key: string, text: string): ThemeTranslations {
  const others = Object.entries(t[code] ?? {}).filter(([k]) => k !== key);
  const texts = Object.fromEntries(text === "" ? others : [...others, [key, text]]);
  const rest = Object.fromEntries(Object.entries(t).filter(([c]) => c !== code));
  return Object.keys(texts).length > 0 ? { ...rest, [code]: texts } : rest;
}

/**
 * Translations to save: the enabled languages other than the default one, the translatable fields, non-blank texts
 * (the server keeps by itself those of a language no longer enabled).
 */
export function translationsPayload(
  fields: readonly ThemeField[],
  t: ThemeTranslations,
  languages: readonly string[],
  defaultLanguage: string,
): ThemeTranslations {
  const keys = new Set(fields.filter((f) => f.translatable).map((f) => f.key));
  const out: ThemeTranslations = {};
  for (const code of languages) {
    if (code === defaultLanguage) continue;
    // Sorted: two payloads compare as JSON whatever the order the texts were typed in.
    const texts = Object.entries(t[code] ?? {})
      .filter(([k, v]) => keys.has(k) && v.trim() !== "")
      .sort(([a], [b]) => a.localeCompare(b));
    if (texts.length > 0) out[code] = Object.fromEntries(texts);
  }
  return out;
}

/** Label of a redirect according to its origin. */
export function sourceLabel(source: string): string {
  return { manual: "Manual", slug_change: "Address change", import: "Imported from Koken" }[source] ?? source;
}

export const REDIRECT_STATUSES = [
  { value: 301, label: "301 · permanent" },
  { value: 302, label: "302 · temporary" },
  { value: 307, label: "307 · temporary (method)" },
  { value: 308, label: "308 · permanent (method)" },
];

/** Check of a redirect before sending (the server also checks loops and duplicates). */
export function redirectError(from: string, to: string): string | null {
  const f = from.trim();
  const t = to.trim();
  if (!f.startsWith("/")) return 'The old path must start with "/" (e.g. /old-page).';
  if (f.startsWith("//") || /\s/.test(f)) return "The old path is not valid.";
  if (!t) return "Enter the destination.";
  if (!(t.startsWith("/") || /^https?:\/\//i.test(t))) return "The destination is a path (/about) or a full address (https://…).";
  if (t.startsWith("//")) return "The destination is not valid.";
  if (f.replace(/\/+$/, "") === t.replace(/\/+$/, "")) return "The old path and the destination are identical.";
  return null;
}
