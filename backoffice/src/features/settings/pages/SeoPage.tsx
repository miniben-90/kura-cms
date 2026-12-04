import { createSignal, Show } from "solid-js";
import { Input, Textarea } from "@/components/ui/input";
import { effectiveLanguages, languageName } from "@/lib/languages";
import { initialSeo, SEO_LIMITS, seoFallback, setSeoField, type SeoField } from "../seo";
import { LanguageTabs } from "@/components/language-tabs";
import { Loading, SaveBar, SettingRow, SettingsPage } from "@/components/settings-page";
import { createSettingsForm } from "@/api/settings";

export function SeoPage() {
  const form = createSettingsForm({
    "site.seo": {},
    "site.language": "en",
    "site.languages": [],
    "site.title": "",
    "site.description": "",
  });
  const def = () => form.value<string>("site.language");
  const languages = () => effectiveLanguages(def(), form.value<unknown>("site.languages"));
  const seo = () => initialSeo(form.value<unknown>("site.seo"), def(), form.value("site.title"), form.value("site.description"));
  const [tab, setTab] = createSignal<string | null>(null);
  const current = () => {
    const t = tab();
    return t && languages().includes(t) ? t : def();
  };
  const field = (f: SeoField) => seo()[current()]?.[f] ?? "";
  const placeholder = (f: SeoField) => seoFallback(seo(), current(), def(), f) ?? "";
  const set = (f: SeoField, v: string) => form.set("site.seo", setSeoField(seo(), current(), f, v));
  const counter = (f: SeoField) => `${field(f).length} / ${SEO_LIMITS[f]}`;
  return (
    <SettingsPage
      title="SEO"
      intro="Title, description and keywords of the site, per language: used in the page titles, the feeds, search engines and social networks."
    >
      <Show when={form.ready()} fallback={<Loading failed={form.failed()} />}>
        <LanguageTabs languages={languages()} default={def()} current={current()} onSelect={setTab} />
        <Show when={current() !== def()}>
          <p class="text-xs text-muted-foreground">An empty field shows the {languageName(def())} value (in grey).</p>
        </Show>
        <SettingRow label="Site title" for="seo-title" help={<>Shown in the header, the browser tabs and the feeds. {counter("title")}</>}>
          <Input
            id="seo-title"
            value={field("title")}
            placeholder={placeholder("title")}
            onInput={(e) => set("title", e.currentTarget.value)}
            maxlength={SEO_LIMITS.title}
          />
        </SettingRow>
        <SettingRow label="Description" for="seo-desc" help={<>Summary for search engines and social networks. {counter("description")}</>}>
          <Textarea
            id="seo-desc"
            rows={3}
            value={field("description")}
            placeholder={placeholder("description")}
            onInput={(e) => set("description", e.currentTarget.value)}
            maxlength={SEO_LIMITS.description}
          />
        </SettingRow>
        <SettingRow
          label="Keywords"
          for="seo-keywords"
          help={<>Comma-separated. The main search engines ignore this tag; some others still read it. {counter("keywords")}</>}
        >
          <Input
            id="seo-keywords"
            value={field("keywords")}
            placeholder={placeholder("keywords")}
            onInput={(e) => set("keywords", e.currentTarget.value)}
            maxlength={SEO_LIMITS.keywords}
          />
        </SettingRow>
        <SaveBar dirty={form.dirty()} saving={form.saving()} error={form.error()} onSave={() => form.save()} />
      </Show>
    </SettingsPage>
  );
}
