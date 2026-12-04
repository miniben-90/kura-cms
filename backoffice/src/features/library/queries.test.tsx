import { render } from "@solidjs/testing-library";
import { QueryClient, QueryClientProvider, useQueryClient } from "@tanstack/solid-query";
import { createMemo, createSignal } from "solid-js";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { defaultUi } from "./model";
import { albumQuery, photosKey } from "./queries";

/**
 * Regression: two calls to `albumQuery` share the same cache key as long as their ids are equal
 * (the open album, and the inspected album when nothing is selected). TanStack Query calls back the last function
 * registered for a key: if it read the id late, refreshing the "Deep Sky" key
 * fetched "M42" and the screen showed one album in place of the other.
 */
describe("albumQuery: the id is frozen in the query", () => {
  const calls: string[] = [];
  beforeEach(() => {
    calls.length = 0;
    vi.stubGlobal(
      "fetch",
      vi.fn(async (url: string) => {
        calls.push(url);
        const id = Number(url.split("/").pop());
        return new Response(JSON.stringify({ id, title: `Album ${id}` }), { status: 200, headers: { "Content-Type": "application/json" } });
      }),
    );
  });
  afterEach(() => vi.unstubAllGlobals());

  it("refreshing a key never fetches another key's id", async () => {
    const opened = createMemo(() => 1);
    const [inspected, setInspected] = createSignal<number | null>(1);
    let qc!: QueryClient;
    function Probe() {
      qc = useQueryClient();
      albumQuery(opened);
      albumQuery(inspected);
      return null;
    }
    render(() => (
      <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
        <Probe />
      </QueryClientProvider>
    ));
    await vi.waitFor(() => expect(qc.getQueryData(["album", 1])).toMatchObject({ id: 1 }));

    setInspected(3); // a card is selected: the inspector switches to another album
    await vi.waitFor(() => expect(qc.getQueryData(["album", 3])).toMatchObject({ id: 3 }));
    calls.length = 0;
    await qc.invalidateQueries({ queryKey: ["album"] });
    await vi.waitFor(() => expect(calls.length).toBeGreaterThan(0));

    expect(qc.getQueryData(["album", 1])).toMatchObject({ id: 1, title: "Album 1" });
    expect(qc.getQueryData(["album", 3])).toMatchObject({ id: 3, title: "Album 3" });
    expect(calls.filter((u) => u.endsWith("/albums/3")).length).toBeLessThanOrEqual(1);
    expect(calls.some((u) => u.endsWith("/albums/1"))).toBe(true);
  });
});

/**
 * Regression: the date of the last import (a query of its own, landing after the photos one) was part of every view's
 * key, so its arrival changed the key of the view shown and page 1 was fetched twice at each load of the Library.
 */
describe("photosKey: the last import only keys its own view", () => {
  it("ignores the last import outside the last-import view", () => {
    const all = { kind: "all" } as const;
    expect(photosKey(all, defaultUi, "2026-11-30T10:00:00Z", undefined)).toEqual(photosKey(all, defaultUi, undefined, undefined));
  });

  it("keys the last-import view on it", () => {
    const last = { kind: "last-import" } as const;
    expect(photosKey(last, defaultUi, "2026-11-30T10:00:00Z", undefined)).not.toEqual(photosKey(last, defaultUi, undefined, undefined));
  });
});
