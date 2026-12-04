import { createSignal, onCleanup } from "solid-js";

export type SaveState = "saved" | "dirty" | "saving" | "error";

/** Wait before retrying while a save is still running. */
const RETRY_DELAY = 300;

/**
 * Autosave of a value edited in place (the text editor's document): `markDirty()` after each change saves `current()`
 * once changes stop for `delay` ms; `flush()` saves now (Ctrl+S, before publishing). One save at a time: a value
 * changed during a save is saved again afterwards. Unsaved changes are sent once more when the owner is disposed.
 */
export function useAutosave<T>(options: {
  current: () => T;
  save: (value: T) => Promise<unknown>;
  delay: number;
  onSaved?: () => void;
  onError?: (error: unknown) => void;
}) {
  // The logic reads `status` (a plain variable): with Solid 2, a signal written in the same tick is only read back
  // after the batch is flushed. The signal is for the display.
  let status: SaveState = "saved";
  const [state, setSignal] = createSignal<SaveState>(status);
  const setState = (next: SaveState) => {
    status = next;
    setSignal(next);
  };
  let timer: ReturnType<typeof setTimeout> | undefined;
  let inFlight = false;

  const schedule = (ms: number) => {
    clearTimeout(timer);
    timer = setTimeout(() => void flush(), ms);
  };

  /** Saves now if needed; resolves to `true` when what is shown is saved. */
  const flush = async (): Promise<boolean> => {
    clearTimeout(timer);
    if (inFlight) {
      schedule(RETRY_DELAY);
      return false;
    }
    if (status === "saved") return true;
    inFlight = true;
    setState("saving");
    const sent = options.current();
    try {
      await options.save(sent);
      inFlight = false;
      const upToDate = options.current() === sent;
      setState(upToDate ? "saved" : "dirty");
      if (!upToDate) schedule(options.delay);
      options.onSaved?.();
      return upToDate;
    } catch (e) {
      inFlight = false;
      setState("error");
      options.onError?.(e);
      return false;
    }
  };

  const markDirty = () => {
    setState("dirty");
    schedule(options.delay);
  };

  onCleanup(() => {
    clearTimeout(timer);
    if (status !== "saved" && !inFlight) void options.save(options.current()).catch(() => undefined);
  });

  return { state, flush, markDirty };
}
