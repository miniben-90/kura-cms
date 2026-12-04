import { For, Show } from "solid-js";
import { createSettingsForm } from "@/api/settings";
import { Loading, SaveBar, SettingRow, SettingsPage } from "@/components/settings-page";
import { Checkbox } from "@/components/ui/checkbox";
import { Input, Select } from "@/components/ui/input";
import { effectiveLanguages, languageName, languageOptions } from "@/lib/languages";
import { systemQuery } from "../queries";
import { SiteIconField } from "./SiteIconField";
import { SiteLogoField } from "./SiteLogoField";

export function SitePage() {
  const form = createSettingsForm({ "site.language": "en", "site.languages": [], "site.copyright": "" });
  const system = systemQuery();
  const lang = () => form.value<string>("site.language");
  const enabled = () => effectiveLanguages(lang(), form.value<unknown>("site.languages"));
  const toggle = (code: string, on: boolean) => form.set("site.languages", on ? [...enabled(), code] : enabled().filter((c) => c !== code));
  return (
    <SettingsPage
      title="Site publication"
      intro="What appears on the public site. Titles and descriptions for search engines are under SEO."
    >
      <Show when={form.ready()} fallback={<Loading failed={form.failed()} />}>
        <SettingRow
          label="Site address"
          help={
            <>
              Set in the server configuration (<code>PUBLIC_URL</code>): used for canonical links, the sitemap and the feeds.
            </>
          }
        >
          <div class="rounded-md border border-border bg-background px-2.5 py-1.5 text-[13px] text-muted-foreground">
            {system.data?.public_url ?? "Not set: derived from the request"}
          </div>
        </SettingRow>
        <SettingRow
          label="Icon (favicon)"
          help="Shown in browser tabs, bookmarks and on phone home screens. PNG, JPEG, WebP or GIF (not SVG), 5 MB at most; square, 512 × 512 px recommended: another shape is fitted whole on a transparent square. Saved right away."
        >
          <SiteIconField />
        </SettingRow>
        <SettingRow
          label="Logo"
          help="Shown in the header and footer by themes that support it: the default theme shows it in place of the site title as soon as it is uploaded (“Logo and title” or “Title” in Site → Themes). PNG, JPEG or WebP (not SVG), 5 MB at most, at least 48 px high (192 px or more for sharp screens); a transparent PNG suits every background. A dark variant, if any, replaces it when the visitor's system is in dark mode. Saved right away."
        >
          <SiteLogoField />
        </SettingRow>
        <SettingRow
          label="Default language"
          for="site-lang"
          help="Language of the addresses without prefix (/photos). The other languages get theirs (/en/photos)."
        >
          <Select id="site-lang" class="w-56" value={lang()} onChange={(e) => form.set("site.language", e.currentTarget.value)}>
            <For each={languageOptions(lang())}>{(code) => <option value={code}>{languageName(code)}</option>}</For>
          </Select>
        </SettingRow>
        <SettingRow
          label="Languages"
          help="Languages the site is published in. Photos and albums without a translation fall back to the default language; essays and pages only exist in the languages they are written in."
        >
          <div class="grid grid-cols-3 gap-x-4 gap-y-2" role="group" aria-label="Enabled languages">
            <For each={languageOptions(...enabled())}>
              {(code) => (
                <Checkbox
                  checked={enabled().includes(code)}
                  onChange={(on) => code !== lang() && toggle(code, on)}
                  class={code === lang() ? "flex items-center gap-2 opacity-60" : undefined}
                >
                  <span class="text-[13px]">
                    {languageName(code)} <span class="text-muted-foreground">{code}</span>
                  </span>
                </Checkbox>
              )}
            </For>
          </div>
        </SettingRow>
        <SettingRow
          label="Copyright notice"
          for="site-copy"
          help="For example “© First Last 2026”, shown in the footer by themes that support it."
        >
          <Input
            id="site-copy"
            value={form.value<string>("site.copyright")}
            onInput={(e) => form.set("site.copyright", e.currentTarget.value)}
            maxlength={200}
          />
        </SettingRow>
        <SaveBar dirty={form.dirty()} saving={form.saving()} error={form.error()} onSave={() => form.save()} />
      </Show>
    </SettingsPage>
  );
}
