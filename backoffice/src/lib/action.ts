import { createSignal } from "solid-js";
import { errorMessage } from "@/api/client";
import { notify } from "@/components/ui/toast";

/**
 * Asynchronous actions of a screen: `busy()` while one runs (to disable the buttons), a toast on success
 * (if a message is given) and on failure. `run` resolves to `true` when the action succeeded.
 */
export function useAsyncAction() {
  const [busy, setBusy] = createSignal(false);
  const run = async (fn: () => Promise<unknown>, success?: string): Promise<boolean> => {
    setBusy(true);
    try {
      await fn();
      if (success) notify(success);
      return true;
    } catch (e) {
      notify(errorMessage(e), "error");
      return false;
    } finally {
      setBusy(false);
    }
  };
  return { busy, run };
}
