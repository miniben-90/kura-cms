import { ArrowRight, Search, Trash2 } from "@lucide/solid";
import { createSignal, For, Show } from "solid-js";
import { errorMessage, type Redirect } from "@/api/client";
import { Loading, SettingsPage } from "@/components/settings-page";
import { Button } from "@/components/ui/button";
import { ConfirmDialog } from "@/components/ui/confirm-dialog";
import { Input, Select } from "@/components/ui/input";
import { notify } from "@/components/ui/toast";
import { useAsyncAction } from "@/lib/action";
import { formatDay } from "@/lib/dates";
import { createDebounced, SEARCH_DELAY } from "@/lib/debounce";
import { plural } from "@/lib/text";
import { REDIRECT_STATUSES, redirectError, sourceLabel } from "./logic";
import { redirectsQuery, useSiteActions } from "./queries";

export function RedirectsPage() {
  const site = useSiteActions();
  const { run } = useAsyncAction();
  const [page, setPage] = createSignal(1);
  const [q, setQ] = createSignal("");
  const [typed, setTyped] = createSignal("");
  const list = redirectsQuery(page, q);
  const [from, setFrom] = createSignal("");
  const [to, setTo] = createSignal("");
  const [status, setStatus] = createSignal("301");
  const [error, setError] = createSignal<string | null>(null);
  const [remove, setRemove] = createSignal<Redirect | null>(null);

  const applySearch = createDebounced((value: string) => {
    setPage(1);
    setQ(value);
  }, SEARCH_DELAY);
  const search = (value: string) => {
    setTyped(value);
    applySearch(value);
  };
  const create = async (e: Event) => {
    e.preventDefault();
    const problem = redirectError(from(), to());
    setError(problem);
    if (problem) return;
    try {
      await site.createRedirect({ from_path: from().trim(), to_path: to().trim(), status: Number(status()) });
      setFrom("");
      setTo("");
      notify("Redirect created");
    } catch (e) {
      setError(errorMessage(e));
    }
  };
  const doRemove = async () => {
    const r = remove();
    if (!r) return;
    await run(() => site.deleteRedirect(r.id), "Redirect deleted");
    setRemove(null);
  };

  return (
    <SettingsPage
      title="Redirects"
      intro="Send old addresses to the new ones, without losing search ranking or breaking shared links. They are created automatically when you change the address of a photo, an album or a text."
    >
      <form
        onSubmit={create}
        class="grid items-end gap-3 rounded-lg md:grid-cols-[minmax(0,1fr)_minmax(0,1fr)_200px_auto] border border-border bg-panel p-4"
        aria-label="New redirect"
      >
        <div>
          <label for="red-from" class="mb-1 block text-xs text-muted-foreground">
            Old path
          </label>
          <Input
            id="red-from"
            value={from()}
            onInput={(e) => {
              setError(null);
              setFrom(e.currentTarget.value);
            }}
            placeholder="/old-page"
          />
        </div>
        <div>
          <label for="red-to" class="mb-1 block text-xs text-muted-foreground">
            Destination
          </label>
          <Input
            id="red-to"
            value={to()}
            onInput={(e) => {
              setError(null);
              setTo(e.currentTarget.value);
            }}
            placeholder="/about or https://…"
          />
        </div>
        <div>
          <label for="red-status" class="mb-1 block text-xs text-muted-foreground">
            Type
          </label>
          <Select id="red-status" value={status()} onChange={(e) => setStatus(e.currentTarget.value)}>
            <For each={REDIRECT_STATUSES}>{(s) => <option value={String(s.value)}>{s.label}</option>}</For>
          </Select>
        </div>
        <Button type="submit" disabled={!from().trim() || !to().trim()}>
          Create
        </Button>
      </form>
      <Show when={error()}>
        <p class="text-[13px] text-destructive" role="alert">
          {error()}
        </p>
      </Show>

      <div class="relative max-w-sm">
        <Search class="pointer-events-none absolute left-2.5 top-2 size-4 text-muted-foreground" />
        <Input
          class="pl-8"
          value={typed()}
          onInput={(e) => search(e.currentTarget.value)}
          placeholder="Search a path…"
          aria-label="Search a redirect"
        />
      </div>

      <Show when={list.data} fallback={<Loading failed={list.isError} />}>
        {(data) => (
          <>
            <Show
              when={data().data.length > 0}
              fallback={<p class="text-muted-foreground">{q().trim() ? "No redirect matches." : "No redirects yet."}</p>}
            >
              <table class="w-full text-left text-[13px]">
                <thead class="text-[11px] uppercase tracking-wider text-muted-foreground">
                  <tr>
                    <th class="py-2 font-medium">Redirect</th>
                    <th class="pr-4 font-medium">Type</th>
                    <th class="font-medium">Origin</th>
                    <th class="text-right font-medium">Visits</th>
                    <th class="font-medium pl-4">Last</th>
                    <th />
                  </tr>
                </thead>
                <tbody>
                  <For each={data().data}>
                    {(r) => (
                      <tr class="border-t border-border" data-redirect={r.id}>
                        <td class="py-2.5 pr-3">
                          <span class="font-mono text-xs">{r.from_path}</span>{" "}
                          <ArrowRight class="mx-1 inline size-3 text-muted-foreground" /> <span class="font-mono text-xs">{r.to_path}</span>
                        </td>
                        <td class="pr-4">{r.status}</td>
                        <td class="text-muted-foreground">{sourceLabel(r.source)}</td>
                        <td class="text-right tabular-nums">{r.hits}</td>
                        <td class="pl-4 text-muted-foreground">{r.last_hit_at ? formatDay(r.last_hit_at) : "—"}</td>
                        <td class="text-right">
                          <Button
                            variant="ghost"
                            size="sm"
                            class="text-destructive hover:text-destructive"
                            onClick={() => setRemove(r)}
                            aria-label={`Delete the redirect ${r.from_path}`}
                          >
                            <Trash2 />
                          </Button>
                        </td>
                      </tr>
                    )}
                  </For>
                </tbody>
              </table>
              <div class="flex items-center justify-between text-xs text-muted-foreground">
                <span>{plural(data().meta.total, "redirect")}</span>
                <Show when={data().meta.total_pages > 1}>
                  <span class="flex items-center gap-3">
                    <Button variant="secondary" size="sm" disabled={page() <= 1} onClick={() => setPage(page() - 1)}>
                      ← Previous
                    </Button>
                    Page {data().meta.page} of {data().meta.total_pages}
                    <Button variant="secondary" size="sm" disabled={page() >= data().meta.total_pages} onClick={() => setPage(page() + 1)}>
                      Next →
                    </Button>
                  </span>
                </Show>
              </div>
            </Show>
          </>
        )}
      </Show>

      <ConfirmDialog
        open={remove() !== null}
        onOpenChange={(o) => !o && setRemove(null)}
        title="Delete this redirect?"
        confirmLabel="Delete"
        onConfirm={doRemove}
      >
        "{remove()?.from_path}" will no longer send to "{remove()?.to_path}": visitors still using this old address will get a 404 error.
      </ConfirmDialog>
    </SettingsPage>
  );
}
