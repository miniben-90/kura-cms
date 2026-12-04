import { Crosshair, LoaderCircle, ZoomIn, ZoomOut } from "@lucide/solid";
import { createEffect, createSignal, onCleanup, onSettled, Show } from "solid-js";
import type { Photo, Schemas } from "@/api/client";
import { Tip } from "@/components/ui/tooltip";
import { aria, cn } from "@/lib/utils";
import { centeredScroll, displayableOriginal, focalFromPoint, viewerSrcset } from "./viewer";

type FocalPoint = Schemas["FocalPoint"];
type Tool = "fit" | "zoom" | "focal";

/** Horizontal finger move (px) that goes to the previous or next photo. */
const SWIPE_PX = 50;

/** The keys belong to a field being edited (inspector, search), not to the photo view. */
function isTyping(e: KeyboardEvent): boolean {
  const t = e.target instanceof HTMLElement ? e.target : null;
  return !!t && (t.isContentEditable || ["INPUT", "TEXTAREA", "SELECT"].includes(t.tagName) || !!t.closest("[role=dialog], [role=menu]"));
}

/**
 * Single photo view of the library, in place of the grid (Koken's "photo" display mode): the photo fitted to the
 * area, its title, file name and size underneath. Tools at the bottom left: 100% zoom (the original when browsers
 * display its format, otherwise the largest derivative), dragged to pan; focal point, dragged on the photo and saved
 * on release. Keys (outside input fields): arrows for the previous/next photo, Escape leaves the tool, then the view.
 */
