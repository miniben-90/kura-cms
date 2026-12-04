import { ImageUp, Trash2 } from "@lucide/solid";
import { For, Show } from "solid-js";
import { Button } from "@/components/ui/button";
import { LoadingImage } from "@/components/ui/loading-image";
import { notify } from "@/components/ui/toast";
import { useAsyncAction } from "@/lib/action";
import { cn } from "@/lib/utils";
import { SITE_ICON_MAX_BYTES, siteIconQuery, useSettingsActions } from "../queries";

const ACCEPT = "image/png,image/jpeg,image/webp,image/gif";

/**
 * Site icon (favicon): a preview at the sizes browsers use, on a light and a dark background, then Upload / Replace and
 * Remove. The server makes every size from the uploaded image (`site/icon.rs`); without one, the theme's icon is used.
 */
export function SiteIconField() {
  const icon = siteIconQuery();
  const actions = useSettingsActions();
  const { busy, run } = useAsyncAction();
  let input: HTMLInputElement | undefined;

  const uploaded = () => icon.data?.source === "uploaded";
  const urls = () => icon.data?.urls;
  const pick = (file: File | undefined) => {
    if (!file) return;
    if (file.size > SITE_ICON_MAX_BYTES) {
      notify("The image is larger than 5 MB.", "error");
      return;
    }
    void run(() => actions.uploadSiteIcon(file), "Site icon saved");
  };

  return (
    <div class="space-y-3" data-testid="site-icon">
      <div class="flex items-end gap-3">
        <For each={["bg-white", "bg-[#202124]"]}>
          {(bg) => (
            <div class={cn("flex items-end gap-3 rounded-md border border-border p-3", bg)}>
              <Show when={urls()} fallback={<span class="text-xs text-muted-foreground">No icon</span>}>
                {(u) => (
                  <>
                    {/* The sizes of a browser tab (16), a bookmark (32) and a home screen (64 shown, 180 made). */}
                    <span class="relative block size-4">
                      <LoadingImage src={u().png_32} alt="" class="size-4" />
                    </span>
                    <span class="relative block size-8">
                      <LoadingImage src={u().png_32} alt="" class="size-8" />
                    </span>
                    <span class="relative block size-16 overflow-hidden rounded-[14px]">
                      <LoadingImage src={u().png_180} alt="" class="size-16" />
                    </span>
                  </>
                )}
              </Show>
            </div>
          )}
        </For>
      </div>
      <p class="text-xs text-muted-foreground" data-testid="site-icon-source">
        {uploaded() ? "Your icon." : icon.data?.source === "theme" ? "The theme's default icon." : "No icon."}
      </p>
      <div class="flex gap-2">
        <input
          ref={input}
          type="file"
          accept={ACCEPT}
          class="hidden"
          aria-label="Site icon file"
          onChange={(e) => {
            pick(e.currentTarget.files?.[0]);
            e.currentTarget.value = "";
          }}
        />
        <Button size="sm" variant="secondary" disabled={busy()} onClick={() => input?.click()}>
          <ImageUp class="size-3.5" /> {uploaded() ? "Replace…" : "Upload…"}
        </Button>
        <Show when={uploaded()}>
          <Button size="sm" variant="ghost" disabled={busy()} onClick={() => void run(() => actions.removeSiteIcon(), "Site icon removed")}>
            <Trash2 class="size-3.5" /> Remove
          </Button>
        </Show>
      </div>
    </div>
  );
}
