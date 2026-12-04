/**
 * Translations of photos and albums in the inspector (`docs/I18N.md`): the base fields hold the default language,
 * a translation overrides some of them in another enabled language. Pure logic, tested separately.
 */
import { createSignal } from "solid-js";

/** Translated fields, as sent to `PUT /photos|albums/{id}/translations/{locale}` (`null`: the base field applies). */
export type TranslationBody = Record<string, string | null>;

/**
 * Body of the translation to save from the form values: trimmed, empty fields sent as `null`.
 * `null` when every field is empty: there is nothing left to translate, the translation is deleted.
 */
export function translationBody(values: Record<string, string>): TranslationBody | null {
  const body = Object.fromEntries(Object.entries(values).map(([k, v]) => [k, v.trim() || null]));
  return Object.values(body).some((v) => v !== null) ? body : null;
}

/** Languages that hold at least one translated field among `keys`. */
export function translatedLocales(rows: readonly Record<string, unknown>[] | undefined, keys: readonly string[]): Set<string> {
  const out = new Set<string>();
  for (const row of rows ?? []) {
    if (typeof row.locale === "string" && keys.some((k) => typeof row[k] === "string" && row[k] !== "")) out.add(row.locale);
  }
  return out;
}

/** Same values (a blur without a change saves nothing). */
export function sameValues(a: Record<string, string>, b: Record<string, string>): boolean {
  return Object.keys({ ...a, ...b }).every((k) => (a[k] ?? "").trim() === (b[k] ?? "").trim());
}

// The language being edited is shared by the photo and album inspectors, and kept from one item to the next:
// translating a series means choosing the language once. `null`: the default language.
const [chosen, setChosen] = createSignal<string | null>(null);

/** Language edited in the inspectors: the chosen one while it is enabled, otherwise the default language. */
export function editedLanguage(languages: readonly string[], defaultLanguage: string): string {
  const c = chosen();
  return c !== null && languages.includes(c) ? c : defaultLanguage;
}

export function chooseLanguage(code: string, defaultLanguage: string) {
  setChosen(code === defaultLanguage ? null : code);
}
