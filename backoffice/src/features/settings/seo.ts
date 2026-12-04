/** Per-language SEO texts of the site (`site.seo`, docs/SETTINGS.md). Pure logic, mirror of the server (`api/src/i18n.rs`). */

export type SeoField = "title" | "description" | "keywords";
export type SeoEntry = Partial<Record<SeoField, string>>;
export type SeoSetting = Record<string, SeoEntry>;

export const SEO_LIMITS: Record<SeoField, number> = { title: 120, description: 300, keywords: 300 };

/** Reads the `site.seo` setting leniently (anything else than an object of objects of strings is ignored). */
export function readSeo(value: unknown): SeoSetting {
  const out: SeoSetting = {};
  if (!value || typeof value !== "object" || Array.isArray(value)) return out;
  for (const [code, entry] of Object.entries(value as Record<string, unknown>)) {
    if (!entry || typeof entry !== "object") continue;
    const e: SeoEntry = {};
    for (const f of ["title", "description", "keywords"] as SeoField[]) {
      const v = (entry as Record<string, unknown>)[f];
      if (typeof v === "string" && v !== "") e[f] = v;
    }
    out[code] = e;
  }
  return out;
}

/**
 * Starting value of the SEO form: the stored `site.seo`, otherwise the old `site.title` / `site.description`
 * as the default language entry (saving the form moves them to `site.seo`).
 */
export function initialSeo(seo: unknown, defaultLanguage: string, legacyTitle: unknown, legacyDescription: unknown): SeoSetting {
  const stored = readSeo(seo);
  if (Object.keys(stored).length > 0) return stored;
  const entry: SeoEntry = {};
  if (typeof legacyTitle === "string" && legacyTitle.trim()) entry.title = legacyTitle;
  if (typeof legacyDescription === "string" && legacyDescription.trim()) entry.description = legacyDescription;
  return Object.keys(entry).length > 0 ? { [defaultLanguage]: entry } : {};
}

/** New `site.seo` value with one field changed; empty fields and languages are removed. */
export function setSeoField(seo: SeoSetting, code: string, field: SeoField, value: string): SeoSetting {
  const entry: SeoEntry = value === "" ? without(seo[code] ?? {}, field) : { ...seo[code], [field]: value };
  return Object.keys(entry).length === 0 ? without(seo, code) : { ...seo, [code]: entry };
}

/** Copy of `record` without `key`. */
function without<T extends Record<string, unknown>>(record: T, key: string): T {
  return Object.fromEntries(Object.entries(record).filter(([k]) => k !== key)) as T;
}

/** What the site shows for a field left empty in `code`: the default language value (server fallback). */
export function seoFallback(seo: SeoSetting, code: string, defaultLanguage: string, field: SeoField): string | undefined {
  return code === defaultLanguage ? undefined : seo[defaultLanguage]?.[field];
}
