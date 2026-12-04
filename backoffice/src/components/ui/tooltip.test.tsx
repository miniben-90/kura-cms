import { render, screen } from "@solidjs/testing-library";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { Tip } from "./tooltip";

describe("Tip", () => {
  it("lets the click through to the wrapped button", async () => {
    const onClick = vi.fn();
    render(() => (
      <Tip label="New collection">
        <button type="button" onClick={onClick} aria-label="New collection">
          +
        </button>
      </Tip>
    ));
    await userEvent.click(screen.getByRole("button", { name: "New collection" }));
    expect(onClick).toHaveBeenCalledTimes(1);
  });
});
