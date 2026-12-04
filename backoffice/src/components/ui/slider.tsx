import { cn } from "@/lib/utils";

/**
 * Single-value slider: a native `<input type="range">` (keyboard, pointer, touch and `role="slider"` from the browser).
 * Kobalte 2 alpha's `Slider` did not move (its thumb never became editable) and wrote its own state back from an effect
 * (`STRICT_READ_UNTRACKED`, `EFFECT_WRITES_OWN_SOURCE`, `EFFECT_RELAY_TEAR`). Controlled: `value` in, `onChange` out, no
 * local state. The filled part of the track is a gradient up to `--fill` (set through the CSSOM, CSP-safe).
 */
export function Slider(props: {
  value: number;
  min: number;
  max: number;
  step?: number;
  onChange: (v: number) => void;
  label: string;
  class?: string;
}) {
  const fill = () => `${(((props.value - props.min) / (props.max - props.min || 1)) * 100).toFixed(2)}%`;
  return (
    <input
      type="range"
      class={cn(
        "h-1 cursor-pointer appearance-none rounded-full outline-none",
        "bg-[linear-gradient(to_right,var(--color-muted-foreground)_var(--fill),var(--color-border)_var(--fill))]",
        "[&::-webkit-slider-thumb]:size-3 [&::-webkit-slider-thumb]:appearance-none [&::-webkit-slider-thumb]:rounded-full [&::-webkit-slider-thumb]:bg-primary",
        "[&::-moz-range-thumb]:size-3 [&::-moz-range-thumb]:rounded-full [&::-moz-range-thumb]:border-0 [&::-moz-range-thumb]:bg-primary",
        "focus-visible:[&::-webkit-slider-thumb]:ring-2 focus-visible:[&::-webkit-slider-thumb]:ring-ring",
        "focus-visible:[&::-moz-range-thumb]:ring-2 focus-visible:[&::-moz-range-thumb]:ring-ring",
        props.class ?? "w-28",
      )}
      style={{ "--fill": fill() }}
      min={props.min}
      max={props.max}
      step={props.step ?? 1}
      value={props.value}
      aria-label={props.label}
      onInput={(e) => props.onChange(Number(e.currentTarget.value))}
    />
  );
}
