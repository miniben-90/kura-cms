/**
 * "Code and resources" of the public site (`site.code` setting, server: `api/src/site/code.rs`): analytics, fonts,
 * extra scripts and stylesheets added to every public page (never to the administration nor the text editor).
 * Pure logic, tested (`siteCode.test.ts`); the server validates again.
 */

export type ResourceKind = "script" | "module" | "stylesheet" | "preconnect" | "font";

export interface Resource {
  kind: ResourceKind;
  url: string;
  defer?: boolean;
  async?: boolean;
  /** `data-*`, `crossorigin`, `integrity`, `referrerpolicy`, `id`. */
  attributes?: Record<string, string>;
}

export interface SiteCode {
  head: string;
  body: string;
  resources: Resource[];
}

export const RESOURCE_KINDS: { value: ResourceKind; label: string }[] = [
  { value: "script", label: "Script" },
  { value: "module", label: "Script (module)" },
  { value: "stylesheet", label: "Stylesheet" },
  { value: "preconnect", label: "Preconnect" },
  { value: "font", label: "Font (preload)" },
];

/** Server limits (`site/code.rs`). */
export const MAX_SNIPPET = 32 * 1024;
export const MAX_RESOURCES = 30;

export const isScript = (k: ResourceKind) => k === "script" || k === "module";

const KINDS = new Set<string>(RESOURCE_KINDS.map((k) => k.value));

/** Stored value (any JSON) → form value; whatever is not understood is dropped. */
export function readSiteCode(value: unknown): SiteCode {
  const v = (value && typeof value === "object" ? value : {}) as Record<string, unknown>;
  const resources = Array.isArray(v.resources)
    ? v.resources.flatMap((r): Resource[] => {
        if (!r || typeof r !== "object") return [];
        const o = r as Record<string, unknown>;
        if (typeof o.kind !== "string" || !KINDS.has(o.kind) || typeof o.url !== "string") return [];
        const attributes =
          o.attributes && typeof o.attributes === "object"
            ? Object.fromEntries(
                Object.entries(o.attributes as Record<string, unknown>).filter((e): e is [string, string] => typeof e[1] === "string"),
              )
            : undefined;
        return [
          {
            kind: o.kind as ResourceKind,
            url: o.url,
            ...(o.defer === true && { defer: true }),
            ...(o.async === true && { async: true }),
            ...(attributes && Object.keys(attributes).length > 0 && { attributes }),
          },
        ];
      })
    : [];
  return { head: typeof v.head === "string" ? v.head : "", body: typeof v.body === "string" ? v.body : "", resources };
}

/** Form value → stored value: empty parts left out, flags only on scripts. */
export function writeSiteCode(code: SiteCode): Partial<SiteCode> {
  const resources = code.resources.map((r) => {
    const out: Resource = { kind: r.kind, url: r.url.trim() };
    if (isScript(r.kind) && r.defer) out.defer = true;
    if (isScript(r.kind) && r.async) out.async = true;
    if (r.attributes && Object.keys(r.attributes).length > 0) out.attributes = r.attributes;
    return out;
  });
  return {
    ...(code.head.trim() && { head: code.head }),
    ...(code.body.trim() && { body: code.body }),
    ...(resources.length > 0 && { resources }),
  };
}

const ATTRIBUTE = /^(data-[a-z0-9-]+|crossorigin|integrity|referrerpolicy|id)$/;

/** `data-domain=example.com; crossorigin` → `{ "data-domain": "example.com", crossorigin: "" }`; `null` if a name is not allowed. */
export function parseAttributes(text: string): Record<string, string> | null {
  const out: Record<string, string> = {};
  for (const part of text
    .split(";")
    .map((p) => p.trim())
    .filter(Boolean)) {
    const i = part.indexOf("=");
    const name = (i < 0 ? part : part.slice(0, i)).trim().toLowerCase();
    if (!ATTRIBUTE.test(name)) return null;
    out[name] = i < 0 ? "" : part.slice(i + 1).trim();
  }
  return out;
}

export function formatAttributes(attributes: Record<string, string> | undefined): string {
  return Object.entries(attributes ?? {})
    .map(([k, v]) => (v === "" ? k : `${k}=${v}`))
    .join("; ");
}

/** Error of a resource (same rules as the server), or `null`. */
export function resourceError(r: Resource): string | null {
  const url = r.url.trim();
  if (!/^https:\/\/[^\s"<>\\]+$/.test(url) || url.length > 2048) return "An https:// address is expected.";
  return null;
}

export function codeErrors(code: SiteCode): string[] {
  const errors: string[] = [];
  if (code.head.length > MAX_SNIPPET) errors.push(`The head code is limited to ${MAX_SNIPPET / 1024} KB.`);
  if (code.body.length > MAX_SNIPPET) errors.push(`The end of page code is limited to ${MAX_SNIPPET / 1024} KB.`);
  if (code.resources.length > MAX_RESOURCES) errors.push(`${MAX_RESOURCES} resources at most.`);
  code.resources.forEach((r, i) => {
    const e = resourceError(r);
    if (e) errors.push(`Resource ${i + 1}: ${e}`);
  });
  return errors;
}

// ---- Presets -------------------------------------------------------------------------------

/** Plausible (https://plausible.io): one deferred script carrying the site domain. */
export function addPlausible(code: SiteCode, domain: string): SiteCode {
  const d = domain
    .trim()
    .replace(/^https?:\/\//, "")
    .replace(/\/.*$/, "");
  if (!d) return code;
  return {
    ...code,
    resources: [
      ...code.resources,
      { kind: "script", url: "https://plausible.io/js/script.js", defer: true, attributes: { "data-domain": d } },
    ],
  };
}

export const isGaId = (id: string) => /^G-[A-Z0-9]{4,20}$/.test(id.trim());

/** Google Analytics 4 (gtag.js): the library as a resource, its configuration in the head code. */
export function addGoogleAnalytics(code: SiteCode, id: string): SiteCode {
  const m = id.trim();
  if (!isGaId(m)) return code;
  const config = `<script>\nwindow.dataLayer = window.dataLayer || [];\nfunction gtag(){dataLayer.push(arguments);}\ngtag('js', new Date());\ngtag('config', '${m}');\n</script>`;
  return {
    ...code,
    head: code.head.trim() ? `${code.head.trimEnd()}\n${config}` : config,
    resources: [...code.resources, { kind: "script", url: `https://www.googletagmanager.com/gtag/js?id=${m}`, async: true }],
  };
}

/** Google Fonts: the two preconnects and the stylesheet of a family (`Inter`, `Playfair Display`). */
export function addGoogleFont(code: SiteCode, family: string): SiteCode {
  const f = family.trim();
  if (!f) return code;
  const url = `https://fonts.googleapis.com/css2?family=${encodeURIComponent(f).replace(/%20/g, "+")}&display=swap`;
  const has = (u: string) => code.resources.some((r) => r.url === u);
  const pre: Resource[] = [
    ...(has("https://fonts.googleapis.com") ? [] : [{ kind: "preconnect" as const, url: "https://fonts.googleapis.com" }]),
    ...(has("https://fonts.gstatic.com")
      ? []
      : [{ kind: "preconnect" as const, url: "https://fonts.gstatic.com", attributes: { crossorigin: "" } }]),
  ];
  return { ...code, resources: [...code.resources, ...pre, { kind: "stylesheet", url }] };
}
