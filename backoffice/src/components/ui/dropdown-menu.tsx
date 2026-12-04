import { DropdownMenu as K } from "@kobalte/core/dropdown-menu";
import { ChevronRight } from "@lucide/solid";
import { omit, type ParentProps } from "solid-js";
import { cn } from "@/lib/utils";

export const DropdownMenu = K;
export const DropdownMenuTrigger = K.Trigger;
export const DropdownMenuSub = K.Sub;

const surface =
  "z-50 min-w-44 rounded-md border border-border bg-panel-2 p-1 text-[13px] shadow-xl data-[expanded]:animate-in data-[expanded]:fade-in-0 data-[closed]:animate-out data-[closed]:fade-out-0";

export function DropdownMenuContent(props: ParentProps<{ class?: string }>) {
  return (
    <K.Portal>
      <K.Content class={cn(surface, props.class)}>{props.children}</K.Content>
    </K.Portal>
  );
}

const item =
  "relative flex cursor-default select-none items-center gap-2 rounded-sm px-2 py-1.5 outline-none data-[highlighted]:bg-accent data-[disabled]:pointer-events-none data-[disabled]:opacity-40 [&_svg]:size-4 [&_svg]:text-muted-foreground";

export function DropdownMenuItem(props: ParentProps<{ class?: string; onSelect?: () => void; disabled?: boolean; destructive?: boolean }>) {
  const r = omit(props, "class", "destructive");
  return <K.Item class={cn(item, props.destructive && "text-destructive [&_svg]:text-destructive", props.class)} {...r} />;
}

export function DropdownMenuLabel(props: ParentProps) {
  return (
    <K.Group>
      <K.GroupLabel class="px-2 py-1 text-[11px] uppercase tracking-wide text-muted-foreground">{props.children}</K.GroupLabel>
    </K.Group>
  );
}

export function DropdownMenuSeparator() {
  return <K.Separator class="-mx-1 my-1 h-px bg-border" />;
}

export function DropdownMenuSubTrigger(props: ParentProps) {
  return (
    <K.SubTrigger class={cn(item, "data-[expanded]:bg-accent")}>
      {props.children}
      <ChevronRight class="ml-auto" />
    </K.SubTrigger>
  );
}

export function DropdownMenuSubContent(props: ParentProps<{ class?: string }>) {
  return (
    <K.Portal>
      <K.SubContent class={cn(surface, props.class)}>{props.children}</K.SubContent>
    </K.Portal>
  );
}

export const DropdownMenuRadioGroup = K.RadioGroup;

export function DropdownMenuRadioItem(props: ParentProps<{ value: string; class?: string }>) {
  return (
    <K.RadioItem value={props.value} class={cn(item, "pl-7", props.class)}>
      <K.ItemIndicator class="absolute left-2 inline-flex items-center">
        <span class="size-1.5 rounded-full bg-primary" />
      </K.ItemIndicator>
      {props.children}
    </K.RadioItem>
  );
}

export function DropdownMenuCheckboxItem(props: ParentProps<{ checked: boolean; onChange: (v: boolean) => void; class?: string }>) {
  return (
    <K.CheckboxItem checked={props.checked} onChange={props.onChange} closeOnSelect={false} class={cn(item, "pl-7", props.class)}>
      <K.ItemIndicator class="absolute left-2 inline-flex items-center">
        <span class="size-1.5 rounded-full bg-primary" />
      </K.ItemIndicator>
      {props.children}
    </K.CheckboxItem>
  );
}
