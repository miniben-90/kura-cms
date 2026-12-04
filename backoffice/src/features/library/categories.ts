import type { Category } from "@/api/client";
import { plural } from "@/lib/text";

/** What a category holds, in words ("3 photos, 1 album"), or `null` when nothing (or unknown: no `usage`). */
export function usageText(usage: Category["usage"]): string | null {
  if (!usage) return null;
  const parts = [
    [usage.photos, "photo"],
    [usage.albums, "album"],
    [usage.texts, "text"],
  ] as const;
  const shown = parts.filter(([n]) => n > 0).map(([n, word]) => plural(n, word));
  return shown.length > 0 ? shown.join(", ") : null;
}

/** An existing category of that title (case and surrounding spaces ignored): reused rather than duplicated. */
export function findCategory(all: readonly Category[], title: string): Category | undefined {
  const t = title.trim().toLowerCase();
  return all.find((c) => c.title.trim().toLowerCase() === t);
}
