import { createRoot } from "solid-js";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { createDebounced } from "./debounce";

describe("createDebounced", () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => vi.useRealTimers());

  it("only runs the last call, after the pause", () => {
    const fn = vi.fn();
    createRoot((dispose) => {
      const call = createDebounced(fn, 300);
      call("a");
      vi.advanceTimersByTime(200);
      call("b");
      vi.advanceTimersByTime(299);
      expect(fn).not.toHaveBeenCalled();
      vi.advanceTimersByTime(1);
      expect(fn).toHaveBeenCalledExactlyOnceWith("b");
      dispose();
    });
  });

  it("drops a pending call when its owner is disposed", () => {
    const fn = vi.fn();
    createRoot((dispose) => {
      createDebounced(fn, 300)("a");
      dispose();
    });
    vi.advanceTimersByTime(1000);
    expect(fn).not.toHaveBeenCalled();
  });
});
