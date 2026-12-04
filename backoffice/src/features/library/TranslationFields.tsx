/** Translation of a photo, an album or a category in the inspector: language tabs and the translated fields (`docs/I18N.md`). */
import { createMemo, createSignal, For, Show, untrack } from "solid-js";
import type { JSX } from "@solidjs/web";
import { useSiteLanguages } from "@/api/settings";
import { Input, Textarea } from "@/components/ui/input";
import { languageName } from "@/lib/languages";
import { cn, aria } from "@/lib/utils";
import { Field } from "./inspectorParts";
import {
  translationsQuery,
  useLibraryActions,
  type AlbumTranslation,
  type CategoryTranslation,
  type PhotoTranslation,
  type TranslatedKind,
} from "./queries";
import { chooseLanguage, editedLanguage, sameValues, translatedLocales, translationBody } from "./translations";

/** Tabs of the enabled languages (the default one first); a dot marks a language that has a translation. */
export function LanguageTabs(props: {
  languages: string[];
  defaultLanguage: string;
  active: string;
  translated: Set<string>;
  onChange: (code: string) => void;
}) {
  return (
    <div class="flex flex-wrap gap-1" role="tablist" aria-label="Language of the texts">
      <For each={props.languages}>
        {(code) => {
          const isDefault = () => code === props.defaultLanguage;
          const has = () => props.translated.has(code);
          return (
            <button
              type="button"
              role="tab"
              aria-selected={aria(props.active === code)}
              aria-label={`${languageName(code)}${isDefault() ? " (default language)" : has() ? " (translated)" : ""}`}
              title={isDefault() ? `${languageName(code)}: default language` : languageName(code)}
              data-locale={code}
              class={cn(
                "relative rounded-md border px-2 py-0.5 text-[11px] font-medium uppercase transition-colors",
                props.active === code
                  ? "border-primary bg-primary/15 text-foreground"
                  : "border-border text-muted-foreground hover:text-foreground",
              )}
              onClick={() => props.onChange(code)}
            >
              {code}
              <Show when={isDefault()}>
                <span class="ml-1 normal-case opacity-60">default</span>
              </Show>
              <Show when={!isDefault() && has()}>
                <span class="absolute -right-0.5 -top-0.5 size-1.5 rounded-full bg-primary" aria-hidden="true" />
              </Show>
            </button>
          );
        }}
      </For>
    </div>
  );
}

export interface TranslatedField {
  key: string;
  label: string;
  /** Value in the default language: the placeholder (what the site shows while the field is empty). */
  base: string | null | undefined;
  rows?: number;
}

/**
 * Translated fields of one item in one language. Mounted once per (item, language) — the caller keys it — with the
 * stored translation (`row`); each field is saved on blur (all of them: the API replaces the translation), and a
 * translation left with only empty fields is deleted.
 */
export function TranslationFields(props: {
  kind: TranslatedKind;
  id: number;
  locale: string;
  defaultLanguage: string;
  fields: TranslatedField[];
  row: Record<string, unknown> | undefined;
  save: (fn: () => Promise<unknown>) => Promise<void>;
}) {
  const lib = useLibraryActions();
  const stored = (row: Record<string, unknown> | undefined) =>
    Object.fromEntries(props.fields.map((f) => [f.key, typeof row?.[f.key] === "string" ? (row[f.key] as string) : ""]));
  // One-time reads: the component is remounted for another item or language.
  const [saved, setSaved] = createSignal<Record<string, string>>(untrack(() => stored(props.row)));
  const [values, setValues] = createSignal<Record<string, string>>(untrack(() => saved()));
  const exists = () => Object.values(saved()).some((v) => v.trim() !== "");

  const write = (next: Record<string, string>) => {
    const body = translationBody(next);
    if (!body && !exists()) return Promise.resolve();
    return props.save(async () => {
      await lib.saveTranslation(props.kind, props.id, props.locale, body);
      setSaved(next);
    });
  };
  const commit = () => {
    if (!sameValues(values(), saved())) void write(values());
  };
  const remove = () => {
    const empty = Object.fromEntries(props.fields.map((f) => [f.key, ""]));
    setValues(empty);
    void write(empty);
  };
  const name = () => languageName(props.locale);
  const inputId = (key: string) => `tr-${props.kind}-${key}`;

  return (
    <>
      <For each={props.fields} keyed={(f) => f.key}>
        {(f) => (
          <Field label={f().label} for={inputId(f().key)} top={!!f().rows}>
            {f().rows ? (
              <Textarea
                id={inputId(f().key)}
                rows={f().rows}
                lang={props.locale}
                class="placeholder:italic"
                value={values()[f().key] ?? ""}
                placeholder={f().base ?? ""}
                onInput={(e) => setValues({ ...values(), [f().key]: e.currentTarget.value })}
                onBlur={commit}
              />
            ) : (
              <Input
                id={inputId(f().key)}
                lang={props.locale}
                class="placeholder:italic"
                value={values()[f().key] ?? ""}
                placeholder={f().base ?? ""}
                onInput={(e) => setValues({ ...values(), [f().key]: e.currentTarget.value })}
                onBlur={commit}
                onKeyDown={(e) => e.key === "Enter" && e.currentTarget.blur()}
              />
            )}
          </Field>
        )}
      </For>
      <div class="grid grid-cols-[84px_minmax(0,1fr)] gap-x-2">
        <span />
        <p class="text-[11px] text-muted-foreground">
          {name()}: an empty field shows the {languageName(props.defaultLanguage)} text (in grey italics).
          <Show when={exists()}>
            {" "}
            <button type="button" class="text-primary hover:underline" onClick={remove}>
              Remove the translation
            </button>
          </Show>
        </p>
      </div>
    </>
  );
}

/**
 * Translatable part of an inspector: with a single site language, only the base fields (`children`); with several,
 * language tabs above them, and the translated fields in place of the base ones for another language.
 */
export function Translatable(props: {
  kind: TranslatedKind;
  id: number;
  fields: TranslatedField[];
  save: (fn: () => Promise<unknown>) => Promise<void>;
  children: JSX.Element;
}) {
  const langs = useSiteLanguages();
  const rows = translationsQuery<PhotoTranslation | AlbumTranslation | CategoryTranslation>(props.kind, () =>
    langs.several() ? props.id : null,
  );
  const active = () => editedLanguage(langs.all(), langs.default());
  const translated = createMemo(() =>
    translatedLocales(
      rows.data,
      props.fields.map((f) => f.key),
    ),
  );
  // Remounts the fields for another item or language (their values are read once).
  const key = () => (active() !== langs.default() && rows.data ? `${props.id}:${active()}` : null);
  return (
    <>
      <Show when={langs.several()}>
        <Field label="Language">
          <LanguageTabs
            languages={langs.all()}
            defaultLanguage={langs.default()}
            active={active()}
            translated={translated()}
            onChange={(code) => chooseLanguage(code, langs.default())}
          />
        </Field>
      </Show>
      <Show
        when={active() === langs.default()}
        fallback={
          <Show when={key()} keyed fallback={<p class="text-xs text-muted-foreground">Loading…</p>}>
            {(_key: string) => (
              <TranslationFields
                kind={props.kind}
                id={props.id}
                locale={active()}
                defaultLanguage={langs.default()}
                fields={props.fields}
                row={untrack(() => rows.data?.find((r) => r.locale === active()))}
                save={props.save}
              />
            )}
          </Show>
        }
      >
        {props.children}
      </Show>
    </>
  );
}
