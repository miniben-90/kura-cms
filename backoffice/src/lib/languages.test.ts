import { describe, expect, it } from "vitest";
import { effectiveLanguages, isValidLocale, languageName, languageOptions } from "./languages";

describe("languages", () => {
  it("validates codes like the server", () => {
    for (const ok of ["fr", "en-GB", "pt-BR", "zh-Hant", "zh-Hant-TW", "es-419", "ast"]) expect(isValidLocale(ok), ok).toBe(true);
    for (const bad of ["", "FR", "en-gb", "en_GB", "english", "zh-hant", "en-"]) expect(isValidLocale(bad), bad).toBe(false);
  });

  it("puts the default language first, without duplicates", () => {
    expect(effectiveLanguages("fr", ["en", "fr", "bad code", "de"])).toEqual(["fr", "en", "de"]);
    expect(effectiveLanguages(undefined, undefined)).toEqual(["en"]);
  });

  it("names a language in itself", () => {
    expect(languageName("fr")).toBe("Français");
    expect(languageName("en")).toBe("English");
  });
});

describe("languageOptions", () => {
  it("adds valid codes in use to the common ones, once", () => {
    const options = languageOptions("pt-BR", "fr", "not a code");
    expect(options).toContain("pt-BR");
    expect(options.filter((c) => c === "fr")).toHaveLength(1);
    expect(options).not.toContain("not a code");
  });
});
