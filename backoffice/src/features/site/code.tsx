import { createMemo, createSignal, For, Show } from "solid-js";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { Plus, Trash2 } from "@lucide/solid";
import { Input, Select, Textarea } from "@/components/ui/input";
import { Loading, SaveBar, SettingRow, SettingsPage } from "@/components/settings-page";
import {
  addGoogleAnalytics,
  addGoogleFont,
  addPlausible,
  codeErrors,
  formatAttributes,
  isGaId,
  isScript,
  parseAttributes,
  readSiteCode,
  resourceError,
  RESOURCE_KINDS,
  writeSiteCode,
  type Resource,
  type ResourceKind,
  type SiteCode,
} from "./siteCode";
import { createSettingsForm } from "@/api/settings";

const KEY = "site.code";

/** Site → Code and resources: analytics, fonts, scripts and stylesheets added to every public page. */
export function CodePage() {
  const form = createSettingsForm({ [KEY]: {} });
  const code = createMemo((): SiteCode => readSiteCode(form.value<unknown>(KEY)));
  const update = (next: SiteCode) => form.set(KEY, writeSiteCode(next));
  const setResource = (i: number, patch: Partial<Resource>) =>
    update({ ...code(), resources: code().resources.map((r, j) => (j === i ? { ...r, ...patch } : r)) });
  const removeResource = (i: number) => {
    setAttrDraft({}); // the indexes shift
    update({ ...code(), resources: code().resources.filter((_, j) => j !== i) });
  };
  const errors = () => codeErrors(code());

  // Attribute fields are edited as text and applied when they parse.
  const [attrDraft, setAttrDraft] = createSignal<Record<number, string>>({});
  const attrText = (i: number) => attrDraft()[i] ?? formatAttributes(code().resources[i]?.attributes);
  const onAttributes = (i: number, text: string) => {
    setAttrDraft((d) => ({ ...d, [i]: text }));
    const parsed = parseAttributes(text);
    if (parsed) setResource(i, { attributes: parsed });
  };
  const attrInvalid = (i: number) => parseAttributes(attrText(i)) === null;

  const [plausible, setPlausible] = createSignal(window.location.hostname);
  const [gaId, setGaId] = createSignal("");
  const [font, setFont] = createSignal("");

  return (
    <SettingsPage
      title="Code and resources"
      intro="Analytics (Google Analytics, Plausible, Matomo…), web fonts, scripts or stylesheets added to every public page of the site, whatever the theme. Never added to the administration nor to the text editor."
    >
      <Show when={form.ready()} fallback={<Loading failed={form.failed()} />}>
        <p class="rounded-md border border-amber-500/40 bg-amber-500/10 px-3 py-2 text-xs leading-relaxed" role="note">
          This code runs in your visitors' browsers on every page: only add code from a source you trust. Analytics may require your
          visitors' consent (GDPR): Plausible and Matomo can be configured without cookies.
        </p>

        <SettingRow label="Quick add" help="Fills the fields below; nothing is saved before you click Save.">
          <div class="space-y-2">
            <div class="flex flex-wrap items-center gap-2">
              <Input
                class="w-60"
                value={plausible()}
                onInput={(e) => setPlausible(e.currentTarget.value)}
                aria-label="Plausible domain"
                placeholder="photos.example.com"
              />
              <Button
                variant="secondary"
                size="sm"
                disabled={!plausible().trim()}
                onClick={() => update(addPlausible(code(), plausible()))}
              >
                Add Plausible
              </Button>
            </div>
            <div class="flex flex-wrap items-center gap-2">
              <Input
                class="w-60"
                value={gaId()}
                onInput={(e) => setGaId(e.currentTarget.value.toUpperCase())}
                aria-label="Google Analytics measurement ID"
                placeholder="G-XXXXXXXXXX"
              />
              <Button
                variant="secondary"
                size="sm"
                disabled={!isGaId(gaId())}
                onClick={() => {
                  update(addGoogleAnalytics(code(), gaId()));
                  setGaId("");
                }}
              >
                Add Google Analytics
              </Button>
            </div>
            <div class="flex flex-wrap items-center gap-2">
              <Input
                class="w-60"
                value={font()}
                onInput={(e) => setFont(e.currentTarget.value)}
                aria-label="Google Fonts family"
                placeholder="Inter"
              />
              <Button
                variant="secondary"
                size="sm"
                disabled={!font().trim()}
                onClick={() => {
                  update(addGoogleFont(code(), font()));
                  setFont("");
                }}
              >
                Add a Google font
              </Button>
            </div>
          </div>
        </SettingRow>

        <SettingRow
          label="Resources"
          help="Script files, stylesheets and fonts, by https:// address. Attributes: data-*, crossorigin, integrity, referrerpolicy, id (e.g. data-domain=photos.example.com)."
        >
          <div class="space-y-2" data-testid="resources">
            {/* keyed={false}: rows follow their index, so typing in a row (new objects on every change) keeps its focus. */}
            <For each={code().resources} keyed={false} fallback={<p class="text-xs text-muted-foreground">No resource.</p>}>
              {(r, i) => (
                <div class="space-y-1.5 rounded-md border border-border p-2" data-resource="">
                  <div class="flex flex-wrap items-center gap-2">
                    <Select
                      class="w-40"
                      value={r().kind}
                      onChange={(e) => setResource(i, { kind: e.currentTarget.value as ResourceKind })}
                      aria-label={`Kind of resource ${i + 1}`}
                    >
                      <For each={RESOURCE_KINDS}>{(k) => <option value={k.value}>{k.label}</option>}</For>
                    </Select>
                    <Input
                      class="min-w-64 flex-1 font-mono text-xs"
                      value={r().url}
                      onInput={(e) => setResource(i, { url: e.currentTarget.value })}
                      aria-label={`Address of resource ${i + 1}`}
                      placeholder="https://"
                    />
                    <Button variant="ghost" size="icon-sm" onClick={() => removeResource(i)} aria-label={`Remove resource ${i + 1}`}>
                      <Trash2 />
                    </Button>
                  </div>
                  <div class="flex flex-wrap items-center gap-4">
                    <Show when={isScript(r().kind)}>
                      <Checkbox checked={!!r().defer} onChange={(v) => setResource(i, { defer: v })}>
                        defer
                      </Checkbox>
                      <Checkbox checked={!!r().async} onChange={(v) => setResource(i, { async: v })}>
                        async
                      </Checkbox>
                    </Show>
                    <Input
                      class="min-w-64 flex-1 font-mono text-xs"
                      value={attrText(i)}
                      onInput={(e) => onAttributes(i, e.currentTarget.value)}
                      aria-label={`Attributes of resource ${i + 1}`}
                      aria-invalid={attrInvalid(i) ? "true" : undefined}
                      placeholder="data-domain=…; crossorigin"
                    />
                  </div>
                  <Show
                    when={
                      resourceError(r()) ||
                      (attrInvalid(i) && "Attribute not allowed (data-*, crossorigin, integrity, referrerpolicy, id).")
                    }
                  >
                    {(e) => <p class="text-xs text-destructive">{e()}</p>}
                  </Show>
                </div>
              )}
            </For>
            <Button
              variant="outline"
              size="sm"
              onClick={() => update({ ...code(), resources: [...code().resources, { kind: "script", url: "https://" }] })}
            >
              <Plus /> Add a resource
            </Button>
          </div>
        </SettingRow>

        <SettingRow
          label="Code in <head>"
          for="code-head"
          help="Inserted as is at the end of <head>, after the resources: the configuration snippet of an analytics service, <meta> tags…"
        >
          <Textarea
            id="code-head"
            rows={7}
            class="font-mono text-xs"
            value={code().head}
            onInput={(e) => update({ ...code(), head: e.currentTarget.value })}
            spellcheck="false"
            placeholder="<script>…</script>"
          />
        </SettingRow>
        <SettingRow
          label="Code at the end of the page"
          for="code-body"
          help="Inserted as is before </body>: <noscript> fallbacks, chat widgets…"
        >
          <Textarea
            id="code-body"
            rows={4}
            class="font-mono text-xs"
            value={code().body}
            onInput={(e) => update({ ...code(), body: e.currentTarget.value })}
            spellcheck="false"
          />
        </SettingRow>

        <Show when={errors().length > 0}>
          <ul class="space-y-0.5 text-xs text-destructive" role="alert">
            <For each={errors()}>{(e) => <li>{e}</li>}</For>
          </ul>
        </Show>
        <SaveBar
          dirty={form.dirty()}
          saving={form.saving()}
          error={form.error()}
          onSave={() => errors().length === 0 && void form.save()}
        />
      </Show>
    </SettingsPage>
  );
}
