/** Building blocks shared by the photo and collection inspectors: sections, labelled fields, save state. */
import { Check, Loader2 } from "@lucide/solid";
import { createSignal, Show } from "solid-js";
import { errorMessage } from "@/api/client";
import { Label } from "@/components/ui/input";
import { notify } from "@/components/ui/toast";
import { cn, aria } from "@/lib/utils";
import type { JSX } from "@solidjs/web";

export function Section(props: { title: string; children: JSX.Element }) {
  const [open, setOpen] = createSignal(true);
  return (
    <section class="border-b border-border px-4 py-3">
      <button
        class="mb-2 flex w-full items-center gap-1 text-[11px] font-medium uppercase tracking-wider text-muted-foreground hover:text-foreground"
        onClick={() => setOpen(!open())}
        aria-expanded={aria(open())}
      >
        <span class={cn("text-[9px] transition-transform", open() ? "rotate-90" : "")}>▶</span> {props.title}
      </button>
      <Show when={open()}>
        <div class="space-y-2.5">{props.children}</div>
      </Show>
    </section>
  );
}

export function Field(props: { label: string; children: JSX.Element; for?: string; top?: boolean }) {
  return (
    <div class={cn("grid grid-cols-[84px_minmax(0,1fr)] gap-x-2", props.top ? "items-start" : "items-center")}>
      <Label for={props.for} class={cn("text-right", props.top && "pt-1.5")}>
        {props.label}
      </Label>
      <div class="min-w-0">{props.children}</div>
    </div>
  );
}

/** Value shared by every item, or `undefined` if they differ. */
export function common<T, K>(items: T[], pick: (t: T) => K): K | undefined {
  const [head] = items;
  if (head === undefined) return undefined;
  const first = pick(head);
  return items.every((i) => pick(i) === first) ? first : undefined;
}

export function useSaver() {
  const [state, setState] = createSignal<"idle" | "saving" | "saved">("idle");
  let timer: ReturnType<typeof setTimeout> | undefined;
  const save = async (fn: () => Promise<unknown>) => {
    setState("saving");
    try {
      await fn();
      setState("saved");
      clearTimeout(timer);
      timer = setTimeout(() => setState("idle"), 1500);
    } catch (e) {
      setState("idle");
      notify(errorMessage(e), "error");
    }
  };
  return { state, save };
}

export function SaveState(props: { state: "idle" | "saving" | "saved" }) {
  return (
    <span class="ml-auto flex items-center gap-1 text-[11px] text-muted-foreground" aria-live="polite">
      <Show when={props.state === "saving"}>
        <Loader2 class="size-3 animate-spin" /> Saving…
      </Show>
      <Show when={props.state === "saved"}>
        <Check class="size-3 text-emerald-500" /> Saved
      </Show>
    </span>
  );
}

// ---------------------------------------------------------------------------
