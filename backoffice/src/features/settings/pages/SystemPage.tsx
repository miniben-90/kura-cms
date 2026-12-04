import { Show } from "solid-js";
import { Loading, SettingRow, SettingsPage } from "@/components/settings-page";
import { Button } from "@/components/ui/button";
import { useAsyncAction } from "@/lib/action";
import { formatBytes } from "@/lib/dates";
import { plural } from "@/lib/text";
import { systemQuery, useSettingsActions } from "../queries";

export function SystemPage() {
  const actions = useSettingsActions();
  const { busy, run } = useAsyncAction();
  const system = systemQuery();
  const purgePages = () => run(actions.purgePageCache, "Page cache emptied");
  const row = (label: string, value: string, help?: string) => (
    <SettingRow label={label} help={help}>
      <div class="pt-1.5 text-[13px]">{value}</div>
    </SettingRow>
  );
  return (
    <SettingsPage title="System" intro="Server status and maintenance.">
      <Show when={system.data} fallback={<Loading failed={system.isError} />}>
        {(s) => (
          <>
            {row("Version", s().version)}
            {row(
              "Database",
              s().database ? "Connected" : "Unreachable",
              s().database ? undefined : "The public site and the administration will not work until the database answers.",
            )}
            {row("Content", `${plural(s().photos, "photo")}, ${plural(s().albums, "collection")}`)}
            {row(
              "Derived images",
              `${plural(s().image_cache_files, "file")}, ${formatBytes(s().image_cache_bytes)}`,
              "Recreated on demand; emptied from the Images page.",
            )}
            <SettingRow
              label="Page cache"
              help="Pages of the public site kept in memory. It empties itself on every change made here; this button is useful after changing a theme's files."
            >
              <div class="flex items-center gap-4">
                <span class="text-[13px]">{s().page_cache ? "Enabled" : "Disabled"}</span>
                <Button variant="secondary" size="sm" onClick={purgePages} disabled={!s().page_cache || busy()}>
                  Empty the page cache
                </Button>
              </div>
            </SettingRow>
            <SettingRow
              label="License"
              help="kura-cms is free software. The licenses of the third-party software it includes are in /app/licenses in the Docker image."
            >
              <a
                class="text-[13px] text-primary hover:underline"
                href="https://www.gnu.org/licenses/agpl-3.0.html"
                target="_blank"
                rel="noopener noreferrer"
              >
                {s().license}
              </a>
            </SettingRow>
            <SettingRow
              label="Source code"
              help="If you modify kura-cms, the AGPL (section 13) asks that people using it over the network can get the source code of the version you run."
            >
              <Show
                when={s().source_url}
                fallback={
                  <span class="text-[13px] text-muted-foreground" data-testid="source-url-missing">
                    Not configured: set the SOURCE_URL variable to the address of your source code.
                  </span>
                }
              >
                {(url) => (
                  <a
                    class="text-[13px] text-primary hover:underline"
                    href={url()}
                    target="_blank"
                    rel="noopener noreferrer"
                    data-testid="source-url"
                  >
                    {url()}
                  </a>
                )}
              </Show>
            </SettingRow>
            <SettingRow label="API contract" help="Full description of the API, for developers.">
              <a class="text-[13px] text-primary hover:underline" href="/api/openapi.json" target="_blank" rel="noopener">
                /api/openapi.json
              </a>
            </SettingRow>
          </>
        )}
      </Show>
    </SettingsPage>
  );
}
