import { onCleanup } from "solid-js";

/** Delay of the search fields: the search is applied after a short typing pause. */
export const SEARCH_DELAY = 300;

/**
 * Calls `fn` once calls stop for `ms` milliseconds (a new call restarts the wait). Created in a component:
 * a pending call is dropped when the component is disposed.
 */
export function createDebounced<A extends unknown[]>(fn: (...args: A) => void, ms: number): (...args: A) => void {
  let timer: ReturnType<typeof setTimeout> | undefined;
  onCleanup(() => clearTimeout(timer));
  return (...args) => {
    clearTimeout(timer);
    timer = setTimeout(() => fn(...args), ms);
  };
}
