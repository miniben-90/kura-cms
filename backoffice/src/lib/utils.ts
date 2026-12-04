import { clsx, type ClassValue } from "clsx";
import { twMerge } from "tailwind-merge";

/** Merges Tailwind classes, resolving conflicts (the last one wins). */
export function cn(...inputs: ClassValue[]) {
  return twMerge(clsx(inputs));
}

/**
 * Value of a boolean ARIA state (`aria-expanded`, `aria-pressed`…). Solid 2 removes an attribute set to `false`,
 * and a missing `aria-expanded` does not mean "collapsed": the states are written as the strings `"true"` /
 * `"false"`. `undefined` (state not applicable) leaves the attribute out.
 */
export function aria(value: boolean | undefined | null): "true" | "false" | undefined {
  return value === undefined || value === null ? undefined : value ? "true" : "false";
}
