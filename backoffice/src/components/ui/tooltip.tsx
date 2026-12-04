import { Tooltip as K } from "@kobalte/core/tooltip";
import type { ParentProps } from "solid-js";
import type { JSX } from "@solidjs/web";

/** Tooltip: `<Tip label="Favorites"><button/></Tip>`. */
export function Tip(props: ParentProps<{ label: JSX.Element; placement?: "top" | "bottom" | "left" | "right" }>) {
  return (
    <K openDelay={350} closeDelay={0} placement={props.placement ?? "top"} gutter={6}>
      <K.Trigger as="span" class="inline-flex">
        {props.children}
      </K.Trigger>
      <K.Portal>
        <K.Content class="z-[60] rounded-md border border-border bg-panel-2 px-2 py-1 text-xs shadow-lg data-[expanded]:animate-in data-[expanded]:fade-in-0">
          {props.label}
        </K.Content>
      </K.Portal>
    </K>
  );
}
