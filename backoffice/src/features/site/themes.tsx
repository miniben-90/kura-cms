import { Check, Download, ExternalLink, Eye, History, Palette, RotateCcw, Settings2, Trash2 } from "@lucide/solid";
import { createMemo, createSignal, For, Show, snapshot } from "solid-js";
import { errorMessage, type ThemeInfo } from "@/api/client";
import { useSiteLanguages } from "@/api/settings";
import { LanguageTabs } from "@/components/language-tabs";
import { Loading, SaveBar, SettingRow, SettingsPage } from "@/components/settings-page";
import { Button, buttonVariants } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { ConfirmDialog } from "@/components/ui/confirm-dialog";
import { Input, Select } from "@/components/ui/input";
import { notify } from "@/components/ui/toast";
import { useAsyncAction } from "@/lib/action";
import { languageName } from "@/lib/languages";
import { cn } from "@/lib/utils";
import {
  coerce,
  isDirty,
  optionLabel,
  payloadFor,
  removalBlock,
  readTranslations,
  sameJson,
  setTranslation,
  textValue,
  translationsPayload,
  type ThemeField,
  type ThemeTranslations,
  type ThemeValues,
  validateAll,
} from "./logic";
import { themeArchiveUrl, themeQuery, themesQuery, useSiteActions } from "./queries";
import { ThemeInstall } from "./ThemeInstall";

