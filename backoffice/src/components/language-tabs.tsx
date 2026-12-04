import { For, Show } from "solid-js";
import { languageName } from "@/lib/languages";
import { aria, cn } from "@/lib/utils";

/** Tab bar of the site languages (SEO, theme settings): the default language is marked "default". */
export function LanguageTabs(props: { languages: readonly string[]; default: string; current: string; onSelect: (code: string) => void }) {
  return (
    <div class="flex flex-wrap gap-1 border-b border-border" role="tablist" aria-label="Language">
      <For each={props.languages}>
        {(code) => (
          <button
            type="button"
            role="tab"
            aria-selected={aria(props.current === code)}
            class={cn(
              "-mb-px border-b-2 px-3 py-1.5 text-[13px]",
              props.current === code ? "border-primary font-semibold" : "border-transparent text-muted-foreground hover:text-foreground",
            )}
            onClick={() => props.onSelect(code)}
          >
            {languageName(code)}
            <Show when={code === props.default}>
              <span class="ml-1.5 text-xs font-normal text-muted-foreground">default</span>
            </Show>
          </button>
        )}
      </For>
    </div>
  );
}
