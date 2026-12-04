import { For, Show } from "solid-js";
import { Checkbox } from "@/components/ui/checkbox";
import { Select } from "@/components/ui/input";
import { LICENSES } from "@/lib/license";
import { Loading, SaveBar, SettingRow, SettingsPage } from "@/components/settings-page";
import { DOWNLOADS, VISIBILITIES } from "@/lib/options";
import { createSettingsForm } from "@/api/settings";

export function ImportPage() {
  const form = createSettingsForm({
    "import.license": "all",
    "import.published_from_capture": false,
    "import.visibility": "private",
    "import.collection_visibility": "private",
    "import.max_download": "none",
  });
  const visibilityHelp = (
    <>
      <b>Public</b>: visible to everyone, search engines included. <b>Unlisted</b>: hidden from visitors like private (even at its address),
      kept apart in the administration. <b>Private</b>: visible only to you in the administration.
    </>
  );
  return (
    <SettingsPage
      title="Import"
      intro="Settings applied by default to new photos and collections. To be safe, everything is private until you decide otherwise."
    >
      <Show when={form.ready()} fallback={<Loading failed={form.failed()} />}>
        <SettingRow label="License" for="imp-license" help="All rights reserved, or a Creative Commons license that allows reuse.">
          <Select
            id="imp-license"
            class="max-w-md"
            value={form.value<string>("import.license")}
            onChange={(e) => form.set("import.license", e.currentTarget.value)}
          >
            <For each={LICENSES} keyed={(l) => l.value}>
              {(l) => <option value={l().value}>{l().label}</option>}
            </For>
          </Select>
        </SettingRow>
        <SettingRow label="Publication date" help="Photos are ordered in the site's timeline by their publication date.">
          <Checkbox
            checked={form.value<boolean>("import.published_from_capture")}
            onChange={(v) => form.set("import.published_from_capture", v)}
          >
            Use the capture date as the publication date
          </Checkbox>
        </SettingRow>
        <SettingRow label="Visibility (photos)" for="imp-vis" help={visibilityHelp}>
          <Select
            id="imp-vis"
            class="w-48"
            value={form.value<string>("import.visibility")}
            onChange={(e) => form.set("import.visibility", e.currentTarget.value)}
          >
            <For each={VISIBILITIES} keyed={(v) => v.value}>
              {(v) => <option value={v().value}>{v().label}</option>}
            </For>
          </Select>
        </SettingRow>
        <SettingRow label="Visibility (collections)" for="imp-cvis" help="For albums and sets created without a visibility.">
          <Select
            id="imp-cvis"
            class="w-48"
            value={form.value<string>("import.collection_visibility")}
            onChange={(e) => form.set("import.collection_visibility", e.currentTarget.value)}
          >
            <For each={VISIBILITIES} keyed={(v) => v.value}>
              {(v) => <option value={v().value}>{v().label}</option>}
            </For>
          </Select>
        </SettingRow>
        <SettingRow
          label="Maximum download"
          for="imp-dl"
          help="Largest size visitors can download. Your theme must offer downloads for this to apply."
        >
          <Select
            id="imp-dl"
            class="w-64"
            value={form.value<string>("import.max_download")}
            onChange={(e) => form.set("import.max_download", e.currentTarget.value)}
          >
            <For each={DOWNLOADS} keyed={(d) => d.value}>
              {(d) => <option value={d().value}>{d().label}</option>}
            </For>
          </Select>
        </SettingRow>
        <SaveBar dirty={form.dirty()} saving={form.saving()} error={form.error()} onSave={() => form.save()} />
      </Show>
    </SettingsPage>
  );
}
