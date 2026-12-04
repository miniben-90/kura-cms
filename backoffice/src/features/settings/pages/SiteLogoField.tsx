import { ImageUp, Trash2 } from "@lucide/solid";
import { Show } from "solid-js";
import { Button } from "@/components/ui/button";
import { notify } from "@/components/ui/toast";
import { useAsyncAction } from "@/lib/action";
import { cn } from "@/lib/utils";
import { type LogoVariant, SITE_LOGO_MAX_BYTES, type SiteLogo, siteLogoQuery, useSettingsActions } from "../queries";

const ACCEPT = "image/png,image/jpeg,image/webp";

type LogoImage = NonNullable<SiteLogo["light"]>;

/** The logo as a theme header shows it (40 px high), on the background of one color scheme. */
function Preview(props: { image: LogoImage | null | undefined; dark: boolean; note?: string; empty: string }) {
  return (
    <div
      class={cn(
        "flex h-20 min-w-0 flex-1 flex-col justify-center gap-1 rounded-md border border-border px-4",
        props.dark ? "bg-[#202124] text-white/70" : "bg-white text-black/60",
      )}
    >
      <Show when={props.image} fallback={<span class="text-xs">{props.empty}</span>}>
        {(img) => (
          <img
            src={img().src}
            srcset={img().srcset}
            sizes={`${Math.round((40 * img().width) / img().height)}px`}
            width={img().width}
            height={img().height}
            alt=""
            draggable="false"
            onDragStart={(e) => e.preventDefault()}
            class="h-10 w-auto max-w-full object-contain object-left"
          />
        )}
      </Show>
      <Show when={props.note}>
        <span class="text-[11px]">{props.note}</span>
      </Show>
    </div>
  );
}

/** Upload / Replace and Remove of one variant. */
function Actions(props: { variant: LogoVariant; uploaded: boolean; label: string; disabled?: boolean }) {
  const actions = useSettingsActions();
  const { busy, run } = useAsyncAction();
  let input: HTMLInputElement | undefined;
  const what = () => (props.variant === "light" ? "Logo" : "Dark mode logo");
  const pick = (file: File | undefined) => {
    if (!file) return;
    if (file.size > SITE_LOGO_MAX_BYTES) {
      notify("The image is larger than 5 MB.", "error");
      return;
    }
    void run(() => actions.uploadSiteLogo(props.variant, file), `${what()} saved`);
  };
  return (
    <div class="flex flex-wrap gap-2">
      <input
        ref={input}
        type="file"
        accept={ACCEPT}
        class="hidden"
        aria-label={`${props.label} file`}
        onChange={(e) => {
          pick(e.currentTarget.files?.[0]);
          e.currentTarget.value = "";
        }}
      />
      {/* Short visible text (two columns side by side); the full name for screen readers. */}
      <Button
        size="sm"
        variant="secondary"
        disabled={busy() || props.disabled}
        aria-label={`${props.uploaded ? "Replace" : "Upload"} ${props.label.toLowerCase()}…`}
        onClick={() => input?.click()}
      >
        <ImageUp class="size-3.5" /> {props.uploaded ? "Replace…" : "Upload…"}
      </Button>
      <Show when={props.uploaded}>
        <Button
          size="sm"
          variant="ghost"
          disabled={busy()}
          aria-label={`Remove the ${props.label.toLowerCase()}`}
          onClick={() => void run(() => actions.removeSiteLogo(props.variant), `${what()} removed`)}
        >
          <Trash2 class="size-3.5" /> Remove
        </Button>
      </Show>
    </div>
  );
}

/**
 * Site logo (`site/logo.rs`): the logo, and its optional variant for dark mode, each previewed as a header shows it on a
 * light and a dark background. Without a dark variant, the logo itself is previewed on the dark background, so a logo
 * that vanishes there shows it. The theme decides where it appears (the default theme: its "Header and footer" setting).
 */
export function SiteLogoField() {
  const logo = siteLogoQuery();
  const light = () => logo.data?.light;
  const dark = () => logo.data?.dark;
  return (
    <div class="space-y-3" data-testid="site-logo">
      <div class="flex flex-col gap-3 sm:flex-row">
        <div class="min-w-0 flex-1 space-y-2" data-testid="site-logo-light">
          <Preview image={light()} dark={false} empty="No logo: the site title is shown." />
          <Actions variant="light" uploaded={!!light()} label="Logo" />
        </div>
        <div class="min-w-0 flex-1 space-y-2" data-testid="site-logo-dark">
          <Preview
            image={dark() ?? light()}
            dark
            empty="No logo"
            note={dark() ? (light() ? undefined : "Shown once a logo is uploaded.") : light() ? "Dark mode: the logo itself." : undefined}
          />
          <Actions variant="dark" uploaded={!!dark()} label="Dark variant" disabled={!light() && !dark()} />
        </div>
      </div>
    </div>
  );
}
