import { createSignal } from "solid-js";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { Input, Label } from "@/components/ui/input";
import { isoToLocalInput, localInputToIso } from "./status";

/** Publication: right away, or at a chosen date (the text then only appears at that date). */
export function PublishDialog(props: {
  open: boolean;
  onOpenChange: (o: boolean) => void;
  current: string | null | undefined;
  busy: boolean;
  alreadyPublished: boolean;
  onPublish: (publishedAt: string | null) => void;
}) {
  const [when, setWhen] = createSignal("");
  return (
    <Dialog
      open={props.open}
      onOpenChange={(o) => {
        if (o) setWhen(props.alreadyPublished ? "" : isoToLocalInput(props.current));
        props.onOpenChange(o);
      }}
    >
      <DialogContent class="max-w-md">
        <DialogHeader>
          <DialogTitle>{props.alreadyPublished ? "Publish the changes" : "Publish this text"}</DialogTitle>
          <DialogDescription>The text will be visible on your site as you see it in the editor.</DialogDescription>
        </DialogHeader>
        <div class="space-y-2 p-4">
          {!props.alreadyPublished && (
            <>
              <Label for="publish-at">Publication date (optional)</Label>
              <Input id="publish-at" type="datetime-local" value={when()} onInput={(e) => setWhen(e.currentTarget.value)} />
              <p class="text-xs text-muted-foreground">Leave empty to publish now. A future date schedules the publication.</p>
            </>
          )}
        </div>
        <DialogFooter>
          <Button variant="secondary" onClick={() => props.onOpenChange(false)}>
            Cancel
          </Button>
          <Button disabled={props.busy} onClick={() => props.onPublish(props.alreadyPublished ? null : localInputToIso(when()))}>
            {props.busy ? "Publishing…" : "Publish"}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
