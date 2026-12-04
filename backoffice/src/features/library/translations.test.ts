import { flush } from "solid-js";
import { describe, expect, it } from "vitest";
import { chooseLanguage, editedLanguage, sameValues, translatedLocales, translationBody } from "./translations";

describe("translations", () => {
  it("builds the body to save: trimmed, empty fields as null", () => {
    expect(translationBody({ title: "  Night sky ", caption: "" })).toEqual({ title: "Night sky", caption: null });
  });

  it("deletes a translation left with only empty fields", () => {
    expect(translationBody({ title: " ", caption: "" })).toBeNull();
  });

  it("lists the languages that hold a translated field", () => {
    const rows = [
      { locale: "en", title: "Sky", caption: null },
      { locale: "de", title: null, caption: "" },
      { locale: "es", title: null, caption: "Cielo" },
    ];
    expect([...translatedLocales(rows, ["title", "caption"])]).toEqual(["en", "es"]);
    expect(translatedLocales(undefined, ["title"]).size).toBe(0);
  });

  it("compares form values without the surrounding spaces", () => {
    expect(sameValues({ title: "Sky " }, { title: "Sky" })).toBe(true);
    expect(sameValues({ title: "Sky" }, { title: "Sky", caption: "x" })).toBe(false);
  });

  it("keeps the chosen language while it is enabled, otherwise the default one", () => {
    chooseLanguage("en", "fr");
    flush();
    expect(editedLanguage(["fr", "en"], "fr")).toBe("en");
    expect(editedLanguage(["fr", "de"], "fr")).toBe("fr");
    chooseLanguage("fr", "fr");
    flush();
    expect(editedLanguage(["fr", "en"], "fr")).toBe("fr");
  });
});
