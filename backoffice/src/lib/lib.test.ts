import { describe, expect, it } from "vitest";
import { formatBytes, formatDay, lastImportSince, monthName, periodRange } from "./dates";
import { LICENSES, licenseLabel, licenseShort } from "./license";
import { click, emptySelection, gridKeyAction, move, prune, selectAll } from "./selection";
import { UploadQueue, type QueueItem } from "./upload";

describe("dates", () => {
  it("formats in English, in UTC", () => {
    expect(formatDay("2024-05-11T23:30:00+00:00")).toBe("11 May 2024");
    expect(formatDay(null)).toBe("—");
    expect(formatDay("not a date")).toBe("—");
    expect(monthName(1)).toBe("January");
    expect(monthName(12)).toBe("December");
  });
  it("period bounds", () => {
    expect(periodRange(2023)).toEqual({ after: "2023-01-01T00:00:00.000Z", before: "2024-01-01T00:00:00.000Z" });
    expect(periodRange(2023, 2)).toEqual({ after: "2023-02-01T00:00:00.000Z", before: "2023-03-01T00:00:00.000Z" });
  });
  it("latest import: 30 minutes before the latest upload", () => {
    expect(lastImportSince("2024-05-01T10:30:00.000Z")).toBe("2024-05-01T10:00:00.000Z");
  });
  it("file sizes", () => {
    expect(formatBytes(512)).toBe("512 B");
    expect(formatBytes(1536)).toBe("1.5 KB");
    expect(formatBytes(60_000_140)).toMatch(/^57 MB$/);
    expect(formatBytes(5 * 1024 ** 3)).toMatch(/^5 GB$/);
  });
});

describe("licenses", () => {
  it("covers every value accepted by the API", () => {
    expect(LICENSES.map((l) => l.value).sort()).toEqual(["all", "n,n", "n,s", "n,y", "y,n", "y,s", "y,y"]);
    expect(licenseLabel("all")).toBe("All rights reserved");
    expect(licenseShort("n,n")).toBe("CC BY-NC-ND");
    expect(licenseLabel("other")).toBe("other");
  });
});

describe("selection", () => {
  const order = [10, 20, 30, 40, 50];
  const ids = (s: ReturnType<typeof click>) => [...s.selected].sort((a, b) => a - b);

  it("simple click, Ctrl to toggle", () => {
    let s = click(emptySelection, 20, order);
    expect(ids(s)).toEqual([20]);
    s = click(s, 40, order, { toggle: true });
    expect(ids(s)).toEqual([20, 40]);
    s = click(s, 20, order, { toggle: true });
    expect(ids(s)).toEqual([40]);
    expect(ids(click(s, 10, order))).toEqual([10]);
  });

  it("Shift: range from the anchor, both ways", () => {
    let s = click(emptySelection, 20, order);
    s = click(s, 40, order, { shift: true });
    expect(ids(s)).toEqual([20, 30, 40]);
    expect(s.anchor).toBe(20);
    expect(ids(click(s, 10, order, { shift: true }))).toEqual([10, 20]);
    // Shift + Ctrl: adds the range to the existing selection.
    const base = click(click(emptySelection, 10, order), 30, order, { toggle: true });
    expect(ids(click(base, 50, order, { shift: true, toggle: true }))).toEqual([10, 30, 40, 50]);
  });

  it("Shift without an anchor: simple click", () => {
    expect(ids(click(emptySelection, 30, order, { shift: true }))).toEqual([30]);
  });

  it("select all, prune, move", () => {
    expect(ids(selectAll(order) as never)).toEqual(order);
    const pruned = prune(selectAll(order, 50), [10, 20]);
    expect(ids(pruned as never)).toEqual([10, 20]);
    expect(pruned.anchor).toBeNull();
    expect(prune(selectAll(order), order)).toEqual(selectAll(order));
    let s = move(emptySelection, order, 1);
    expect(ids(s as never)).toEqual([10]);
    s = move(s, order, 1);
    s = move(s, order, 1);
    expect(ids(s as never)).toEqual([30]);
    expect(ids(move(s, order, 99) as never)).toEqual([50]);
    expect(ids(move(s, order, -99) as never)).toEqual([10]);
    expect(ids(move(s, order, 1, true) as never)).toEqual([30, 40]);
    expect(move(emptySelection, [], 1)).toBe(emptySelection);
  });
});

