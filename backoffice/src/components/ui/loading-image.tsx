import { ImageOff } from "@lucide/solid";
import type { JSX } from "@solidjs/web";
import { createSignal, omit, Show } from "solid-js";
import { cn } from "@/lib/utils";

type LoadingImageProps = Omit<JSX.ImgHTMLAttributes<HTMLImageElement>, "src" | "onLoad" | "onError"> & {
  src: string;
  /** Shown instead of the image when it cannot be loaded (default: a "preview unavailable" icon). */
  fallback?: JSX.Element;
  /** Classes of the placeholder (by default it fills the positioned parent). */
  placeholderClass?: string;
};

/**
 * An `<img>` with a loading state: a pulsing placeholder until it has loaded, then a short fade-in; an icon when it
 * fails. **The parent must be positioned** (`relative`/`absolute`): the placeholder fills it, since the image has
 * no size before it loads. The state belongs to the current `src`: another photo in the same element starts over.
 */
export function LoadingImage(props: LoadingImageProps) {
  const rest = omit(props, "class", "fallback", "placeholderClass");
  // The `src` that loaded (or failed): comparing with the current one avoids an effect that resets on change.
  const [loadedSrc, setLoadedSrc] = createSignal<string | undefined>(undefined, { equals: false });
  const [failedSrc, setFailedSrc] = createSignal<string | undefined>(undefined, { equals: false });
  const loaded = () => loadedSrc() === props.src;
  const failed = () => failedSrc() === props.src;

  return (
    <Show
      when={!failed()}
      fallback={props.fallback ?? <ImageOff class="size-5 text-muted-foreground" aria-label="Preview unavailable" role="img" />}
    >
      <Show when={!loaded()}>
        <span
          aria-hidden="true"
          class={cn("pointer-events-none absolute inset-0 bg-white/[0.07] motion-safe:animate-pulse", props.placeholderClass)}
          data-loading-placeholder=""
        />
      </Show>
      <img
        {...rest}
        class={cn("transition-opacity duration-300", loaded() ? "opacity-100" : "opacity-0", props.class)}
        onLoad={() => setLoadedSrc(props.src)}
        onError={() => setFailedSrc(props.src)}
      />
    </Show>
  );
}
