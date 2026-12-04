import { Info, Trash2, X } from "@lucide/solid";
import { Show } from "solid-js";
import { Button } from "@/components/ui/button";

/**
 * Bottom bar of the touch selection mode (started by a long press on a photo, `docs/BACKOFFICE.md`, "Small screens"),
 * in place of the usual one: leave, count, select all, details, delete. The other actions are in the toolbar's Edit menu.
 */
export function SelectionBar(props: {
  count: number;
  total: number;
  onClear: () => void;
  onSelectAll: () => void;
  /** Below the desktop width: the inspector in a sheet. */
  onDetails?: () => void;
  onDelete: () => void;
}) {
  return (
    <div
      class="flex h-[54px] shrink-0 items-center gap-2 border-t border-border bg-panel px-2"
      role="toolbar"
      aria-label="Selection"
      data-testid="selection-bar"
    >
      <Button variant="ghost" size="sm" class="size-10 p-0" aria-label="Leave the selection" onClick={() => props.onClear()}>
        <X class="size-5" />
      </Button>
      <span class="text-[15px] font-medium" aria-live="polite" data-testid="selection-count">
        {props.count} selected
      </span>
      <Show when={props.count < props.total}>
        <button type="button" class="h-10 px-1 text-[13px] text-muted-foreground hover:text-foreground" onClick={() => props.onSelectAll()}>
          Select all
        </button>
      </Show>
      <div class="ml-auto flex gap-1">
        <Show when={props.onDetails}>
          {(open) => (
            <Button variant="secondary" size="sm" class="h-10" onClick={() => open()()}>
              <Info class="size-4" /> Details
            </Button>
          )}
        </Show>
        <Button
          variant="secondary"
          size="sm"
          class="size-10 p-0 text-destructive"
          aria-label="Delete"
          title="Delete"
          onClick={() => props.onDelete()}
        >
          <Trash2 class="size-4" />
        </Button>
      </div>
    </div>
  );
}
