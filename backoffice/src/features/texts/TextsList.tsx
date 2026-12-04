import { useNavigate } from "@solidjs/router";
import { FilePlus2, FileText, Trash2 } from "@lucide/solid";
import { createSignal, For, Show } from "solid-js";
import { ApiError } from "@/api/client";
import { Button } from "@/components/ui/button";
import { Input, Select } from "@/components/ui/input";
import { notify } from "@/components/ui/toast";
import { ConfirmDialog } from "@/components/ui/confirm-dialog";
import { createText, createTextsQuery, deleteText, useInvalidateTexts, type TextItem } from "./queries";
import { STATUS_LABEL, textStatus } from "./status";
import { languageName, languageOptions } from "@/lib/languages";
import { appHref } from "@/lib/path";

const fmt = (iso: string) => new Date(iso).toLocaleDateString("en-GB", { day: "numeric", month: "short", year: "numeric" });

export default function TextsList() {
  const nav = useNavigate();
  const invalidateTexts = useInvalidateTexts();
  const [q, setQ] = createSignal("");
  const [kind, setKind] = createSignal<"" | "essay" | "page">("");
  const [state, setState] = createSignal<"" | "draft" | "published">("");
  const [locale, setLocale] = createSignal<string>("");
  const [toDelete, setToDelete] = createSignal<TextItem | null>(null);
  const list = createTextsQuery(() => ({ q: q(), kind: kind(), state: state(), locale: locale() }));

  const create = async (k: "essay" | "page") => {
    try {
      const t = await createText(k);
      invalidateTexts();
      nav(appHref(`/text/${t.id}`));
    } catch (e) {
      notify(e instanceof ApiError ? e.message : "Could not create the text", "error");
    }
  };

  const remove = async () => {
    const t = toDelete();
    if (!t) return;
    try {
      await deleteText(t.id);
      invalidateTexts(t.id);
      notify("Text deleted");
    } catch (e) {
      notify(e instanceof ApiError ? e.message : "Could not delete", "error");
    }
    setToDelete(null);
  };

  return (
    <div class="mx-auto flex h-full w-full max-w-4xl flex-col gap-4 overflow-y-auto p-4 md:p-6">
      <header class="flex flex-wrap items-center gap-2">
        <h1 class="mr-auto text-xl font-medium">Texts</h1>
        <Button variant="outline" onClick={() => void create("page")}>
          <FilePlus2 /> New page
        </Button>
        <Button onClick={() => void create("essay")}>
          <FilePlus2 /> New essay
        </Button>
      </header>

      <div class="grid grid-cols-3 gap-2 md:flex md:flex-wrap">
        <Input
          class="col-span-3 md:w-56"
          placeholder="Search a title…"
          value={q()}
          onInput={(e) => setQ(e.currentTarget.value)}
          aria-label="Search"
        />
        <Select class="md:w-36" value={kind()} onChange={(e) => setKind(e.currentTarget.value as "" | "essay" | "page")} aria-label="Type">
          <option value="">All types</option>
          <option value="essay">Essays</option>
          <option value="page">Pages</option>
        </Select>
        <Select
          class="md:w-40"
          value={state()}
          onChange={(e) => setState(e.currentTarget.value as "" | "draft" | "published")}
          aria-label="State"
        >
          <option value="">All states</option>
          <option value="draft">Drafts</option>
          <option value="published">Published</option>
        </Select>
        <Select class="md:w-40" value={locale()} onChange={(e) => setLocale(e.currentTarget.value)} aria-label="Locale">
          <option value="">All languages</option>
          <For each={languageOptions(locale())}>{(code) => <option value={code}>{languageName(code)}</option>}</For>
        </Select>
      </div>

      <Show when={!list.isError} fallback={<p class="text-sm text-destructive">Could not load the texts.</p>}>
        <Show
          when={(list.data?.data.length ?? 0) > 0}
          fallback={<p class="py-12 text-center text-sm text-muted-foreground">{list.isLoading ? "Loading…" : "No texts yet."}</p>}
        >
          <ul class="divide-y divide-border rounded-lg border border-border bg-panel">
            <For each={list.data?.data} keyed={(t) => t.id}>
              {(t) => {
                const status = () => textStatus(t());
                return (
                  <li class="flex flex-wrap items-center gap-x-3 gap-y-1.5 px-4 py-3 hover:bg-accent/40">
                    <FileText class="size-4 shrink-0 text-muted-foreground" />
                    <a href={appHref(`/text/${t().id}`)} class="min-w-0 flex-1">
                      <div class="truncate text-sm font-medium">{t().draft_title || t().title || "Untitled"}</div>
                      <div class="text-xs text-muted-foreground">
                        {t().kind === "essay" ? "Essay" : "Page"} · modified on {fmt(t().modified_at)}
                      </div>
                    </a>
                    {/* Phone: the badges on a row of their own, under the title. */}
                    <div class="flex flex-wrap items-center gap-3 max-md:order-last max-md:w-full max-md:gap-1.5 max-md:pl-7">
                      <Show when={t().unpublished_changes}>
                        <span class="rounded-full bg-amber-500/15 px-2 py-0.5 text-[11px] text-amber-500">Unpublished changes</span>
                      </Show>
                      <span class="rounded-full border border-border px-2 py-0.5 text-[11px] text-muted-foreground">
                        {STATUS_LABEL[status()]}
                      </span>
                      <span class="rounded-full border border-border px-2 py-0.5 text-[11px] text-muted-foreground">
                        {languageName(t().locale)}
                      </span>
                    </div>
                    <Button variant="ghost" size="icon-sm" aria-label={`Delete ${t().title || "this text"}`} onClick={() => setToDelete(t)}>
                      <Trash2 />
                    </Button>
                  </li>
                );
              }}
            </For>
          </ul>
        </Show>
      </Show>

      <ConfirmDialog
        open={!!toDelete()}
        onOpenChange={(o) => !o && setToDelete(null)}
        title="Delete this text?"
        confirmLabel="Delete"
        onConfirm={() => void remove()}
      >
        The text and its draft will be permanently deleted.
      </ConfirmDialog>
    </div>
  );
}
