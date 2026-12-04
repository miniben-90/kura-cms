import { render, screen } from "@solidjs/testing-library";
import { QueryClient, QueryClientProvider } from "@tanstack/solid-query";
import { flush } from "solid-js";
import { describe, expect, it } from "vitest";
import { ImportDialog } from "./ImportDialog";

/** Files chosen in the browser's picker (`change` of the file input). */
function choose(files: File[]) {
  const input = screen.getByTestId("file-input") as HTMLInputElement;
  Object.defineProperty(input, "files", { value: files, configurable: true });
  input.dispatchEvent(new Event("change", { bubbles: true }));
  flush();
}

describe("ImportDialog", () => {
  // Regression (03/12/2026): the list was keyed by `lastModified` (two files of the same date collided) and read `f.name`
  // on an accessor, which showed the accessor function's name ("bound …") instead of the file's.
  it("lists each chosen file by name, even two of the same date, and removes the right one", () => {
    const client = new QueryClient({ defaultOptions: { queries: { retry: false, staleTime: Infinity } } });
    client.setQueryData(["setting", "import.visibility"], "private");
    render(() => (
      <QueryClientProvider client={client}>
        <ImportDialog open onOpenChange={() => {}} />
      </QueryClientProvider>
    ));
    flush();
    const sameDate = 1_700_000_000_000;
    choose([
      new File(["a"], "andromede.jpg", { type: "image/jpeg", lastModified: sameDate }),
      new File(["bb"], "orion.jpg", { type: "image/jpeg", lastModified: sameDate }),
    ]);
    const list = screen.getByRole("list", { name: "Files" });
    expect(list.textContent).toContain("andromede.jpg");
    expect(list.textContent).toContain("orion.jpg");
    expect(list.querySelectorAll("li")).toHaveLength(2);

    screen.getByRole("button", { name: "Remove andromede.jpg" }).click();
    flush();
    expect(list.textContent).not.toContain("andromede.jpg");
    expect(list.textContent).toContain("orion.jpg");
  });
});
