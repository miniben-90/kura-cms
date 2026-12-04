import { describe, expect, it } from "vitest";
import {
  addGoogleAnalytics,
  addGoogleFont,
  addPlausible,
  codeErrors,
  formatAttributes,
  parseAttributes,
  readSiteCode,
  writeSiteCode,
  type SiteCode,
} from "./siteCode";

const empty: SiteCode = { head: "", body: "", resources: [] };

describe("site code", () => {
  it("reads a stored value defensively and writes only what is set", () => {
    expect(readSiteCode(null)).toEqual(empty);
    expect(
      readSiteCode({
        head: 1,
        resources: [
          { kind: "iframe", url: "x" },
          { kind: "script", url: "https://a.example/a.js", defer: true, attributes: { "data-x": "1", bad: 2 } },
        ],
      }),
    ).toEqual({
      head: "",
      body: "",
      resources: [{ kind: "script", url: "https://a.example/a.js", defer: true, attributes: { "data-x": "1" } }],
    });
    expect(writeSiteCode(empty)).toEqual({});
    // defer/async only on scripts (the server refuses them elsewhere)
    expect(
      writeSiteCode({ head: "  ", body: "<b>", resources: [{ kind: "stylesheet", url: " https://a.example/a.css ", defer: true }] }),
    ).toEqual({
      body: "<b>",
      resources: [{ kind: "stylesheet", url: "https://a.example/a.css" }],
    });
  });

  it("parses attributes with the server allow list", () => {
    expect(parseAttributes("data-domain=photos.example.com; crossorigin")).toEqual({
      "data-domain": "photos.example.com",
      crossorigin: "",
    });
    expect(parseAttributes("")).toEqual({});
    expect(parseAttributes("onload=alert(1)")).toBeNull();
    expect(parseAttributes("src=https://evil")).toBeNull();
    expect(formatAttributes({ "data-domain": "x", crossorigin: "" })).toBe("data-domain=x; crossorigin");
  });

  it("checks addresses like the server", () => {
    expect(codeErrors({ ...empty, resources: [{ kind: "script", url: "https://plausible.io/js/script.js" }] })).toEqual([]);
    expect(codeErrors({ ...empty, resources: [{ kind: "script", url: "http://plain.example/a.js" }] })).toHaveLength(1);
    expect(codeErrors({ ...empty, resources: [{ kind: "script", url: 'https://x.example/"><script>' }] })).toHaveLength(1);
  });

  it("adds Plausible, Google Analytics and Google Fonts", () => {
    expect(addPlausible(empty, "https://photos.example.com/").resources).toEqual([
      { kind: "script", url: "https://plausible.io/js/script.js", defer: true, attributes: { "data-domain": "photos.example.com" } },
    ]);
    const ga = addGoogleAnalytics(empty, "G-ABC123XYZ");
    expect(ga.resources).toEqual([{ kind: "script", url: "https://www.googletagmanager.com/gtag/js?id=G-ABC123XYZ", async: true }]);
    expect(ga.head).toContain("gtag('config', 'G-ABC123XYZ')");
    expect(addGoogleAnalytics(empty, "UA-1'); alert(1)//")).toBe(empty); // an invalid id adds nothing (no injection into the snippet)
    const fonts = addGoogleFont(addGoogleFont(empty, "Playfair Display"), "Inter");
    expect(fonts.resources.filter((r) => r.kind === "preconnect")).toHaveLength(2);
    expect(fonts.resources.at(-1)).toEqual({ kind: "stylesheet", url: "https://fonts.googleapis.com/css2?family=Inter&display=swap" });
    expect(fonts.resources[2]?.url).toBe("https://fonts.googleapis.com/css2?family=Playfair+Display&display=swap");
  });
});
