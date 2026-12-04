import { ChevronRight } from "@lucide/solid";
import { Show } from "solid-js";
import type { Visibility } from "@/api/client";
import { cn, aria } from "@/lib/utils";
import { libraryDnd, type Payload } from "./dnd";
import { droppedFiles, hasFiles } from "./filedrop";
import type { JSX } from "@solidjs/web";
import { appHref } from "@/lib/path";

/** What an album row knows about its place in the tree: used by drag and drop. */
interface RowDnd {
  id: number;
  type: "set" | "standard";
  parentId: number | null;
  nextSibling: number | null;
  group: Visibility;
  payload: () => Payload;
}

export type DropMark = "before" | "after" | "inside" | null;

export function Row(props: {
  href: string;
  active: boolean;
  icon: JSX.Element;
  label: string;
  depth?: number;
  count?: number;
  open?: boolean;
  onToggle?: () => void;
  muted?: boolean;
  dnd?: RowDnd;
  drop?: DropMark;
  dimmed?: boolean;
  fileOver?: boolean;
  /** Drop target of items taken out of the trash (restore). */
  restoreDrop?: boolean;
  onFileOver?: (over: boolean) => void;
  onFiles?: (files: File[], folders: number) => void;
}) {
  const acceptsFiles = () => props.dnd?.type === "standard" && !!props.onFiles;
  const inside = () => props.drop === "inside" || props.fileOver;
  return (
    <div
      class={cn(
        "group relative flex items-center rounded-md",
        props.dimmed && "opacity-40",
        inside() && "bg-primary/15 ring-2 ring-primary/80",
      )}
      style={{ "padding-left": `${(props.depth ?? 0) * 12}px` }}
      data-album-row={props.dnd?.id}
      data-album-type={props.dnd?.type}
      data-parent={props.dnd ? (props.dnd.parentId ?? "") : undefined}
      data-next-sibling={props.dnd ? (props.dnd.nextSibling ?? "") : undefined}
      data-group={props.dnd?.group}
      data-restore-drop={props.restoreDrop ? "" : undefined}
      onPointerDown={(e) => props.dnd && libraryDnd.begin(e, props.dnd.payload)}
      onDragStart={(e) => e.preventDefault()}
      onDragOver={(e) => {
        if (!acceptsFiles() || !hasFiles(e)) return;
        e.preventDefault();
        if (e.dataTransfer) e.dataTransfer.dropEffect = "copy";
        props.onFileOver?.(true);
      }}
      onDragLeave={() => props.onFileOver?.(false)}
      onDrop={(e) => {
        if (!acceptsFiles() || !hasFiles(e) || !e.dataTransfer) return;
        e.preventDefault();
        e.stopPropagation();
        props.onFileOver?.(false);
        const { files, folders } = droppedFiles(e.dataTransfer);
        props.onFiles?.(files, folders);
      }}
    >
      <Show when={props.drop === "before" || props.drop === "after"}>
        <span
          data-drop-indicator={props.drop}
          class={cn(
            "pointer-events-none absolute inset-x-1 z-10 h-[3px] rounded-full bg-primary shadow-[0_0_6px_var(--primary)]",
            props.drop === "before" ? "-top-[2px]" : "-bottom-[2px]",
          )}
        />
      </Show>
      <Show when={props.onToggle} fallback={<span class="w-4 shrink-0" />}>
        <button
          class="flex h-6 w-4 shrink-0 items-center justify-center text-muted-foreground hover:text-foreground"
          onClick={() => props.onToggle?.()}
          aria-label={props.open ? "Collapse" : "Expand"}
          aria-expanded={aria(props.open)}
        >
          <span class={cn("inline-flex transition-transform", props.open && "rotate-90")}>
            <ChevronRight class="size-3" />
          </span>
        </button>
      </Show>
      <a
        href={appHref(props.href)}
        draggable="false"
        class={cn(
          "flex min-w-0 flex-1 items-center gap-2 rounded-md px-2 py-1 text-[13px] transition-colors",
          props.active
            ? "font-semibold text-foreground"
            : props.muted
              ? "text-muted-foreground"
              : "text-foreground/80 hover:text-foreground",
          "hover:bg-accent/50",
        )}
        aria-current={props.active ? "page" : undefined}
      >
        <span
          class={cn(
            "flex size-4 shrink-0 items-center justify-center [&_svg]:size-4",
            props.active ? "text-primary" : "text-muted-foreground",
          )}
        >
          {props.icon}
        </span>
        <span class="truncate">{props.label}</span>
        <Show when={props.count !== undefined}>
          <span class="ml-auto pl-1 text-[11px] font-normal text-muted-foreground">{props.count}</span>
        </Show>
      </a>
    </div>
  );
}

export function Heading(props: { label: string; open: boolean; onToggle: () => void }) {
  return (
    <button
      class="mt-4 flex w-full items-center gap-1 px-2 py-1 text-[11px] font-medium uppercase tracking-wider text-muted-foreground hover:text-foreground"
      onClick={() => props.onToggle()}
      aria-expanded={aria(props.open)}
    >
      <span class={cn("inline-flex transition-transform", props.open && "rotate-90")}>
        <ChevronRight class="size-3" />
      </span>
      {props.label}
    </button>
  );
}
