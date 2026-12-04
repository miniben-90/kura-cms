import { children, createEffect, omit } from "solid-js";
import { cn } from "@/lib/utils";
import type { JSX } from "@solidjs/web";

const field =
  "w-full rounded-md border border-border bg-background px-2.5 text-[13px] text-foreground placeholder:text-muted-foreground transition-colors focus-visible:border-ring focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring disabled:opacity-50";

export function Input(props: JSX.InputHTMLAttributes<HTMLInputElement>) {
  const rest = omit(props, "class");
  return <input class={cn(field, "h-8", props.class)} {...rest} />;
}

export function Textarea(props: JSX.TextareaHTMLAttributes<HTMLTextAreaElement>) {
  const rest = omit(props, "class");
  return <textarea class={cn(field, "min-h-16 resize-y py-1.5", props.class)} {...rest} />;
}

/**
 * Styled native `<select>`: accessible, light, and reliable on mobile.
 * The value is (re)applied **after** the `<option>`s are rendered: with Solid, a `value` set before the options
 * exist is lost and the menu would show the first option instead of the right one.
 */
export function Select(props: JSX.SelectHTMLAttributes<HTMLSelectElement>) {
  const rest = omit(props, "class", "children", "value");
  let el!: HTMLSelectElement;
  const options = children(() => props.children);
  createEffect(
    // A new array each time: the value is re-applied when the option list changes too, not only the value.
    () => [options(), props.value === undefined ? "" : String(props.value)] as const,
    ([, wanted]) => {
      if (el.value !== wanted) el.value = wanted;
    },
  );
  return (
    <select ref={el} class={cn(field, "h-8 appearance-none bg-[length:12px] pr-7", props.class)} {...rest}>
      {options()}
    </select>
  );
}

export function Label(props: JSX.LabelHTMLAttributes<HTMLLabelElement>) {
  const rest = omit(props, "class");
  return <label class={cn("text-xs text-muted-foreground", props.class)} {...rest} />;
}
