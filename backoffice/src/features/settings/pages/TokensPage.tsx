import { Copy, Trash2 } from "@lucide/solid";
import { createSignal, For, Show } from "solid-js";
import { errorMessage, type ApiToken } from "@/api/client";
import { Loading, SettingsPage } from "@/components/settings-page";
import { Button } from "@/components/ui/button";
import { ConfirmDialog } from "@/components/ui/confirm-dialog";
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { Input, Select } from "@/components/ui/input";
import { notify } from "@/components/ui/toast";
import { useAsyncAction } from "@/lib/action";
import { formatDay } from "@/lib/dates";
import { tokensQuery, useSettingsActions, type NewToken } from "../queries";

const EXPIRIES = [
  ["", "Never"],
  ["30", "30 days"],
  ["90", "90 days"],
  ["365", "1 year"],
];

export function TokensPage() {
  const actions = useSettingsActions();
  const { run } = useAsyncAction();
  const tokens = tokensQuery();
  const [name, setName] = createSignal("");
  const [scope, setScope] = createSignal<NewToken["scope"]>("read");
  const [expiry, setExpiry] = createSignal("");
  const [created, setCreated] = createSignal<string | null>(null);
  const [revoke, setRevoke] = createSignal<ApiToken | null>(null);
  const [error, setError] = createSignal<string | null>(null);

  const create = async (e: Event) => {
    e.preventDefault();
    setError(null);
    try {
      const r = await actions.createToken({ name: name().trim(), scope: scope(), expires_in_days: expiry() ? Number(expiry()) : null });
      setCreated(r.token);
      setName("");
    } catch (e) {
      setError(errorMessage(e));
    }
  };
  const doRevoke = async () => {
    const t = revoke();
    if (!t) return;
    await run(() => actions.revokeToken(t.id), "Token revoked");
    setRevoke(null);
  };
  const copy = async (token: string) => {
    try {
      await navigator.clipboard.writeText(token);
      notify("Token copied");
    } catch {
      notify("Could not copy: select the token by hand", "error");
    }
  };

  return (
    <SettingsPage
      title="API tokens"
      intro="To give a script or an application access to the API without your password. A token is shown only once, when it is created."
    >
      <form
        onSubmit={create}
        class="grid items-end gap-3 rounded-lg md:grid-cols-[minmax(0,1fr)_200px_130px_auto] border border-border bg-panel p-4"
        aria-label="New token"
      >
        <div>
          <label for="tok-name" class="mb-1 block text-xs text-muted-foreground">
            Name
          </label>
          <Input
            id="tok-name"
            value={name()}
            onInput={(e) => setName(e.currentTarget.value)}
            placeholder="E.g. nightly backup"
            maxlength={100}
          />
        </div>
        <div>
          <label for="tok-scope" class="mb-1 block text-xs text-muted-foreground">
            Rights
          </label>
          <Select id="tok-scope" value={scope()} onChange={(e) => setScope(e.currentTarget.value === "write" ? "write" : "read")}>
            <option value="read">Read only</option>
            <option value="write">Read and write</option>
          </Select>
        </div>
        <div>
          <label for="tok-exp" class="mb-1 block text-xs text-muted-foreground">
            Expires
          </label>
          <Select id="tok-exp" value={expiry()} onChange={(e) => setExpiry(e.currentTarget.value)}>
            <For each={EXPIRIES}>{([v, l]) => <option value={v}>{l}</option>}</For>
          </Select>
        </div>
        <Button type="submit" disabled={name().trim().length === 0}>
          Create
        </Button>
      </form>
      <Show when={error()}>
        <p class="text-[13px] text-destructive" role="alert">
          {error()}
        </p>
      </Show>

      <Show when={tokens.data} fallback={<Loading failed={tokens.isError} />}>
        <Show when={(tokens.data ?? []).length > 0} fallback={<p class="text-muted-foreground">No tokens.</p>}>
          <table class="w-full text-left text-[13px]">
            <thead class="text-[11px] uppercase tracking-wider text-muted-foreground">
              <tr>
                <th class="py-2 font-medium">Name</th>
                <th class="font-medium">Rights</th>
                <th class="font-medium">Created</th>
                <th class="font-medium">Last used</th>
                <th class="font-medium">Expires</th>
                <th />
              </tr>
            </thead>
            <tbody>
              <For each={tokens.data} keyed={(t) => t.id}>
                {(t) => (
                  <tr class="border-t border-border">
                    <td class="py-2.5 pr-3">{t().name}</td>
                    <td>{t().scope === "write" ? "Read and write" : "Read only"}</td>
                    <td class="text-muted-foreground">{formatDay(t().created_at)}</td>
                    <td class="text-muted-foreground">{t().last_used_at ? formatDay(t().last_used_at) : "Never"}</td>
                    <td class="text-muted-foreground">{t().expires_at ? formatDay(t().expires_at) : "Never"}</td>
                    <td class="text-right">
                      <Button
                        variant="ghost"
                        size="sm"
                        class="text-destructive hover:text-destructive"
                        onClick={() => setRevoke(t)}
                        aria-label={`Revoke ${t().name}`}
                      >
                        <Trash2 /> Revoke
                      </Button>
                    </td>
                  </tr>
                )}
              </For>
            </tbody>
          </table>
        </Show>
      </Show>

      <Dialog open={created() !== null} onOpenChange={(o) => !o && setCreated(null)}>
        <DialogContent class="max-w-lg">
          <DialogHeader>
            <DialogTitle>Token created</DialogTitle>
            <DialogDescription>
              Copy it now: it will never be shown again. Use it with the <code>Authorization: Bearer …</code> header.
            </DialogDescription>
          </DialogHeader>
          <div class="px-5 py-4">
            <div class="select-all break-all rounded-md border border-border bg-background p-3 font-mono text-xs" data-testid="new-token">
              {created()}
            </div>
          </div>
          <DialogFooter>
            <Button variant="secondary" onClick={() => void copy(created() ?? "")}>
              <Copy /> Copy
            </Button>
            <Button onClick={() => setCreated(null)}>I copied the token</Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
      <ConfirmDialog
        open={revoke() !== null}
        onOpenChange={(o) => !o && setRevoke(null)}
        title={`Revoke "${revoke()?.name ?? ""}"?`}
        confirmLabel="Revoke"
        onConfirm={doRevoke}
      >
        Everything using this token will lose access immediately. This action is final.
      </ConfirmDialog>
    </SettingsPage>
  );
}
