import { createMemo, createSignal, type Accessor } from "solid-js";
import { click, emptySelection, move, prune, selectAll, type Modifiers, type SelectionState } from "@/lib/selection";

/** Only this item (no range needs the order). */
const only = (id: number): SelectionState => ({ selected: new Set([id]), anchor: id });

/**
 * Selection of items shown in a given order: pruned when items go away, emptied when `resetOn` changes (the view),
 * following `follow` when it gives an item (the photo shown in the single photo view), with the keyboard moves of
 * the grid.
 *
 * These rules are **derived**, never applied by an effect: an effect would write the corrected selection one flush
 * later, and every reader would first see the stale one (`EFFECT_RELAY_TEAR`, see `docs/BACKOFFICE.md`).
 */
export function useSelection<T extends { id: number }>(
  items: Accessor<T[]>,
  order: Accessor<number[]>,
  resetOn: Accessor<unknown>,
  follow: Accessor<number | null> = () => null,
) {
  let lastReset: { value: unknown } | null = null;
  // What the user chose: a writable derived signal. It re-derives only when `resetOn` or `follow` changes, and
  // receives what was written meanwhile as `prev`.
  const [chosen, setChosen] = createSignal<SelectionState>(
    (prev) => {
      const reset = resetOn();
      const shown = follow();
      const newView = lastReset === null || !Object.is(reset, lastReset.value);
      lastReset = { value: reset };
      if (shown !== null) return prev?.anchor === shown && prev.selected.size === 1 ? prev : only(shown);
      // Leaving the photo view keeps the last photo shown selected; another view starts empty.
      return newView || prev === undefined ? emptySelection : prev;
    },
    { name: "useSelection.chosen" },
  );
  // What is selected: the choice without the items that are no longer shown (same object when nothing went away).
  const sel = createMemo(() => prune(chosen(), order()), { name: "useSelection.sel" });
  /** Writes from the current selection (pruned), so that a range or a move never starts from a hidden item. */
  const update = (next: (s: SelectionState) => SelectionState) => setChosen((s) => next(prune(s, order())));

  // `equals`: the same items in the same order keep the previous array, so readers do not re-run for an equivalent
  // list (UNSTABLE_MEMO_OUTPUT: `filter` returns a new array every time).
  const selected = createMemo(() => items().filter((p) => sel().selected.has(p.id)), {
    name: "useSelection.selected",
    equals: (a, b) => a.length === b.length && a.every((x, i) => x === b[i]),
  });
  const isSelected = (id: number) => sel().selected.has(id);

  return {
    sel,
    selected,
    ids: () => selected().map((p) => p.id),
    isSelected,
    /** Selected ids in display order. */
    orderedIds: () => order().filter(isSelected),
    /** Click on an item (`id < 0`: on the background, which deselects). */
    click: (id: number, mods?: Modifiers) => update((s) => (id < 0 ? emptySelection : click(s, id, order(), mods))),
    /** Only this item. */
    only: (id: number) => setChosen(only(id)),
    /** Arrow keys: `step` items forward or backward, extending the selection with Shift. */
    move: (step: number, extend: boolean) => update((s) => move(s, order(), step, extend)),
    selectAll: () => setChosen(selectAll(order())),
    clear: () => setChosen(emptySelection),
  };
}

export type Selection<T extends { id: number }> = ReturnType<typeof useSelection<T>>;
