/** Photo selection the Koken way: click, Ctrl/Cmd+click (toggle), Shift+click (range). */
export interface SelectionState {
  selected: ReadonlySet<number>;
  /** Last item clicked without Shift: origin of ranges. */
  anchor: number | null;
}

export const emptySelection: SelectionState = { selected: new Set(), anchor: null };

export interface Modifiers {
  shift?: boolean;
  toggle?: boolean; // Ctrl or Cmd
}

/** `order`: ids in display order (needed for ranges). */
export function click(state: SelectionState, id: number, order: readonly number[], mods: Modifiers = {}): SelectionState {
  const index = order.indexOf(id);
  if (mods.shift && state.anchor !== null && order.includes(state.anchor) && index >= 0) {
    const [from, to] = [order.indexOf(state.anchor), index].sort((a, b) => a - b) as [number, number];
    const range = order.slice(from, to + 1);
    const base = mods.toggle ? new Set(state.selected) : new Set<number>();
    range.forEach((r) => base.add(r));
    return { selected: base, anchor: state.anchor };
  }
  if (mods.toggle) {
    const next = new Set(state.selected);
    if (!next.delete(id)) next.add(id);
    return { selected: next, anchor: id };
  }
  return { selected: new Set([id]), anchor: id };
}

export function selectAll(order: readonly number[], anchor: number | null = null): SelectionState {
  return { selected: new Set(order), anchor };
}

/** Removes from the selection what is no longer shown (after a filter, a deletion…). */
export function prune(state: SelectionState, order: readonly number[]): SelectionState {
  const visible = new Set(order);
  const kept = [...state.selected].filter((id) => visible.has(id));
  if (kept.length === state.selected.size) return state;
  return { selected: new Set(kept), anchor: state.anchor !== null && visible.has(state.anchor) ? state.anchor : null };
}

/** Moves the selection one step (arrow keys); `step`: -1/+1 or a whole row. */
export function move(state: SelectionState, order: readonly number[], step: number, extend = false): SelectionState {
  if (order.length === 0) return state;
  const current = state.anchor !== null ? order.indexOf(state.anchor) : -1;
  const target = Math.min(order.length - 1, Math.max(0, current < 0 ? (step > 0 ? 0 : order.length - 1) : current + step));
  const id = order[target];
  if (id === undefined) return state;
  return extend ? click(state, id, order, { shift: true }) : { selected: new Set([id]), anchor: id };
}

/** What a key does in a selectable grid. */
/** Keyboard and menu moves of items in a manual order (the alternative to dragging them). */
export type MoveDirection = "start" | "earlier" | "later" | "end";

export type GridKeyAction =
  | { kind: "move"; step: number; extend: boolean }
  | { kind: "reorder"; direction: MoveDirection }
  | { kind: "select-all" }
  | { kind: "clear" }
  | { kind: "delete" }
  | { kind: "open" };

/**
 * Keyboard of a selectable grid of `columns` columns: arrows move (Shift extends), Alt + arrows / Home / End reorder the
 * selected items, Ctrl/Cmd+A selects all, Escape clears, Delete/Backspace deletes, Enter opens. `null`: the key is left
 * to the browser.
 */
export function gridKeyAction(
  e: Pick<KeyboardEvent, "key" | "shiftKey" | "ctrlKey" | "metaKey"> & { altKey?: boolean },
  columns: number,
): GridKeyAction | null {
  // Alt + arrow, Home or End: moves the selected photos (keyboard alternative to dragging them).
  if (e.altKey) {
    const moves: Partial<Record<string, MoveDirection>> = {
      ArrowLeft: "earlier",
      ArrowUp: "earlier",
      ArrowRight: "later",
      ArrowDown: "later",
      Home: "start",
      End: "end",
    };
    const direction = moves[e.key];
    return direction ? { kind: "reorder", direction } : null;
  }
  const steps: Partial<Record<string, number>> = { ArrowRight: 1, ArrowLeft: -1, ArrowDown: columns, ArrowUp: -columns };
  const step = steps[e.key];
  if (step !== undefined) return { kind: "move", step, extend: e.shiftKey };
  if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "a") return { kind: "select-all" };
  if (e.key === "Escape") return { kind: "clear" };
  if (e.key === "Delete" || e.key === "Backspace") return { kind: "delete" };
  if (e.key === "Enter") return { kind: "open" };
  return null;
}
