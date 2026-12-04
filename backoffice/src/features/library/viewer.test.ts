import { describe, expect, it } from "vitest";
import { centeredScroll, displayableOriginal, focalFromPoint, presetWidth, stepIndex, viewerSrcset } from "./viewer";

const urls = (ext: string) =>
  Object.fromEntries(
    ["tiny", "small", "medium", "medium_large", "large", "xlarge", "huge"].map((n) => [n, `/media/x/${n}.${ext}`]),
  ) as never;

describe("photo viewer", () => {
  it("computes the real width of each preset", () => {
    expect(presetWidth({ width: 6000, height: 4000 }, 2048)).toBe(2048); // landscape: width = box
    expect(presetWidth({ width: 4000, height: 6000 }, 2048)).toBe(1365); // portrait: the height fits the box
    expect(presetWidth({ width: 900, height: 600 }, 2048)).toBe(900); // never enlarged
    expect(presetWidth({ width: null, height: null }, 1024)).toBe(1024);
  });

  it("lists each distinct width once, smallest first", () => {
    const p = { width: 6000, height: 4000, urls: urls("jpg"), webp_urls: urls("webp") };
    expect(viewerSrcset(p, "webp")).toBe(
      "/media/x/medium_large.webp 800w, /media/x/large.webp 1024w, /media/x/xlarge.webp 1600w, /media/x/huge.webp 2048w",
    );
    // A 900 px original: huge, xlarge and large are all 900 px wide.
    expect(viewerSrcset({ ...p, width: 900, height: 600 }, "jpeg")).toBe("/media/x/medium_large.jpg 800w, /media/x/huge.jpg 900w");
  });

  it("steps without wrapping", () => {
    expect(stepIndex(0, -1, 3)).toBeNull();
    expect(stepIndex(0, 1, 3)).toBe(1);
    expect(stepIndex(2, 1, 3)).toBeNull();
  });
});

describe("zoom and focal point", () => {
  it("shows the original only in a format browsers display", () => {
    expect(displayableOriginal("milkyway-stacked.JPG")).toBe(true);
    expect(displayableOriginal("a.webp")).toBe(true);
    expect(displayableOriginal("img-0001.cr2")).toBe(false);
    expect(displayableOriginal("scan.tiff")).toBe(false);
    expect(displayableOriginal(null)).toBe(false);
  });

  it("turns a pointer position into a focal point, clamped to the image", () => {
    const rect = { left: 100, top: 50, width: 400, height: 200 };
    expect(focalFromPoint(rect, 300, 150)).toEqual({ x: 50, y: 50 });
    expect(focalFromPoint(rect, 133.3, 66.6)).toEqual({ x: 8.3, y: 8.3 });
    expect(focalFromPoint(rect, 0, 999)).toEqual({ x: 0, y: 100 });
    expect(focalFromPoint({ left: 0, top: 0, width: 0, height: 0 }, 5, 5)).toEqual({ x: 50, y: 50 });
  });

  it("centres the zoomed image on the clicked point, within the image", () => {
    expect(centeredScroll(0.5, 4000, 1000)).toBe(1500);
    expect(centeredScroll(0, 4000, 1000)).toBe(0);
    expect(centeredScroll(1, 4000, 1000)).toBe(3000);
    expect(centeredScroll(0.5, 800, 1000)).toBe(0); // smaller than the viewport: no scroll
  });
});
