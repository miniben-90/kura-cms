/**
 * Languages of the site (`docs/I18N.md`).
 * Pure logic, mirror of the server (`api/src/i18n.rs`).
 */

/** Languages offered in the interface; any other valid code already stored is shown too. */
export const COMMON_LANGUAGES = [
  "fr",
  "en",
  "es",
  "de",
  "it",
  "pt",
  "pt-BR",
  "nl",
  "ca",
  "pl",
  "sv",
  "da",
  "nb",
  "fi",
  "cs",
  "el",
  "tr",
  "ru",
  "uk",
  "ja",
  "ko",
  "zh-Hans",
  "zh-Hant",
  "ar",
  "he",
];

export const MAX_LANGUAGES = 20;

/** BCP 47 subset in canonical case, as on the server: `fr`, `en-GB`, `zh-Hant`, `zh-Hant-TW`, `es-419`. */
export function isValidLocale(code: string): boolean {
  return /^[a-z]{2,3}(-[A-Z][a-z]{3})?(-([A-Z]{2}|[0-9]{3}))?$/.test(code);
}

/** Effective enabled languages: the default one first, then the others, without duplicates nor invalid codes. */
export function effectiveLanguages(defaultLanguage: unknown, enabled: unknown): string[] {
  const def = typeof defaultLanguage === "string" && isValidLocale(defaultLanguage) ? defaultLanguage : "en";
  const out = [def];
  for (const c of Array.isArray(enabled) ? enabled : []) {
    if (typeof c === "string" && isValidLocale(c) && !out.includes(c) && out.length < MAX_LANGUAGES) out.push(c);
  }
  return out;
}

/** Name of a language in that language ("Français", "English"), otherwise the code. */
export function languageName(code: string): string {
  try {
    const name = new Intl.DisplayNames([code], { type: "language" }).of(code);
    return name ? name.charAt(0).toLocaleUpperCase(code) + name.slice(1) : code;
  } catch {
    return code;
  }
}

/** Language choices of a list: the common ones, plus any valid code already in use (`extra`). */
export function languageOptions(...extra: string[]): string[] {
  return [...new Set([...COMMON_LANGUAGES, ...extra.filter(isValidLocale)])];
}
