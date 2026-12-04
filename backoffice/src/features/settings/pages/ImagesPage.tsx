import { Trash2 } from "@lucide/solid";
import { createSignal, Show } from "solid-js";
import { createSettingsForm } from "@/api/settings";
import { Loading, SaveBar, SettingRow, SettingsPage } from "@/components/settings-page";
import { Button } from "@/components/ui/button";
import { ConfirmDialog } from "@/components/ui/confirm-dialog";
import { Input } from "@/components/ui/input";
import { notify } from "@/components/ui/toast";
import { useAsyncAction } from "@/lib/action";
import { formatBytes } from "@/lib/dates";
import { plural } from "@/lib/text";
import { systemQuery, useSettingsActions } from "../queries";

export function ImagesPage() {
  const actions = useSettingsActions();
  const { busy, run } = useAsyncAction();
  const form = createSettingsForm({ "image.jpeg_quality": 85, "image.webp_quality": 80 });
  const system = systemQuery();
  const [confirm, setConfirm] = createSignal(false);
  const purge = async () => {
    await run(async () => {
      const r = await actions.purgeImageCache();
      notify(`${plural(r.files, "image")} removed from the cache (${formatBytes(r.bytes)}): they will be recreated on demand`);
    });
    setConfirm(false);
  };
  const quality = (key: string, id: string) => (
    <div class="flex items-center gap-3">
      <input
        id={id}
        type="range"
        min={50}
        max={100}
        step={1}
        value={Math.max(50, form.value<number>(key))}
        onInput={(e) => form.set(key, Number(e.currentTarget.value))}
        class="w-56 accent-[var(--primary)]"
        aria-label={key.endsWith("jpeg_quality") ? "JPEG quality" : "WebP quality"}
      />
      <Input
        type="number"
        min={10}
        max={100}
        class="w-20"
        value={form.value<number>(key)}
        onInput={(e) => form.set(key, Number(e.currentTarget.value))}
        aria-label={`${key} (value)`}
      />
    </div>
  );
  return (
    <SettingsPage title="Images" intro="Quality of the images produced for the site. Originals are never modified.">
      <Show when={form.ready()} fallback={<Loading failed={form.failed()} />}>
        <SettingRow
          label="JPEG quality"
          for="img-jpeg"
          help="From 50 to 100. 85 is a good trade-off between detail and weight; above 92, the visual gain is small for a much higher weight."
        >
          {quality("image.jpeg_quality", "img-jpeg")}
        </SettingRow>
        <SettingRow
          label="WebP quality"
          for="img-webp"
          help="Lighter format served to recent browsers. 80 usually gives a result comparable to JPEG at 85."
        >
          {quality("image.webp_quality", "img-webp")}
        </SettingRow>
        <SettingRow
          label="Images already produced"
          help="A quality change only applies to images produced afterwards. Empty the cache so that existing ones are recreated with the new settings (nothing is lost: originals stay)."
        >
          <div class="flex items-center gap-4">
            <Button variant="secondary" onClick={() => setConfirm(true)} disabled={!system.data || system.data.image_cache_files === 0}>
              <Trash2 /> Empty the image cache
            </Button>
            <span class="text-xs text-muted-foreground" data-testid="image-cache-size">
              {system.data ? `${plural(system.data.image_cache_files, "image")}, ${formatBytes(system.data.image_cache_bytes)}` : "…"}
            </span>
          </div>
        </SettingRow>
        <SaveBar dirty={form.dirty()} saving={form.saving()} error={form.error()} onSave={() => form.save()} />
      </Show>
      <ConfirmDialog
        open={confirm()}
        onOpenChange={setConfirm}
        title="Empty the image cache?"
        confirmLabel="Empty the cache"
        busy={busy()}
        onConfirm={purge}
      >
        All thumbnails and site sizes will be deleted, then recreated as visits come. The site may be a little slower during the
        regeneration.
      </ConfirmDialog>
    </SettingsPage>
  );
}