describe("upload queue", () => {
  const file = (n: string) => new File(["x"], n, { type: "image/jpeg" });
  const opts = { visibility: "private" as const };
  const noVisibility = { albumId: null };

  /** Simulated upload: ends after `ms`, or fails for names starting with "bad". */
  function fake(ms = 5) {
    let running = 0;
    const state = { peak: 0, calls: 0 };
    const upload = async (f: File, _o: unknown, onProgress: (n: number) => void) => {
      state.calls++;
      running++;
      state.peak = Math.max(state.peak, running);
      onProgress(0.5);
      await new Promise((r) => setTimeout(r, ms));
      running--;
      if (f.name.startsWith("bad")) throw new Error("unsupported format");
      return { id: state.calls, title: f.name } as never;
    };
    return { upload: upload as never, state };
  }
  const idle = (q: UploadQueue) =>
    new Promise<void>((resolve) => {
      const t = setInterval(() => {
        if (q.active) return;
        clearInterval(t);
        resolve();
      }, 2);
    });

  it("at most N concurrent uploads, all processed, report at the end", async () => {
    const { upload, state } = fake();
    const snapshots: QueueItem[][] = [];
    const summaries: unknown[] = [];
    const q = new UploadQueue({ concurrency: 2, upload, onChange: (i) => snapshots.push(i), onIdle: (s) => summaries.push(s) });
    q.add(["a.jpg", "b.jpg", "bad.jpg", "c.jpg", "d.jpg"].map(file), opts);
    await idle(q);
    expect(state.peak).toBe(2);
    expect(state.calls).toBe(5);
    const last = snapshots.at(-1)!;
    expect(last.map((i) => i.status)).toEqual(["done", "done", "error", "done", "done"]);
    expect(last[2]).toMatchObject({ error: "unsupported format", progress: 0.5 });
    expect(last[0]).toMatchObject({ progress: 1 });
    expect(snapshots[0]!.every((i) => i.status !== "done")).toBe(true);
    expect(summaries).toEqual([{ ok: 4, failed: 1 }]);
  });

  it("files can be added during the upload: a single report per queue drain", async () => {
    const { upload, state } = fake(15);
    const summaries: unknown[] = [];
    const q = new UploadQueue({ concurrency: 1, upload, onChange: () => {}, onIdle: (s) => summaries.push(s) });
    q.add([file("a.jpg"), file("b.jpg")], opts);
    await new Promise((r) => setTimeout(r, 5));
    q.add([file("c.jpg")], { visibility: "public", albumId: 7 }, "Orion");
    await idle(q);
    expect(state.calls).toBe(3);
    expect(summaries).toEqual([{ ok: 3, failed: 0 }]);
    // New batch after the drain: new report.
    q.add([file("d.jpg")], opts);
    await idle(q);
    expect(summaries).toEqual([
      { ok: 3, failed: 0 },
      { ok: 1, failed: 0 },
    ]);
  });

  it("each file keeps its options and its destination", async () => {
    const seen: unknown[] = [];
    const upload = (async (_f: File, o: unknown) => {
      seen.push(o);
      return { id: 1 };
    }) as never;
    const q = new UploadQueue({ upload, onChange: () => {} });
    q.add([file("a.jpg")], { visibility: "public", albumId: 3 }, "M31");
    q.add([file("b.jpg")], noVisibility);
    await idle(q);
    expect(seen).toEqual([{ visibility: "public", albumId: 3 }, { albumId: null }]);
  });

  it("cancel: what has not started is dropped, the report is still given", async () => {
    let q!: UploadQueue;
    const summaries: unknown[] = [];
    const upload = (async (_f: File, _o: unknown, _p: unknown, signal: AbortSignal) => {
      q.cancel();
      expect(signal.aborted).toBe(true);
      return { id: 1 };
    }) as never;
    const snapshots: QueueItem[][] = [];
    q = new UploadQueue({ concurrency: 1, upload, onChange: (i) => snapshots.push(i), onIdle: (s) => summaries.push(s) });
    q.add(["a", "b", "c"].map(file), opts);
    await idle(q);
    const last = snapshots.at(-1)!;
    expect(last.map((i) => i.status)).toEqual(["done", "error", "error"]);
    expect(last[1]!.error).toBe("Cancelled");
    expect(summaries).toEqual([{ ok: 1, failed: 2 }]);
    // After a cancellation, a new list starts normally.
    const { upload: ok } = fake();
    const q2 = new UploadQueue({ upload: ok, onChange: () => {} });
    q2.cancel();
    q2.add([file("z")], opts);
    await idle(q2);
    expect(q2.active).toBe(false);
  });

  it("clearFinished only removes what is finished; no file: nothing", async () => {
    const { upload } = fake(30);
    const snaps: QueueItem[][] = [];
    const q = new UploadQueue({ concurrency: 1, upload, onChange: (i) => snaps.push(i) });
    q.add([], opts);
    expect(snaps).toHaveLength(0);
    q.add([file("a"), file("b")], opts);
    await new Promise((r) => setTimeout(r, 45));
    q.clearFinished();
    expect(snaps.at(-1)!.map((i) => i.file.name)).toEqual(["b"]);
    await idle(q);
    q.clearFinished();
    expect(snaps.at(-1)).toEqual([]);
  });
});

