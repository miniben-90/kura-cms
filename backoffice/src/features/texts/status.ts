export type TextStatus = "draft" | "scheduled" | "published";

export const STATUS_LABEL: Record<TextStatus, string> = {
  draft: "Draft",
  scheduled: "Scheduled",
  published: "Published",
};

/** State of a text: not published, published but at a future date (scheduled), or online. */
export function textStatus(t: { published: boolean; published_at?: string | null }, now: number = Date.now()): TextStatus {
  if (!t.published) return "draft";
  const at = t.published_at ? Date.parse(t.published_at) : NaN;
  return Number.isFinite(at) && at > now ? "scheduled" : "published";
}

/** `2025-03-04T09:00` (`datetime-local` field, local time) → ISO 8601 UTC; `null` if the entry is empty or unreadable. */
export function localInputToIso(value: string): string | null {
  if (!value) return null;
  const d = new Date(value);
  return Number.isNaN(d.getTime()) ? null : d.toISOString();
}

/** ISO 8601 → `datetime-local` value (local time, without seconds). */
export function isoToLocalInput(iso: string | null | undefined): string {
  if (!iso) return "";
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return "";
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}T${pad(d.getHours())}:${pad(d.getMinutes())}`;
}

/** Label of the publish button according to the state of the text and its draft. */
export function publishLabel(status: TextStatus, unpublishedChanges: boolean): { label: string; disabled: boolean } {
  if (status === "draft") return { label: "Publish", disabled: false };
  if (unpublishedChanges) return { label: "Publish the changes", disabled: false };
  return { label: status === "scheduled" ? "Scheduled" : "Up to date", disabled: true };
}
