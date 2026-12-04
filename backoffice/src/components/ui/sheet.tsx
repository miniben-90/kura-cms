import { Dialog as K } from "@kobalte/core/dialog";
import { X } from "@lucide/solid";
import type { ParentProps } from "solid-js";
import { cn } from "@/lib/utils";

/** Panel sliding in from an edge of the screen (menus and panels of small screens); a modal dialog underneath. */
export const Sheet = K;

const SIDES = {
  left: "inset-y-0 left-0 h-full w-[min(85vw,320px)] border-r data-[expanded]:slide-in-from-left data-[closed]:slide-out-to-left",
  right: "inset-y-0 right-0 h-full w-[min(90vw,360px)] border-l data-[expanded]:slide-in-from-right data-[closed]:slide-out-to-right",
  bottom: "inset-x-0 bottom-0 max-h-[85vh] rounded-t-xl border-t data-[expanded]:slide-in-from-bottom data-[closed]:slide-out-to-bottom",
} as const;

/** Content of a sheet: a title bar with a close button, then the children (scrolling). */
export function SheetContent(props: ParentProps<{ side?: keyof typeof SIDES; title: string; class?: string }>) {
  return (
    <K.Portal>
      <K.Overlay class="fixed inset-0 z-50 bg-black/60 data-[expanded]:animate-in data-[expanded]:fade-in-0 data-[closed]:animate-out data-[closed]:fade-out-0" />
      <K.Content
        class={cn(
          "fixed z-50 flex flex-col border-border bg-panel shadow-2xl outline-none data-[expanded]:animate-in data-[closed]:animate-out",
          SIDES[props.side ?? "left"],
          props.class,
        )}
      >
        <div class="flex h-[54px] shrink-0 items-center border-b border-border pl-4 pr-2">
          <K.Title class="text-[15px] font-medium">{props.title}</K.Title>
          <K.CloseButton
            class="ml-auto flex size-10 items-center justify-center rounded-md text-muted-foreground hover:text-foreground"
            aria-label="Close"
          >
            <X class="size-5" />
          </K.CloseButton>
        </div>
        <div class="min-h-0 flex-1 overflow-y-auto">{props.children}</div>
      </K.Content>
    </K.Portal>
  );
}
