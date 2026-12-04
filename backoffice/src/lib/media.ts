import { createSignal, onSettled, type Accessor } from "solid-js";

/**
 * Widths of the administration (`docs/BACKOFFICE.md`, "Small screens"): phone below 768 px (Tailwind `md`), tablet up to
 * 1023 px, desktop from 1024 px (`lg`). Layout is CSS first (`md:` / `max-md:` classes); this is for the few places where
 * the code itself depends on the width.
 */
export const WIDE = "(min-width: 768px)";
/** Desktop: the inspector is a column of the library (below: a sheet). */
export const DESKTOP = "(min-width: 1024px)";

/** Whether `query` matches, kept up to date while the component lives. */
export function createMediaQuery(query: string): Accessor<boolean> {
  const list = window.matchMedia(query);
  const [matches, setMatches] = createSignal(list.matches);
  onSettled(() => {
    const update = (e: MediaQueryListEvent) => setMatches(e.matches);
    list.addEventListener("change", update);
    return () => list.removeEventListener("change", update);
  });
  return matches;
}
