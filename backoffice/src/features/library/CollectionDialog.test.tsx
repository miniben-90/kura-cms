import { render, screen } from "@solidjs/testing-library";
import { createSignal, flush } from "solid-js";
import { describe, expect, it } from "vitest";
import { CollectionDialog } from "./CollectionDialog";

describe("CollectionDialog", () => {
  it("opens when `open` becomes true", async () => {
    const [open, setOpen] = createSignal(false);
    render(() => (
      <CollectionDialog
        open={open()}
        onOpenChange={setOpen}
        tree={[]}
        categories={[]}
        recentTags={[]}
        defaultVisibility="private"
        defaultParent={null}
        busy={false}
        error={null}
        onSubmit={() => {}}
      />
    ));
    setOpen(true);
    flush();
    expect(await screen.findByText("New collection", {}, { timeout: 2000 })).toBeTruthy();
  });
});