/** A theme setting, with the control matching its type. */
function FieldControl(props: { field: ThemeField; value: unknown; error?: string | null; note?: string; onChange: (v: unknown) => void }) {
  const f = () => props.field;
  const id = () => `theme-${f().key}`;
  const control = () => {
    switch (f().type) {
      case "boolean":
        return (
          <Checkbox checked={Boolean(props.value)} onChange={(v) => props.onChange(v)}>
            Enabled
          </Checkbox>
        );
      case "select":
        return (
          <Select
            id={id()}
            class="w-56"
            value={textValue(props.value)}
            onChange={(e) => props.onChange(coerce(f(), e.currentTarget.value))}
          >
            <For each={f().options ?? []}>{(o) => <option value={o}>{optionLabel(f(), o)}</option>}</For>
          </Select>
        );
      case "color":
        return (
          <div class="flex items-center gap-3">
            <input
              id={id()}
              type="color"
              value={/^#[0-9a-fA-F]{6}$/.test(textValue(props.value)) ? textValue(props.value) : "#000000"}
              onInput={(e) => props.onChange(e.currentTarget.value)}
              class="h-8 w-12 cursor-pointer rounded-md border border-border bg-background p-0.5"
              aria-label={`${f().label ?? f().key} (picker)`}
            />
            <Input
              class="w-32 font-mono"
              value={textValue(props.value)}
              onInput={(e) => props.onChange(e.currentTarget.value)}
              maxlength={7}
              aria-label={`${f().label ?? f().key} (code)`}
            />
          </div>
        );
      case "number":
        return (
          <Input
            id={id()}
            type="number"
            class="w-32"
            min={f().min ?? undefined}
            max={f().max ?? undefined}
            value={textValue(props.value)}
            onInput={(e) => props.onChange(coerce(f(), e.currentTarget.value))}
          />
        );
      default:
        return <Input id={id()} value={textValue(props.value)} onInput={(e) => props.onChange(e.currentTarget.value)} maxlength={500} />;
    }
  };
  return (
    <SettingRow
      label={f().label ?? f().key}
      for={id()}
      help={props.error ? <span class="text-destructive">{props.error}</span> : props.note}
    >
      {control()}
    </SettingRow>
  );
}

/**
 * Text of a translatable field in another language than the default one: empty, the default language's text shows
 * (placeholder in grey italics, as for the translations of photos and albums).
 */
function TranslatedControl(props: { field: ThemeField; locale: string; value: string; fallback: string; onChange: (v: string) => void }) {
  const id = () => `theme-${props.field.key}-${props.locale}`;
  return (
    <SettingRow label={props.field.label ?? props.field.key} for={id()}>
      <Input
        id={id()}
        lang={props.locale}
        class="placeholder:italic"
        value={props.value}
        placeholder={props.fallback}
        maxlength={500}
        onInput={(e) => props.onChange(e.currentTarget.value)}
      />
    </SettingRow>
  );
}

/** Settings of a theme: form generated from its schema, current values, saving of the differences with the defaults only. */
function ThemeSettings(props: { name: string; active: boolean }) {
  const site = useSiteActions();
  const { run } = useAsyncAction();
  const detail = themeQuery(() => props.name);
  const fields = createMemo<ThemeField[]>(() => detail.data?.schema.fields ?? []);
  // The values being edited; a writable derived signal: back to the stored values whenever they are (re)loaded, in the
  // same flush (an effect copying them made the form read stale values for one flush: EFFECT_RELAY_TEAR).
  // Plain copy (`snapshot`): no subscription to the query store.
  const [values, setValues] = createSignal<ThemeValues>(() => {
    const d = detail.data;
    return d ? { ...(snapshot(d.values) as ThemeValues) } : {};
  });
  // Translatable text fields (docs/I18N.md, "Theme settings"): a tab per language when the site has several.
  const langs = useSiteLanguages();
  const translatable = createMemo(() => fields().filter((f) => f.translatable));
  const multilingual = () => langs.several() && translatable().length > 0;
  const [tab, setTab] = createSignal<string | null>(null);
  const locale = () => {
    const t = tab();
    return t && langs.all().includes(t) ? t : langs.default();
  };
  const inDefault = () => !multilingual() || locale() === langs.default();
  // Writable derived signal, like `values`: back to the stored translations whenever they are (re)loaded.
  const [translations, setTranslations] = createSignal<ThemeTranslations>(() => readTranslations(detail.data?.translations));
  const translationsOut = (t: ThemeTranslations) => translationsPayload(fields(), t, langs.all(), langs.default());
  const translationsDirty = () => !sameJson(translationsOut(readTranslations(detail.data?.translations)), translationsOut(translations()));
  const [saving, setSaving] = createSignal(false);
  const [error, setError] = createSignal<string | null>(null);
  const [confirmReset, setConfirmReset] = createSignal(false);
  const current = () => (detail.data?.values ?? {}) as ThemeValues;
  const errors = createMemo(() => validateAll(fields(), values()));
  const dirty = () => isDirty(fields(), current(), values()) || translationsDirty();
  const set = (key: string, v: unknown) => {
    setError(null);
    setValues({ ...values(), [key]: v });
  };

  const save = async () => {
    setSaving(true);
    setError(null);
    try {
      // No translatable field: `translations` is not sent, the server keeps what it has.
      const t = translatable().length > 0 ? translationsOut(translations()) : undefined;
      await site.saveThemeSettings(props.name, payloadFor(fields(), values()), t);
      notify("Theme settings saved");
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      setSaving(false);
    }
  };
  const reset = async () => {
    await run(() => site.resetThemeSettings(props.name), "Settings reset to their default values");
    setConfirmReset(false);
  };

  return (
    <section id="theme-settings" class="mt-10 border-t border-border pt-8" aria-label={`Settings of the theme ${props.name}`}>
      <div class="flex items-center gap-3">
        <h2 class="text-lg font-medium">Settings of "{props.name}"</h2>
        <Show when={!props.active}>
          <span class="text-xs text-muted-foreground">(inactive theme: visible after activation)</span>
        </Show>
        <Show when={props.active}>
          <a href="/" target="_blank" rel="noopener" class="ml-auto flex items-center gap-1 text-xs text-primary hover:underline">
            <ExternalLink class="size-3" /> see the site
          </a>
        </Show>
      </div>
      <Show when={detail.data} fallback={<Loading failed={detail.isError} />}>
        <Show when={fields().length > 0} fallback={<p class="mt-4 text-muted-foreground">This theme has no settings.</p>}>
          <Show when={multilingual()}>
            <div class="mt-6">
              <LanguageTabs languages={langs.all()} default={langs.default()} current={locale()} onSelect={setTab} />
            </div>
          </Show>
          <Show
            when={inDefault()}
            fallback={
              <div class="mt-6 space-y-6">
                <p class="text-xs text-muted-foreground">
                  The texts of the theme in {languageName(locale())}. An empty field shows the {languageName(langs.default())} text (in
                  grey); the other settings are shared by every language.
                </p>
                <For each={translatable()}>
                  {(f) => (
                    <TranslatedControl
                      field={f}
                      locale={locale()}
                      value={translations()[locale()]?.[f.key] ?? ""}
                      fallback={textValue(values()[f.key]) || textValue(f.default)}
                      onChange={(v) => {
                        setError(null);
                        setTranslations(setTranslation(translations(), locale(), f.key, v));
                      }}
                    />
                  )}
                </For>
              </div>
            }
          >
            <div class="mt-6 space-y-6">
              <For each={fields()}>
                {(f) => (
                  <FieldControl
                    field={f}
                    value={values()[f.key]}
                    error={errors()[f.key]}
                    note={multilingual() && f.translatable ? "Translatable: see the language tabs above." : undefined}
                    onChange={(v) => set(f.key, v)}
                  />
                )}
              </For>
            </div>
          </Show>
          <SaveBar dirty={dirty() && Object.keys(errors()).length === 0} saving={saving()} error={error()} onSave={save} />
          <Button variant="ghost" size="sm" class="mt-2" onClick={() => setConfirmReset(true)} disabled={!detail.data?.stored}>
            <RotateCcw /> Reset to default values
          </Button>
        </Show>
      </Show>
      <ConfirmDialog
        open={confirmReset()}
        onOpenChange={setConfirmReset}
        title="Reset the settings to their defaults?"
        confirmLabel="Reset"
        onConfirm={reset}
      >
        All your customizations of this theme will be erased. The theme gets its original values back.
      </ConfirmDialog>
    </section>
  );
}

function ThemeCard(props: {
  theme: ThemeInfo;
  /** Why it cannot be removed (`removalBlock`), `null` if it can; only shown for installed themes. */
  removal: string | null;
  selected: boolean;
  error?: string;
  busy: boolean;
  onActivate: () => void;
  onConfigure: () => void;
  onRemove: () => void;
  onPreview: () => void;
  onRollback: () => void;
}) {
  const t = () => props.theme;
  const installed = () => t().origin === "installed";
  return (
    <li
      class={cn("flex flex-col rounded-lg border bg-panel p-4", props.selected ? "border-primary" : "border-border")}
      data-theme={t().name}
      data-active={String(t().active)}
    >
      <div class="flex items-start gap-3">
        <span
          class={cn(
            "flex size-11 shrink-0 items-center justify-center rounded-md",
            t().valid ? "bg-background text-primary" : "bg-background text-destructive",
          )}
        >
          <Palette class="size-5" />
        </span>
        <div class="min-w-0 flex-1">
          <div class="flex items-center gap-2">
            <h3 class="truncate text-[14px] font-medium">{t().name}</h3>
            <Show when={t().version}>
              <span class="text-xs text-muted-foreground">v{t().version}</span>
            </Show>
            <Show when={t().active}>
              <span class="ml-auto flex items-center gap-1 rounded-full bg-primary/15 px-2 py-0.5 text-[11px] font-medium text-primary">
                <Check class="size-3" /> Active
              </span>
            </Show>
          </div>
          <p class="text-xs text-muted-foreground">
            <Show when={t().author}>by {t().author}</Show>
            <Show when={installed()}>
              <span class="ms-1.5 rounded bg-accent px-1.5 py-0.5 text-[10px] font-medium uppercase tracking-wide text-foreground/80">
                Installed
              </span>
            </Show>
          </p>
        </div>
      </div>
      <Show when={t().description}>
        <p class="mt-3 text-[13px] text-foreground/80">{t().description}</p>
      </Show>
      <Show when={t().parent}>
        <p class="mt-2 text-xs text-muted-foreground">Inherits from "{t().parent}"</p>
      </Show>
      <Show when={!t().valid}>
        <p class="mt-3 rounded-md border border-destructive/50 px-2.5 py-1.5 text-xs text-destructive" role="alert">
          {t().error}
        </p>
      </Show>
      <Show when={props.error}>
        <p class="mt-3 rounded-md border border-destructive/50 px-2.5 py-1.5 text-xs text-destructive" role="alert">
          {props.error}
        </p>
      </Show>
      <Show when={installed() && t().previous_version}>
        <p class="mt-2 flex items-center gap-1.5 text-xs text-muted-foreground">
          <History class="size-3.5" /> Previous version: v{t().previous_version}
          <button
            type="button"
            class="text-primary hover:underline disabled:opacity-50"
            disabled={props.busy}
            aria-label={`Restore version ${t().previous_version} of the theme ${t().name}`}
            onClick={() => props.onRollback()}
          >
            Restore
          </button>
        </p>
      </Show>
      <div class="mt-auto flex flex-wrap items-center gap-2 pt-4">
        <Show when={!t().active}>
          <Button size="sm" disabled={!t().valid || props.busy} onClick={props.onActivate}>
            Activate
          </Button>
        </Show>
        <Button size="sm" variant="secondary" disabled={!t().valid} onClick={props.onConfigure}>
          <Settings2 /> Settings
        </Button>
        <Show when={!t().active}>
          <Button
            size="sm"
            variant="ghost"
            disabled={!t().valid || props.busy}
            aria-label={`Preview the theme ${t().name}`}
            title="See the site with this theme, only you, before activating it"
            onClick={() => props.onPreview()}
          >
            <Eye /> Preview
          </Button>
        </Show>
        <a
          class={buttonVariants({ size: "sm", variant: "ghost" })}
          href={themeArchiveUrl(t().name)}
          download
          aria-label={`Download the theme ${t().name} as a zip`}
          title="Download as a zip: a backup, or the starting point of a theme of your own"
        >
          <Download /> Download
        </a>
        <Show when={installed()}>
          <Button
            size="sm"
            variant="ghost"
            class="ms-auto"
            disabled={props.busy || props.removal !== null}
            title={props.removal ?? undefined}
            aria-label={`Remove the theme ${t().name}`}
            onClick={props.onRemove}
          >
            <Trash2 /> Remove
          </Button>
        </Show>
      </div>
    </li>
  );
}

export function ThemesPage() {
  const site = useSiteActions();
  const themes = themesQuery();
  const [selected, setSelected] = createSignal<string | null>(null);
  const [errors, setErrors] = createSignal<Record<string, string>>({});
  const [busy, setBusy] = createSignal(false);
  const [removing, setRemoving] = createSignal<string | null>(null);
  const [restoring, setRestoring] = createSignal<ThemeInfo | null>(null);
  const [previewing, setPreviewing] = createSignal<string | null>(null);
  const chosen = () => selected() ?? themes.data?.find((t) => t.active)?.name ?? null;

  const remove = async () => {
    const name = removing();
    if (!name) return;
    setBusy(true);
    try {
      await site.removeTheme(name);
      if (selected() === name) setSelected(null);
      notify(`Theme "${name}" removed`);
      setRemoving(null);
    } catch (e) {
      setRemoving(null);
      setErrors((x) => ({ ...x, [name]: errorMessage(e) }));
    } finally {
      setBusy(false);
    }
  };

  const clearError = (name: string) => setErrors((e) => Object.fromEntries(Object.entries(e).filter(([k]) => k !== name)));

  /** Opens the site in a new tab with this theme, for this browser's session only (the tab is opened at once: a
   * window opened after the request would be blocked as a pop-up). */
  const preview = async (name: string) => {
    const tab = window.open("about:blank", "_blank");
    if (tab) tab.opener = null;
    clearError(name);
    try {
      await site.previewTheme(name);
      setPreviewing(name);
      if (tab) tab.location.href = "/";
    } catch (e) {
      tab?.close();
      setErrors((x) => ({ ...x, [name]: errorMessage(e) }));
    }
  };

  const stopPreview = async () => {
    const name = previewing();
    if (!name) return;
    try {
      await site.stopPreview(name);
      setPreviewing(null);
      notify("Preview ended: the site shows the active theme again");
    } catch (e) {
      notify(errorMessage(e), "error");
    }
  };

  const rollback = async () => {
    const theme = restoring();
    if (!theme) return;
    setBusy(true);
    clearError(theme.name);
    try {
      const restored = await site.rollbackTheme(theme.name);
      notify(`Theme "${theme.name}" back to version ${restored.version ?? ""}`);
    } catch (e) {
      setErrors((x) => ({ ...x, [theme.name]: errorMessage(e) }));
    } finally {
      setRestoring(null);
      setBusy(false);
    }
  };

  const activate = async (name: string) => {
    setBusy(true);
    setErrors((e) => Object.fromEntries(Object.entries(e).filter(([k]) => k !== name)));
    try {
      await site.activateTheme(name);
      notify(`Theme "${name}" activated`);
    } catch (e) {
      // A theme with a template that does not compile is never activated: the server says which one.
      setErrors((x) => ({ ...x, [name]: errorMessage(e) }));
    } finally {
      setBusy(false);
    }
  };

  /** Shows the settings of a theme, then scrolls to them once they are rendered. */
  const configure = (name: string) => {
    setSelected(name);
    setTimeout(() => document.getElementById("theme-settings")?.scrollIntoView({ behavior: "smooth", block: "start" }), 50);
  };

  return (
    <SettingsPage
      title="Themes"
      intro="The theme decides how the public site looks. Activating a theme first checks it completely: a theme that would not render is never put online."
    >
      <Show when={themes.data} fallback={<Loading failed={themes.isError} />}>
        <ul class="grid grid-cols-[repeat(auto-fill,minmax(min(280px,100%),1fr))] gap-4" aria-label="Installed themes">
          <For each={themes.data}>
            {(t) => (
              <ThemeCard
                theme={t}
                removal={removalBlock(t, themes.data ?? [])}
                selected={chosen() === t.name}
                error={errors()[t.name]}
                busy={busy()}
                onActivate={() => activate(t.name)}
                onConfigure={() => configure(t.name)}
                onRemove={() => setRemoving(t.name)}
                onPreview={() => void preview(t.name)}
                onRollback={() => setRestoring(t)}
              />
            )}
          </For>
        </ul>
        <Show when={previewing()}>
          {(name) => (
            <div
              class="flex flex-wrap items-center gap-3 rounded-md border border-primary/40 bg-primary/10 px-3 py-2 text-[13px]"
              role="status"
              data-testid="theme-preview-status"
            >
              <Eye class="size-4 shrink-0 text-primary" />
              <span>Previewing "{name()}": the site shows it to you only (for an hour), visitors still see the active theme.</span>
              <a href="/" target="_blank" rel="noopener" class="text-primary hover:underline">
                Open the site
              </a>
              <Button size="sm" variant="secondary" class="ms-auto" onClick={() => void stopPreview()}>
                End the preview
              </Button>
            </div>
          )}
        </Show>
        <ThemeInstall />
        <p class="text-xs text-muted-foreground">
          A theme is a zip archive (its <code>theme.toml</code> at the root, or in a single folder): it is checked and described before you
          install it, then you activate it. Uploading a theme already installed updates it. The themes shipped with kura-cms, such as{" "}
          <code>default</code>, cannot be replaced nor removed: a theme of yours can inherit from them.
        </p>
        <ConfirmDialog
          open={removing() !== null}
          onOpenChange={(open) => !open && setRemoving(null)}
          title={`Remove the theme "${removing() ?? ""}"?`}
          confirmLabel="Remove"
          busy={busy()}
          onConfirm={() => void remove()}
        >
          Its files and its settings are deleted. Installing it again starts from its default settings.
        </ConfirmDialog>
        <ConfirmDialog
          open={restoring() !== null}
          onOpenChange={(open) => !open && setRestoring(null)}
          title={`Restore version ${restoring()?.previous_version ?? ""} of "${restoring()?.name ?? ""}"?`}
          confirmLabel="Restore"
          busy={busy()}
          onConfirm={() => void rollback()}
        >
          It replaces version {restoring()?.version ?? ""}, which is kept: you can come back to it the same way. Its settings are kept.
        </ConfirmDialog>
        <Show when={chosen()}>
          {(name) => <ThemeSettings name={name()} active={themes.data?.find((t) => t.name === name())?.active ?? false} />}
        </Show>
      </Show>
    </SettingsPage>
  );
}