describe("gridKeyAction", () => {
  const key = (k: string, mods: Partial<KeyboardEvent> = {}) =>
    gridKeyAction({ key: k, shiftKey: false, ctrlKey: false, metaKey: false, ...mods }, 4);
  it("arrows move by one or by a row, Shift extends", () => {
    expect(key("ArrowRight")).toEqual({ kind: "move", step: 1, extend: false });
    expect(key("ArrowUp", { shiftKey: true })).toEqual({ kind: "move", step: -4, extend: true });
  });
  it("Alt + arrows, Home, End reorder the selection; other Alt keys are left to the browser", () => {
    expect(key("ArrowLeft", { altKey: true })).toEqual({ kind: "reorder", direction: "earlier" });
    expect(key("ArrowUp", { altKey: true })).toEqual({ kind: "reorder", direction: "earlier" });
    expect(key("ArrowRight", { altKey: true })).toEqual({ kind: "reorder", direction: "later" });
    expect(key("ArrowDown", { altKey: true })).toEqual({ kind: "reorder", direction: "later" });
    expect(key("Home", { altKey: true })).toEqual({ kind: "reorder", direction: "start" });
    expect(key("End", { altKey: true })).toEqual({ kind: "reorder", direction: "end" });
    expect(key("Enter", { altKey: true })).toBeNull();
    expect(key("a", { altKey: true })).toBeNull();
  });
  it("Ctrl/Cmd+A, Escape, Delete, Enter", () => {
    expect(key("a", { ctrlKey: true })).toEqual({ kind: "select-all" });
    expect(key("A", { metaKey: true })).toEqual({ kind: "select-all" });
    expect(key("Escape")).toEqual({ kind: "clear" });
    expect(key("Backspace")).toEqual({ kind: "delete" });
    expect(key("Enter")).toEqual({ kind: "open" });
  });
  it("other keys are left to the browser", () => {
    expect(key("a")).toBeNull();
    expect(key("Tab")).toBeNull();
  });
});
