import { captureArtifact, expectNoDiagnostics } from "@solidjs/diagnostics";
import { render, screen } from "@solidjs/testing-library";
import { QueryClient, QueryClientProvider } from "@tanstack/solid-query";
import { flush } from "solid-js";
import { describe, expect, it } from "vitest";
import { meKey } from "@/api/account";
import type { User } from "@/api/client";
import { AdminPage } from "./AdminPage";

const user = (over: Partial<User> = {}): User =>
  ({
    id: 1,
    email: "ada@example.org",
    first_name: "Ada",
    last_name: "Lovelace",
    public_first_name: "Ada",
    public_last_name: "Lovelace",
    public_display: "both",
    public_email: null,
    ...over,
  }) as unknown as User;

function setup() {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false, staleTime: Infinity } } });
  client.setQueryData(meKey, user());
  render(() => (
    <QueryClientProvider client={client}>
      <AdminPage />
    </QueryClientProvider>
  ));
  flush();
  return client;
}

describe("AdminPage", () => {
  it("the form follows the account when it reloads, in the same flush (no relay through an effect)", async () => {
    const client = setup();
    const display = screen.getByLabelText("Displayed name") as HTMLSelectElement;
    expect((screen.getByLabelText("Public first name") as HTMLInputElement).value).toBe("Ada");
    // What a save does: the account is reloaded with new values (here, another display).
    const { artifact } = await captureArtifact(() => {
      client.setQueryData(meKey, user({ public_display: "first", public_first_name: "Augusta" }));
    });
    expect((screen.getByLabelText("Public first name") as HTMLInputElement).value).toBe("Augusta");
    expect(display.value).toBe("first");
    // The form equals the account: nothing to save.
    expect(screen.queryByRole("button", { name: /save/i })?.hasAttribute("disabled") ?? true).toBe(true);
    expectNoDiagnostics(artifact);
  });

  it("what is typed is kept until the account changes", () => {
    setup();
    const first = screen.getByLabelText("Public first name") as HTMLInputElement;
    first.value = "Augusta";
    first.dispatchEvent(new InputEvent("input", { bubbles: true }));
    flush();
    expect(first.value).toBe("Augusta");
    expect(screen.getByRole("button", { name: /save/i })).not.toBeDisabled();
  });
});
