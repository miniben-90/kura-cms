/** Single photo view of the library (`PhotoStage`): pure logic, tested (`viewer.test.ts`). */
import type { Photo } from "@/api/client";

/** Side of the box each preset fits in (server: `media/mod.rs`, `Preset::box_size`), from the largest. */
export const VIEWER_PRESETS = [
  ["huge", 2048],
  ["xlarge", 1600],
  ["large", 1024],
  ["medium_large", 800],
] as const;

type Sized = Pick<Photo, "width" | "height" | "urls" | "webp_urls">;

/** Real width of a preset for this photo (the long side fits the box; never enlarged). */
export function presetWidth(p: Pick<Photo, "width" | "height">, box: number): number {
  const w = p.width ?? 0;
  const h = p.height ?? 0;
  if (w <= 0 || h <= 0) return box;
  const scale = Math.min(1, box / Math.max(w, h));
  return Math.max(1, Math.round(w * scale));
}

/** `srcset` with width descriptors, so the browser picks the smallest image that fills the screen. Duplicate widths
 * (a small original produces the same image for several presets) are listed once. */
export function viewerSrcset(p: Sized, format: "jpeg" | "webp"): string {
  const urls = format === "webp" ? p.webp_urls : p.urls;
  const seen = new Set<number>();
  return VIEWER_PRESETS.flatMap(([name, box]) => {
    const w = presetWidth(p, box);
    if (seen.has(w)) return [];
    seen.add(w);
    return [`${urls[name]} ${w}w`];
  })
    .reverse()
    .join(", ");
}

/** Index after a move of `step` in a list of `count`, without wrapping (`null`: nothing there). */
export function stepIndex(index: number, step: -1 | 1, count: number): number | null {
  const next = index + step;
  return next >= 0 && next < count ? next : null;
}

/** Formats every browser displays: such an original is shown at 100%; for the others (RAW, TIFF) the largest derivative is. */
export function displayableOriginal(filename: string | null | undefined): boolean {
  return /.(jpe?g|png|gif|webp|avif)$/i.test(filename ?? "");
}

/** Focal point (percentages, as stored) of a pointer position over the displayed image, clamped to the image. */
export function focalFromPoint(rect: Pick<DOMRect, "left" | "top" | "width" | "height">, x: number, y: number): { x: number; y: number } {
  const pct = (v: number, start: number, size: number) =>
    size > 0 ? Math.round(Math.min(100, Math.max(0, ((v - start) / size) * 100)) * 10) / 10 : 50;
  return { x: pct(x, rect.left, rect.width), y: pct(y, rect.top, rect.height) };
}

/** Scroll offset that puts `fraction` (0 to 1) of an image of `size` pixels in the middle of a viewport of `viewport` pixels. */
export function centeredScroll(fraction: number, size: number, viewport: number): number {
  return Math.max(0, Math.min(size - viewport, fraction * size - viewport / 2));
}