export function PhotoStage(props: {
  photo: Photo;
  onStep: (step: -1 | 1) => void;
  onClose: () => void;
  onFocal: (focal: FocalPoint) => void;
}) {
  const [tool, setTool] = createSignal<Tool>("fit");
  const [zoomLoaded, setZoomLoaded] = createSignal(false);
  // Failed sources of the zoom, in order: the original (missing file, network), then the largest derivative.
  const [zoomFailures, setZoomFailures] = createSignal(0);
  const [draft, setDraft] = createSignal<FocalPoint | null>(null);
  // Photo whose fitted image has loaded: until then (and after previous/next), its small version, already in the
  // browser cache from the grid, is shown blurred with a spinner.
  const [fittedFor, setFittedFor] = createSignal<number | null>(null);
  const fittedLoaded = () => fittedFor() === props.photo.id;
  const onFittedLoad = () => {
    setFittedFor(props.photo.id);
    measure();
  };
  let scroller: HTMLDivElement | undefined;
  let area: HTMLDivElement | undefined;
  let fitted: HTMLImageElement | undefined;
  // Box of the fitted photo inside its area (the focal marker is placed on it); measured on load and on resize.
  const [box, setBox] = createSignal({ left: 0, top: 0, width: 0, height: 0 });
  const measure = () => {
    if (!area || !fitted) return;
    const a = area.getBoundingClientRect();
    const r = fitted.getBoundingClientRect();
    setBox({ left: r.left - a.left, top: r.top - a.top, width: r.width, height: r.height });
  };
  const resized = new ResizeObserver(measure);
  let root: HTMLDivElement | undefined;
  onSettled(() => {
    if (root) resized.observe(root);
  });
  onCleanup(() => resized.disconnect());
  // Where the zoom was asked for (fractions of the photo): centred once the full image has loaded.
  let zoomAt = { x: 0.5, y: 0.5 };

  // Another photo: back to the fitted view.
  createEffect(
    () => props.photo.id,
    () => {
      setTool("fit");
      setDraft(null);
    },
  );

  const p = () => props.photo;
  const zoomSources = () => {
    const original = displayableOriginal(p().filename) ? p().original_url : null;
    return original ? [original, p().urls.huge] : [p().urls.huge];
  };
  const zoomSrc = () => zoomSources()[zoomFailures()];
  const zoomFailed = () => zoomSrc() === undefined;
  const focal = () => draft() ?? p().focal_point ?? { x: 50, y: 50 };

  const zoomIn = (fraction = { x: 0.5, y: 0.5 }) => {
    zoomAt = fraction;
    setZoomLoaded(false);
    setZoomFailures(0);
    setTool("zoom");
  };
  const toggleZoom = () => (tool() === "zoom" ? setTool("fit") : zoomIn());
  const toggleFocal = () => {
    setTool(tool() === "focal" ? "fit" : "focal");
    measure();
  };

  // ---- Keyboard
  const onKey = (e: KeyboardEvent) => {
    if (e.defaultPrevented || e.ctrlKey || e.metaKey || e.altKey || isTyping(e)) return;
    if (e.key === "ArrowLeft" || e.key === "ArrowRight") {
      e.preventDefault();
      props.onStep(e.key === "ArrowLeft" ? -1 : 1);
    } else if (e.key === "Escape") {
      e.preventDefault();
      if (tool() === "fit") props.onClose();
      else setTool("fit");
    }
  };
  window.addEventListener("keydown", onKey);
  onCleanup(() => window.removeEventListener("keydown", onKey));

  // ---- Fitted image: double click zooms at that point
  const onFittedDblClick = (e: MouseEvent) => {
    if (tool() !== "fit" || !fitted) return;
    const r = fitted.getBoundingClientRect();
    zoomIn({ x: (e.clientX - r.left) / r.width, y: (e.clientY - r.top) / r.height });
  };

  // ---- Zoomed image: centred on load, panned by dragging, double click to fit again
  const onZoomLoad = (e: Event) => {
    const img = e.currentTarget as HTMLImageElement;
    setZoomLoaded(true);
    if (!scroller) return;
    scroller.scrollLeft = centeredScroll(zoomAt.x, img.naturalWidth, scroller.clientWidth);
    scroller.scrollTop = centeredScroll(zoomAt.y, img.naturalHeight, scroller.clientHeight);
  };
  let pan: { x: number; y: number; left: number; top: number } | null = null;
  const onPanDown = (e: PointerEvent) => {
    // A finger scrolls the zoomed image natively.
    if (e.pointerType === "touch" || e.button !== 0 || !scroller) return;
    e.preventDefault();
    scroller.setPointerCapture(e.pointerId);
    pan = { x: e.clientX, y: e.clientY, left: scroller.scrollLeft, top: scroller.scrollTop };
  };
  const onPanMove = (e: PointerEvent) => {
    if (!pan || !scroller) return;
    scroller.scrollLeft = pan.left - (e.clientX - pan.x);
    scroller.scrollTop = pan.top - (e.clientY - pan.y);
  };
  const onPanUp = () => {
    pan = null;
  };

  // ---- Focal point: follows the pointer while pressed, saved on release
  let dragging = false;
  const focalAt = (e: PointerEvent) => (fitted ? focalFromPoint(fitted.getBoundingClientRect(), e.clientX, e.clientY) : null);
  const onFocalDown = (e: PointerEvent) => {
    if (tool() !== "focal" || e.button !== 0) return;
    e.preventDefault();
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    dragging = true;
    setDraft(focalAt(e));
  };
  const onFocalMove = (e: PointerEvent) => {
    if (dragging) setDraft(focalAt(e));
  };
  const onFocalUp = (e: PointerEvent) => {
    if (!dragging) return;
    dragging = false;
    const point = focalAt(e);
    if (point) props.onFocal(point);
  };

  const noDrag = (e: DragEvent) => e.preventDefault();

  // ---- Swipe (finger, fitted view): to the previous or next photo.
  let swipe: { id: number; x: number; y: number } | null = null;
  const onSwipeDown = (e: PointerEvent) => {
    swipe = e.pointerType === "touch" && tool() === "fit" ? { id: e.pointerId, x: e.clientX, y: e.clientY } : null;
  };
  const onSwipeUp = (e: PointerEvent) => {
    if (swipe?.id !== e.pointerId) return;
    const [dx, dy] = [e.clientX - swipe.x, e.clientY - swipe.y];
    swipe = null;
    if (Math.abs(dx) >= SWIPE_PX && Math.abs(dx) > 1.5 * Math.abs(dy)) props.onStep(dx < 0 ? 1 : -1);
  };

  return (
    <div ref={root} class="relative flex h-full min-h-0 flex-col bg-background" aria-label="Photo view" data-testid="photo-stage">
      <Show
        when={tool() === "zoom"}
        fallback={
          <div
            ref={area}
            // Horizontal finger moves are ours (swipe), vertical ones and pinches stay the browser's.
            class={cn("relative flex min-h-0 flex-1 items-center justify-center p-4", tool() === "focal" ? "touch-none" : "touch-pan-y")}
            onPointerDown={onSwipeDown}
            onPointerUp={onSwipeUp}
            onPointerCancel={() => (swipe = null)}
            data-testid="photo-fit"
          >
            <Show when={!fittedLoaded()}>
              <img
                src={p().urls.medium}
                alt=""
                aria-hidden="true"
                class="pointer-events-none absolute inset-0 size-full object-contain p-4 opacity-60 blur-md"
                draggable="false"
                data-testid="photo-stage-placeholder"
              />
              <span
                class="pointer-events-none absolute inset-0 z-10 flex items-center justify-center"
                role="status"
                aria-label="Loading the photo"
              >
                <LoaderCircle class="size-8 text-white/80 drop-shadow motion-safe:animate-spin" />
              </span>
            </Show>
            <picture class="contents">
              <source type="image/webp" srcset={viewerSrcset(p(), "webp")} sizes="100vw" />
              <img
                ref={fitted}
                src={p().urls.xlarge}
                srcset={viewerSrcset(p(), "jpeg")}
                sizes="100vw"
                alt={p().title ?? ""}
                class={cn(
                  "relative max-h-full max-w-full select-none shadow-lg",
                  // Hidden until loaded: after previous/next, the old photo would otherwise stay on screen.
                  !fittedLoaded() && "opacity-0",
                  tool() === "focal" ? "cursor-crosshair" : "cursor-zoom-in",
                )}
                draggable="false"
                onDragStart={noDrag}
                onLoad={onFittedLoad}
                onDblClick={onFittedDblClick}
                onPointerDown={onFocalDown}
                onPointerMove={onFocalMove}
                onPointerUp={onFocalUp}
              />
            </picture>
            <Show when={tool() === "focal"}>
              <span
                class="pointer-events-none absolute flex size-11 -translate-x-1/2 -translate-y-1/2 items-center justify-center rounded-full border-2 border-dashed border-white bg-black/30"
                style={{
                  left: `${box().left + (focal().x / 100) * box().width}px`,
                  top: `${box().top + (focal().y / 100) * box().height}px`,
                }}
                data-testid="focal-marker"
              >
                <span class="size-2 rounded-full bg-white" />
              </span>
            </Show>
          </div>
        }
      >
        <div
          ref={scroller}
          class="relative min-h-0 flex-1 cursor-grab overflow-auto active:cursor-grabbing"
          onPointerDown={onPanDown}
          onPointerMove={onPanMove}
          onPointerUp={onPanUp}
          onPointerCancel={onPanUp}
          onDblClick={() => setTool("fit")}
          data-testid="photo-zoom"
        >
          <img
            src={zoomSrc()}
            alt={p().title ?? ""}
            class="max-w-none select-none"
            draggable="false"
            onDragStart={noDrag}
            onLoad={onZoomLoad}
            onError={() => setZoomFailures((n) => n + 1)}
          />
          <Show when={!zoomLoaded()}>
            <p
              class="pointer-events-none fixed left-1/2 top-1/2 flex items-center gap-2 rounded-md bg-panel-2 px-3 py-1.5 text-xs shadow-lg"
              role="status"
            >
              <Show when={!zoomFailed()}>
                <LoaderCircle class="size-3.5 motion-safe:animate-spin" />
              </Show>
              {zoomFailed() ? "Could not load the full resolution." : "Loading the full resolution…"}
            </p>
          </Show>
        </div>
      </Show>

      <div class="flex h-10 shrink-0 items-center gap-2 px-3 text-xs text-muted-foreground">
        <div class="flex gap-1">
          <Tip label={tool() === "focal" ? "Done" : "Focal point"}>
            <button
              type="button"
              class={cn(
                "flex size-7 items-center justify-center rounded-md border border-border hover:text-foreground",
                tool() === "focal" && "text-primary",
              )}
              aria-pressed={aria(tool() === "focal")}
              aria-label="Focal point"
              onClick={toggleFocal}
            >
              <Crosshair class="size-4" />
            </button>
          </Tip>
          <Tip label={tool() === "zoom" ? "Fit to the view" : "Zoom to 100%"}>
            <button
              type="button"
              class={cn(
                "flex size-7 items-center justify-center rounded-md border border-border hover:text-foreground",
                tool() === "zoom" && "text-primary",
              )}
              aria-pressed={aria(tool() === "zoom")}
              aria-label="Zoom to 100%"
              onClick={toggleZoom}
            >
              <Show when={tool() === "zoom"} fallback={<ZoomIn class="size-4" />}>
                <ZoomOut class="size-4" />
              </Show>
            </button>
          </Tip>
        </div>
        <p class="min-w-0 flex-1 truncate text-center" data-testid="photo-stage-caption">
          <Show when={tool() !== "focal"} fallback="Drag the focal point on the image to the area that should be kept when it is cropped.">
            {p().title || "Untitled"}
            <Show when={p().filename}>
              <span class="mx-2 opacity-50">|</span>
              {p().filename}
            </Show>
            <Show when={p().width && p().height}>
              <span class="mx-2 opacity-50">|</span>
              {p().width} × {p().height}
            </Show>
          </Show>
        </p>
        <span class="w-[60px]" />
      </div>
    </div>
  );
}
