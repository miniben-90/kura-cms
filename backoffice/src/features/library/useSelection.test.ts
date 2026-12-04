import { captureArtifact, expectNoDiagnostics } from "@solidjs/diagnostics";
import { createMemo, createRoot, createSignal, flush } from "solid-js";
import { describe, expect, it } from "vitest";
import { useSelection } from "./useSelection";

interface Item {
  id: number;
}
const items = (ids: number[]): Item[] => ids.map((id) => ({ id }));

/** A selection over a changing list and view, with a reader that records every value it saw. */
function setup() {
  return createRoot((dispose) => {
    const [ids, setIds] = createSignal([1, 2, 3, 4]);
    const [view, setView] = createSignal("all");
    const list = createMemo(() => items(ids()));
    const sel = useSelection(list, ids, view);
    const seen: number[][] = [];
    // A reader of the selection, like the grid and the inspector.
    const reader = createMemo(() => {
      const v = sel.ids();
      seen.push(v);
      return v;
    });
    reader();
    return { sel, setIds, setView, seen, reader, dispose };
  });
}

describe("useSelection", () => {
  it("drops the items that leave the list, in the same flush (no relay through an effect)", async () => {
    const s = setup();
    s.sel.click(2);
    s.sel.click(3, { shift: true });
    flush();
    expect(s.reader()).toEqual([2, 3]);
    const { artifact } = await captureArtifact(() => {
      s.setIds([1, 3, 4]);
    });
    expect(s.reader()).toEqual([3]);
    // Never an intermediate frame where the removed item is still selected.
    expect(s.seen.at(-1)).toEqual([3]);
    expect(s.seen.filter((v) => v.includes(2) && !v.includes(4)).length).toBeGreaterThan(0); // before the removal
    expectNoDiagnostics(artifact);
    s.dispose();
  });

  it("empties itself when the view changes, in the same flush", async () => {
    const s = setup();
    s.sel.click(1);
    flush();
    const before = s.seen.length;
    const { artifact } = await captureArtifact(() => {
      s.setView("favorites");
    });
    expect(s.reader()).toEqual([]);
    // One new reading only: the empty selection (no stale frame).
    expect(s.seen.slice(before)).toEqual([[]]);
    expectNoDiagnostics(artifact);
    // Still writable afterwards.
    s.sel.click(4);
    flush();
    expect(s.reader()).toEqual([4]);
    s.dispose();
  });

  it("only(id) selects one item and keeps the anchor for Shift", () => {
    const s = setup();
    s.sel.only(2);
    flush();
    s.sel.click(4, { shift: true });
    flush();
    expect(s.reader()).toEqual([2, 3, 4]);
    s.dispose();
  });
});

describe("useSelection follows the photo shown", () => {
  it("selects the photo shown, keeps it when the view closes, empties on another view", async () => {
    const [shown, setShown] = createSignal<number | null>(null);
    const [view, setView] = createSignal("all");
    const r = createRoot((dispose) => {
      const ids = () => [1, 2, 3];
      const sel = useSelection(() => items(ids()), ids, view, shown);
      const reader = createMemo(() => sel.ids());
      reader();
      return { sel, reader, dispose };
    });
    const { artifact } = await captureArtifact(() => {
      setShown(2);
    });
    expect(r.reader()).toEqual([2]);
    expectNoDiagnostics(artifact);
    setShown(3);
    flush();
    expect(r.reader()).toEqual([3]);
    // Back to the thumbnails: the last photo shown stays selected.
    setShown(null);
    flush();
    expect(r.reader()).toEqual([3]);
    // The user's own choice is kept until the next source change.
    r.sel.click(1, { toggle: true });
    flush();
    expect(r.reader()).toEqual([1, 3]);
    setView("favorites");
    flush();
    expect(r.reader()).toEqual([]);
    r.dispose();
  });
});

describe("useSelection.selected", () => {
  it("keeps the same array when the selected items do not change (no re-run of its readers)", () => {
    const r = createRoot((dispose) => {
      const list = items([1, 2, 3]);
      const [ids, setIds] = createSignal([1, 2, 3]);
      const sel = useSelection(
        () => ids().map((id) => list.find((x) => x.id === id) ?? { id }),
        ids,
        () => "all",
      );
      let runs = 0;
      const reader = createMemo(() => {
        runs++;
        return sel.selected();
      });
      reader();
      return { sel, setIds, reader, runs: () => runs, dispose };
    });
    r.sel.click(2);
    flush();
    const before = r.reader();
    const runs = r.runs();
    // Another order of the same items: the selected list ([item 2]) is equivalent.
    r.setIds([3, 2, 1]);
    flush();
    expect(r.reader()).toBe(before);
    expect(r.runs()).toBe(runs);
    r.dispose();
  });
});
