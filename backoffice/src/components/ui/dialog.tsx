import { Dialog as K } from "@kobalte/core/dialog";
import { X } from "@lucide/solid";
import { omit, type ParentProps } from "solid-js";
import { cn } from "@/lib/utils";
import type { JSX } from "@solidjs/web";

export const Dialog = K;
export const DialogTrigger = K.Trigger;

/**
 * Modal window: dimmed backdrop, centered content, closed with Escape, an outside click or a button. On a phone (below
 * `md`) it takes the whole screen, unless `compact` (a short confirmation stays a card).
 */
export function DialogContent(props: ParentProps<{ class?: string; hideClose?: boolean; compact?: boolean }>) {
  return (
    <K.Portal>
      <K.Overlay class="fixed inset-0 z-50 bg-black/60 data-[expanded]:animate-in data-[expanded]:fade-in-0 data-[closed]:animate-out data-[closed]:fade-out-0" />
      <div class={cn("fixed inset-0 z-50 flex items-start justify-center overflow-y-auto p-4 pt-[8vh]", !props.compact && "max-md:p-0")}>
        <K.Content
          class={cn(
            "relative w-full max-w-lg rounded-lg border border-border bg-panel shadow-2xl data-[expanded]:animate-in data-[expanded]:fade-in-0 data-[expanded]:zoom-in-95 data-[closed]:animate-out data-[closed]:fade-out-0",
            props.class,
            !props.compact && "max-md:min-h-full max-md:max-w-none max-md:rounded-none max-md:border-0",
          )}
        >
          {props.children}
          {!props.hideClose && (
            <K.CloseButton class="absolute right-3 top-3 rounded-sm p-1 text-muted-foreground hover:text-foreground" aria-label="Close">
              <X class="size-4" />
            </K.CloseButton>
          )}
        </K.Content>
      </div>
    </K.Portal>
  );
}

export function DialogHeader(props: JSX.HTMLAttributes<HTMLDivElement>) {
  const r = omit(props, "class");
  return <div class={cn("border-b border-border px-5 py-4", props.class)} {...r} />;
}

export function DialogTitle(props: ParentProps<{ class?: string }>) {
  return <K.Title class={cn("text-lg font-medium leading-tight", props.class)}>{props.children}</K.Title>;
}

export function DialogDescription(props: ParentProps<{ class?: string }>) {
  return <K.Description class={cn("mt-1 text-xs text-muted-foreground", props.class)}>{props.children}</K.Description>;
}

export function DialogFooter(props: JSX.HTMLAttributes<HTMLDivElement>) {
  const r = omit(props, "class");
  return <div class={cn("flex items-center justify-end gap-2 border-t border-border px-5 py-3", props.class)} {...r} />;
}
