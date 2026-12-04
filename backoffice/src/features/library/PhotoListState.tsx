import { Images, Upload } from "@lucide/solid";
import { Show, type ParentProps } from "solid-js";
import { errorMessage } from "@/api/client";
import { Button } from "@/components/ui/button";

/** What a photo query exposes for its states (error, first load). */
interface PhotoQueryState {
  isError: boolean;
  error: unknown;
  isPending: boolean;
  fetchStatus: string;
  refetch: () => unknown;
}

/** States of the photo list around the grid (its children): error with retry, first load, empty list. */
export function PhotoListState(
  props: ParentProps<{
    query: PhotoQueryState;
    empty: boolean;
    emptyMessage: string;
    /** Offer to import photos when the list is empty (not when a filter empties it). */
    canImport: boolean;
    onImport: () => void;
  }>,
) {
  return (
    <Show
      when={!props.query.isError}
      fallback={
        <div class="p-8 text-center">
          <p class="text-destructive">{errorMessage(props.query.error)}</p>
          <Button class="mt-3" variant="secondary" onClick={() => props.query.refetch()}>
            Retry
          </Button>
        </div>
      }
    >
      <Show
        when={!props.query.isPending || props.query.fetchStatus === "idle"}
        fallback={<p class="p-8 text-center text-muted-foreground">Loading…</p>}
      >
        <Show
          when={!props.empty}
          fallback={
            <div class="flex h-full flex-col items-center justify-center gap-3 text-center text-muted-foreground">
              <Images class="size-10 opacity-40" />
              <p>{props.emptyMessage}</p>
              <Show when={props.canImport}>
                <Button onClick={() => props.onImport()}>
                  <Upload /> Import content
                </Button>
              </Show>
            </div>
          }
        >
          {props.children}
        </Show>
      </Show>
    </Show>
  );
}
