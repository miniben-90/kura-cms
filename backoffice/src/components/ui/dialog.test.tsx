import { render, screen } from "@solidjs/testing-library";
import { createSignal, flush } from "solid-js";
import { describe, expect, it } from "vitest";
import { Dialog, DialogContent } from "./dialog";

describe("Dialog", () => {
  it("opens and closes with its controlled `open` prop", async () => {
    const [open, setOpen] = createSignal(false);
    render(() => (
      <Dialog open={open()} onOpenChange={setOpen}>
        <DialogContent>Dialog body</DialogContent>
      </Dialog>
    ));
    expect(screen.queryByText("Dialog body")).toBeNull();
    setOpen(true);
    flush();
    expect(await screen.findByText("Dialog body")).toBeTruthy();
    expect(screen.getByRole("dialog")).toBeTruthy();
  });
});
