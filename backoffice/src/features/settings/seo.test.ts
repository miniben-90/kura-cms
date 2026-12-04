import { describe, expect, it } from "vitest";
import { initialSeo, readSeo, seoFallback, setSeoField } from "./seo";

describe("SEO setting", () => {
  it("reads leniently and starts from the old settings", () => {
    expect(readSeo({ fr: { title: "A", description: "", other: "x" }, en: "x" })).toEqual({ fr: { title: "A" } });
    expect(initialSeo(undefined, "fr", "Ciel", "")).toEqual({ fr: { title: "Ciel" } });
    expect(initialSeo({ en: { title: "Sky" } }, "fr", "Ciel", "")).toEqual({ en: { title: "Sky" } });
    expect(initialSeo(null, "fr", "", undefined)).toEqual({});
  });

  it("drops empty fields and languages", () => {
    let seo = setSeoField({}, "en", "title", "Sky");
    expect(seo).toEqual({ en: { title: "Sky" } });
    seo = setSeoField(seo, "en", "keywords", "a, b");
    expect(seo).toEqual({ en: { title: "Sky", keywords: "a, b" } });
    seo = setSeoField(setSeoField(seo, "en", "title", ""), "en", "keywords", "");
    expect(seo).toEqual({});
  });

  it("shows the default language value as the fallback of another language", () => {
    const seo = { fr: { title: "Ciel" } };
    expect(seoFallback(seo, "en", "fr", "title")).toBe("Ciel");
    expect(seoFallback(seo, "fr", "fr", "title")).toBeUndefined();
  });
});
