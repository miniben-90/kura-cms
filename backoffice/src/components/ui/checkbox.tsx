import { Checkbox as K } from "@kobalte/core/checkbox";
import { Check } from "@lucide/solid";
import type { JSX } from "@solidjs/web";
import { cn } from "@/lib/utils";

export function Checkbox(props: { checked: boolean; onChange: (v: boolean) => void; children: JSX.Element; class?: string }) {
  // `relative`: Kobalte's hidden native input is absolutely positioned; without a positioned ancestor it escapes the
  // scrolling `<main>` and lengthens the whole document (a second scroll bar, the page header scrolling away).
  return (
    <K checked={props.checked} onChange={props.onChange} class={cn("relative", props.class ?? "flex items-center gap-2")}>
      <K.Input />
      <K.Control class="flex size-4 items-center justify-center rounded-sm border border-border bg-background data-[checked]:border-primary data-[checked]:bg-primary">
        <K.Indicator>
          <Check class="size-3 text-primary-foreground" />
        </K.Indicator>
      </K.Control>
      <K.Label class="cursor-pointer text-[13px]">{props.children}</K.Label>
    </K>
  );
}
