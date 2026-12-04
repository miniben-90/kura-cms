import { Progress as K } from "@kobalte/core/progress";
import { cn } from "@/lib/utils";

export function Progress(props: { value: number; class?: string; tone?: "default" | "error" | "done" }) {
  return (
    <K value={props.value} minValue={0} maxValue={100} class={cn("w-full", props.class)}>
      <K.Track class="h-1 overflow-hidden rounded-full bg-border">
        <K.Fill
          class={cn(
            "h-full rounded-full transition-[width]",
            props.tone === "error" ? "bg-destructive" : props.tone === "done" ? "bg-emerald-500" : "bg-primary",
          )}
          style={{ width: "var(--kb-progress-fill-width)" }}
        />
      </K.Track>
    </K>
  );
}
