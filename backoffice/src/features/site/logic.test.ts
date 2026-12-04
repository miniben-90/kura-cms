import { describe, expect, it } from "vitest";
import {
  coerce,
  fieldError,
  formatBytes,
  isDirty,
  optionLabel,
  payloadFor,
  readTranslations,
  redirectError,
  removalBlock,
  setTranslation,
  sourceLabel,
  textValue,
  translationsPayload,
  validateAll,
  type ThemeField,
} from "./logic";

// `default` is typed "object" by the generated contract although it is any JSON: explicit conversion.
const f = (over: Record<string, unknown>): ThemeField =>
  ({ key: "k", type: "text", default: "", options: [], ...over }) as unknown as ThemeField;
const fields: ThemeField[] = [
  f({ key: "accent_color", type: "color", default: "#2f4fd8" }),
  f({ key: "photos_per_page", type: "number", default: 24, min: 6, max: 100 }),
  f({ key: "show_exif", type: "boolean", default: true }),
  f({ key: "layout", type: "select", default: "masonry", options: ["masonry", "grid"] }),
  f({ key: "tagline", type: "text", default: "" }),
];

describe("removalBlock (mirror of the server)", () => {
  const all = [
    { name: "default", parent: null },
    { name: "sepia", parent: "default" },
    { name: "child", parent: "sepia" },
    { name: "solo", parent: null },
  ];
  it("only installed themes, never the active one nor a parent", () => {
    expect(removalBlock({ name: "default", origin: "system", active: false }, all)).toMatch(/server's themes folder/);
    expect(removalBlock({ name: "solo", origin: "installed", active: true }, all)).toMatch(/active theme/);
    expect(removalBlock({ name: "sepia", origin: "installed", active: false }, all)).toBe("Other themes inherit from it: child.");
    expect(removalBlock({ name: "child", origin: "installed", active: false }, all)).toBeNull();
  });
});

describe("formatBytes", () => {
  it("B, KB, MB", () => {
    expect(formatBytes(512)).toBe("512 B");
    expect(formatBytes(150 * 1024)).toBe("150 KB");
    expect(formatBytes(20 * 1024 * 1024)).toBe("20.0 MB");
  });
});

describe("optionLabel", () => {
  it("shows the label of the administration's language, otherwise the option itself", () => {
    const layout = f({
      key: "layout",
      type: "select",
      options: ["masonry", "grid", "list"],
      option_labels: { masonry: "Mosaïque", grid: " " },
    });
    expect(optionLabel(layout, "masonry")).toBe("Mosaïque");
    expect(optionLabel(layout, "grid")).toBe("grid");
    expect(optionLabel(layout, "list")).toBe("list");
    expect(optionLabel(fields[3]!, "grid")).toBe("grid");
  });
});

describe("fieldError (mirror of the server)", () => {
  it("colors: #rrggbb only (no CSS injection)", () => {
    expect(fieldError(fields[0]!, "#AbCdEf")).toBeNull();
    for (const bad of ["red", "#12", "#gggggg", "#fff; background:url(x)", "#12345678", ""])
      expect(fieldError(fields[0]!, bad), bad).not.toBeNull();
  });
  it("numbers: bounds, empty or non-numeric value", () => {
    expect(fieldError(fields[1]!, 6)).toBeNull();
    expect(fieldError(fields[1]!, 100)).toBeNull();
    expect(fieldError(fields[1]!, 5)).toMatch(/At least 6/);
    expect(fieldError(fields[1]!, 101)).toMatch(/At most 100/);
    expect(fieldError(fields[1]!, "")).toMatch(/Number/);
    expect(fieldError(fields[1]!, Number.NaN)).toMatch(/Number/);
  });
  it("select, boolean, text", () => {
    expect(fieldError(fields[3]!, "grid")).toBeNull();
    expect(fieldError(fields[3]!, "mosaic")).toMatch(/masonry, grid/);
    expect(fieldError(fields[2]!, false)).toBeNull();
    expect(fieldError(fields[2]!, "yes")).not.toBeNull();
    expect(fieldError(fields[4]!, "x".repeat(500))).toBeNull();
    expect(fieldError(fields[4]!, "x".repeat(501))).not.toBeNull();
  });
});

describe("coerce / validateAll", () => {
  it("converts according to the type", () => {
    expect(coerce(fields[1]!, "12")).toBe(12);
    expect(coerce(fields[1]!, "")).toBe("");
    expect(coerce(fields[2]!, true)).toBe(true);
    expect(coerce(fields[0]!, "#ffffff")).toBe("#ffffff");
  });
  it("reports every invalid field at once", () => {
    const errors = validateAll(fields, { accent_color: "red", photos_per_page: 2, show_exif: true, layout: "grid", tagline: "" });
    expect(Object.keys(errors).sort()).toEqual(["accent_color", "photos_per_page"]);
    expect(validateAll(fields, { accent_color: "#000000", photos_per_page: 24, show_exif: true, layout: "grid", tagline: "x" })).toEqual(
      {},
    );
  });
});

describe("payloadFor / isDirty", () => {
  const defaults = { accent_color: "#2f4fd8", photos_per_page: 24, show_exif: true, layout: "masonry", tagline: "" };
  it("only saves what differs from the theme default", () => {
    expect(payloadFor(fields, defaults)).toEqual({});
    expect(payloadFor(fields, { ...defaults, accent_color: "#ff0000", show_exif: false })).toEqual({
      accent_color: "#ff0000",
      show_exif: false,
    });
    expect(payloadFor(fields, { ...defaults, layout: "masonry", tagline: "Ciel profond" })).toEqual({ tagline: "Ciel profond" });
  });
  it("detects a change compared with the current values", () => {
    expect(isDirty(fields, defaults, { ...defaults })).toBe(false);
    expect(isDirty(fields, defaults, { ...defaults, photos_per_page: 30 })).toBe(true);
    expect(isDirty(fields, { ...defaults, layout: "grid" }, { ...defaults, layout: "grid" })).toBe(false);
  });
});

describe("redirects", () => {
  it("checks before sending", () => {
    expect(redirectError("/ancienne-page", "/a-propos")).toBeNull();
    expect(redirectError("/ancienne", "https://exemple.fr/page")).toBeNull();
    expect(redirectError("old", "/x")).toMatch(/start with/);
    expect(redirectError("//evil.example", "/x")).toMatch(/not valid/);
    expect(redirectError("/a b", "/x")).toMatch(/not valid/);
    expect(redirectError("/a", "")).toMatch(/destination/);
    expect(redirectError("/a", "page")).toMatch(/path/);
    expect(redirectError("/a", "//evil.example")).toMatch(/not valid/);
    expect(redirectError("/a/", "/a")).toMatch(/identical/);
  });
  it("origin labels", () => {
    expect(sourceLabel("manual")).toBe("Manual");
    expect(sourceLabel("slug_change")).toBe("Address change");
    expect(sourceLabel("autre")).toBe("autre");
  });
});

describe("textValue", () => {
  it("shows scalars as text and anything else as empty", () => {
    expect(textValue("#ffffff")).toBe("#ffffff");
    expect(textValue(12)).toBe("12");
    expect(textValue(false)).toBe("false");
    expect(textValue(null)).toBe("");
    expect(textValue(undefined)).toBe("");
    expect(textValue({ a: 1 })).toBe("");
  });
});

describe("translations of the translatable fields", () => {
  const tr = [f({ key: "tagline", translatable: true }), f({ key: "hero_title", translatable: true }), f({ key: "handle" })];

  it("reads only the texts of the stored JSON", () => {
    expect(readTranslations(null)).toEqual({});
    expect(readTranslations([1])).toEqual({});
    expect(readTranslations({ en: { tagline: "Sky", n: 3 }, de: "x", it: { n: 1 } })).toEqual({ en: { tagline: "Sky" } });
  });

  it("sets and removes a text, and a language left without text", () => {
    const t = setTranslation({}, "en", "tagline", "Sky");
    expect(t).toEqual({ en: { tagline: "Sky" } });
    expect(setTranslation(t, "en", "hero_title", "Hi")).toEqual({ en: { tagline: "Sky", hero_title: "Hi" } });
    expect(setTranslation(t, "en", "tagline", "")).toEqual({});
  });

  it("saves the enabled languages but the default one, translatable fields, non-blank texts", () => {
    const t = {
      fr: { tagline: "Ciel" },
      en: { tagline: "Sky", handle: "@sky", hero_title: "  " },
      de: { hero_title: "Himmel" },
      it: { tagline: "Cielo" },
    };
    expect(translationsPayload(tr, t, ["fr", "en", "de"], "fr")).toEqual({ en: { tagline: "Sky" }, de: { hero_title: "Himmel" } });
    expect(translationsPayload(tr, t, ["fr"], "fr")).toEqual({});
  });
});
