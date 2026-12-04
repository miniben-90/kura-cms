import { createSignal } from "solid-js";

/**
 * Auto-scroll speed (px per frame): 0 outside the edge zones, and as long as the pointer has not stayed there for
 * `delay` ms (otherwise, when aiming at a row near the edge, the list would scroll before it could be aimed at). The closer to the edge,
 * the faster, capped.
 */
export function edgeSpeed(y: number, top: number, bottom: number, heldMs: number, edge = 40, delay = 350): number {
  if (heldMs < delay) return 0;
  if (y < top + edge) return -Math.min(14, Math.ceil((top + edge - y) / 5));
  if (y > bottom - edge) return Math.min(14, Math.ceil((y - (bottom - edge)) / 5));
  return 0;
}

/** State of a drag in progress: what is moved, where the pointer is, and the valid drop target (or `null`). */
export interface DragState<P, T> {
  payload: P;
  x: number;
  y: number;
  target: T | null;
}

export interface DndConfig<P, T> {
  /** Drop target under the pointer, or `null` if nothing can be dropped there. */
  resolve: (payload: P, under: Element | null, x: number, y: number) => T | null;
  onDrop: (payload: P, target: T) => void;
  /** Distance (px) to travel before a press becomes a drag: below it, it is a simple click. */
  threshold?: number;
}

/**
 * Drag and drop based on pointer events (and not on native HTML drag and drop).
 * Advantages: same behavior everywhere, fully controlled preview and indicators, auto-scroll near the
 * edges (`[data-autoscroll]`), cancellation with Escape, and testable with real mouse events.
 * Files coming from the desktop go through native events instead (see `filedrop.ts`).
 */
export function createDnd<P, T>(cfg: DndConfig<P, T>) {
  const [state, setState] = createSignal<DragState<P, T> | null>(null);
  let stop: (() => void) | null = null;

  const cancel = () => stop?.();

  /**
   * Call it on `pointerdown`. `makePayload` is only called when the drag really starts (not for a click);
   * `onStart` allows, for example, selecting the grabbed item.
   */
  function begin(e: PointerEvent, makePayload: () => P, onStart?: () => void) {
    // Main button only: Ctrl, Cmd, Shift and Alt are used for selection. Never with a finger: on a touch screen a press
    // is a scroll, a tap or a long press (selection); every drag has a menu equivalent (`docs/BACKOFFICE.md`, "Small screens").
    if (e.pointerType === "touch" || e.button !== 0 || !e.isPrimary || e.ctrlKey || e.metaKey || e.shiftKey || e.altKey) return;
    cancel();

    const origin = { x: e.clientX, y: e.clientY };
    const threshold = cfg.threshold ?? 6;
    let payload: P | null = null;
    let last = { ...origin };
    let raf = 0;
    let scroller: HTMLElement | null = null;
    let edgeSince: number | null = null;

    const refresh = () => {
      if (payload === null) return;
      const under = document.elementFromPoint(last.x, last.y);
      setState({ payload, x: last.x, y: last.y, target: cfg.resolve(payload, under, last.x, last.y) });
    };
    const loop = () => {
      if (scroller && edgeSince !== null) {
        const r = scroller.getBoundingClientRect();
        const speed = edgeSpeed(last.y, r.top, r.bottom, performance.now() - edgeSince);
        if (speed) {
          scroller.scrollTop += speed;
          refresh();
        }
      }
      raf = requestAnimationFrame(loop);
    };
    const onMove = (ev: PointerEvent) => {
      last = { x: ev.clientX, y: ev.clientY };
      if (payload === null) {
        if (Math.hypot(last.x - origin.x, last.y - origin.y) < threshold) return;
        payload = makePayload();
        onStart?.();
        document.body.classList.add("is-dragging");
        raf = requestAnimationFrame(loop);
      }
      // Auto-scroll: the timer starts when the pointer enters an edge zone of the scrollable container.
      const next = document.elementFromPoint(last.x, last.y)?.closest<HTMLElement>("[data-autoscroll]") ?? null;
      const r = next?.getBoundingClientRect();
      const inEdge = !!r && (last.y < r.top + 40 || last.y > r.bottom - 40);
      if (next !== scroller || !inEdge) edgeSince = null;
      if (inEdge && edgeSince === null) edgeSince = performance.now();
      scroller = next;
      refresh();
    };
    const teardown = () => {
      window.removeEventListener("pointermove", onMove);
      window.removeEventListener("pointerup", onUp);
      window.removeEventListener("pointercancel", teardown);
      window.removeEventListener("keydown", onKey);
      window.removeEventListener("blur", teardown);
      cancelAnimationFrame(raf);
      document.body.classList.remove("is-dragging");
      setState(null);
      stop = null;
    };
    const onUp = () => {
      const dragged = payload !== null;
      const s = dragged ? state() : null;
      teardown();
      if (!dragged) return;
      // The release must not be taken for a click (selection, link navigation).
      const swallow = (ev: Event) => {
        ev.stopPropagation();
        ev.preventDefault();
      };
      window.addEventListener("click", swallow, { capture: true, once: true });
      setTimeout(() => window.removeEventListener("click", swallow, true), 0);
      if (s?.target) cfg.onDrop(s.payload, s.target);
    };
    const onKey = (ev: KeyboardEvent) => ev.key === "Escape" && teardown();

    stop = teardown;
    window.addEventListener("pointermove", onMove);
    window.addEventListener("pointerup", onUp);
    window.addEventListener("pointercancel", teardown);
    window.addEventListener("keydown", onKey);
    window.addEventListener("blur", teardown);
  }

  return { state, begin, cancel };
}
