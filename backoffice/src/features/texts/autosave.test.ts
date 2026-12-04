import { createMemo, createRoot, createSignal, flush } from "solid-js";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { useAutosave } from "./autosave";

/** A deferred promise, to control when a save ends. */
function deferred() {
  let resolve!: () => void;
  let reject!: (e: unknown) => void;
  const promise = new Promise<void>((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}

/** Current save state, once pending signal writes are applied (Solid 2 batches them). */
function stateOf(autosave: { state: () => string }) {
  flush();
  return autosave.state();
}

function setup(save: (v: number) => Promise<unknown>) {
  const [value, setValue] = createSignal(0);
  let dispose!: () => void;
  const autosave = createRoot((d) => {
    dispose = d;
    return useAutosave({ current: value, save, delay: 1000 });
  });
  const set = (v: number) => {
    setValue(v);
    flush();
  };
  return { autosave, setValue: set, dispose: () => dispose() };
}

describe("useAutosave", () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => vi.useRealTimers());

  it("saves once the changes stop for the delay", async () => {
    const save = vi.fn(() => Promise.resolve());
    const { autosave, setValue } = setup(save);
    setValue(1);
    autosave.markDirty();
    await vi.advanceTimersByTimeAsync(600);
    setValue(2);
    autosave.markDirty();
    await vi.advanceTimersByTimeAsync(999);
    expect(save).not.toHaveBeenCalled();
    await vi.advanceTimersByTimeAsync(1);
    expect(save).toHaveBeenCalledExactlyOnceWith(2);
    expect(stateOf(autosave)).toBe("saved");
  });

  it("flush: nothing to do when saved", async () => {
    const save = vi.fn(() => Promise.resolve());
    const { autosave } = setup(save);
    expect(await autosave.flush()).toBe(true);
    expect(save).not.toHaveBeenCalled();
  });

  it("a change during a save is saved again afterwards", async () => {
    const first = deferred();
    const save = vi.fn().mockReturnValueOnce(first.promise).mockResolvedValue(undefined);
    const { autosave, setValue } = setup(save);
    setValue(1);
    autosave.markDirty();
    const flushed = autosave.flush();
    expect(stateOf(autosave)).toBe("saving");
    setValue(2);
    first.resolve();
    expect(await flushed).toBe(false);
    expect(stateOf(autosave)).toBe("dirty");
    await vi.advanceTimersByTimeAsync(1000);
    expect(save).toHaveBeenLastCalledWith(2);
    expect(stateOf(autosave)).toBe("saved");
  });

  it("one save at a time: a flush during a save retries later", async () => {
    const first = deferred();
    const save = vi.fn().mockReturnValueOnce(first.promise).mockResolvedValue(undefined);
    const { autosave, setValue } = setup(save);
    setValue(1);
    autosave.markDirty();
    void autosave.flush();
    expect(await autosave.flush()).toBe(false);
    expect(save).toHaveBeenCalledTimes(1);
    first.resolve();
    await vi.advanceTimersByTimeAsync(300);
    expect(stateOf(autosave)).toBe("saved");
  });

  it("a failed save is reported", async () => {
    const save = vi.fn(() => Promise.reject(new Error("down")));
    const onError = vi.fn();
    const value = createMemo(() => 1);
    const autosave = createRoot(() => useAutosave({ current: value, save, delay: 1000, onError }));
    autosave.markDirty();
    expect(await autosave.flush()).toBe(false);
    expect(stateOf(autosave)).toBe("error");
    expect(onError).toHaveBeenCalledOnce();
  });

  it("unsaved changes are sent when the owner is disposed", () => {
    const save = vi.fn(() => Promise.resolve());
    const { autosave, setValue, dispose } = setup(save);
    setValue(3);
    autosave.markDirty();
    dispose();
    expect(save).toHaveBeenCalledExactlyOnceWith(3);
  });
});
