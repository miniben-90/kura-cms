import { render, screen } from "@solidjs/testing-library";
import { QueryClient, QueryClientProvider } from "@tanstack/solid-query";
import { flush } from "solid-js";
import { describe, expect, it } from "vitest";
import type { ApiToken } from "@/api/client";
import { sk } from "../queries";
import { TokensPage } from "./TokensPage";

const token = (id: number, name: string): ApiToken =>
  ({ id, name, scope: "read", created_at: "2026-12-01T10:00:00Z", last_used_at: null, expires_at: null }) as ApiToken;

describe("TokensPage", () => {
  // Regression (03/12/2026): the rows of a keyed <For> receive an accessor; `t.name` was the accessor function's own name
  // ("bound …"), shown in the list and in the Revoke button's label.
  it("lists each token under its own name", () => {
    const client = new QueryClient({ defaultOptions: { queries: { retry: false, staleTime: Infinity } } });
    client.setQueryData(sk.tokens, [token(1, "backup-e2e"), token(2, "deploy")]);
    render(() => (
      <QueryClientProvider client={client}>
        <TokensPage />
      </QueryClientProvider>
    ));
    flush();
    expect(screen.getByText("backup-e2e")).toBeInTheDocument();
    expect(screen.getByText("deploy")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Revoke backup-e2e" })).toBeInTheDocument();
    expect(screen.queryByText(/^bound /)).toBeNull();
  });
});
