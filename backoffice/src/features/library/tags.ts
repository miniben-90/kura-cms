import type { Tag } from "@/api/client";

/** Longest tag name the server accepts (characters). */
export const TAG_MAX = 60;

/** A tag name as the server stores it: spaces trimmed and collapsed. */
export function normalizeTag(name: string): string {
  return name.split(/\s+/).filter(Boolean).join(" ");
}

/** Lower case without accents: "Nébuleuse" and "nebuleuse" match. */
function fold(s: string): string {
  return s.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();
}

/** Tags whose name contains `filter` (case and accents ignored). */
export function filterTags(all: readonly Tag[], filter: string): Tag[] {
  const f = fold(filter.trim());
  return f ? all.filter((t) => fold(t.name).includes(f)) : [...all];
}

export type TagSort = "name" | "most" | "least";

/** Number of items carrying the tag (photos, albums, texts). */
export function tagUses(t: Tag): number {
  return t.usage ? t.usage.photos + t.usage.albums + t.usage.texts : 0;
}

/** Sorted copy: by name, or by number of uses (then by name). */
export function sortTags(list: readonly Tag[], sort: TagSort): Tag[] {
  const byName = (a: Tag, b: Tag) => a.name.localeCompare(b.name);
  const sign = sort === "most" ? -1 : 1;
  return [...list].sort(sort === "name" ? byName : (a, b) => sign * (tagUses(a) - tagUses(b)) || byName(a, b));
}

/** What typing `typed` as the new name of `tag` does. */
export type RenameOutcome =
  | { kind: "unchanged" }
  | { kind: "invalid"; reason: string }
  | { kind: "rename"; name: string }
  /** Another tag already has that name (case ignored, as on the server): the two become one. */
  | { kind: "merge"; into: Tag };

export function renameOutcome(all: readonly Tag[], tag: Tag, typed: string): RenameOutcome {
  const name = normalizeTag(typed);
  if (name === tag.name) return { kind: "unchanged" };
  if (!name) return { kind: "invalid", reason: "A tag needs a name." };
  // Code points, as the server counts them.
  if (Array.from(name).length > TAG_MAX) return { kind: "invalid", reason: `A tag has at most ${TAG_MAX} characters.` };
  const lower = name.toLowerCase();
  const into = all.find((t) => t.id !== tag.id && t.name.toLowerCase() === lower);
  return into ? { kind: "merge", into } : { kind: "rename", name };
}
