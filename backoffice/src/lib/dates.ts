const dayFormat = new Intl.DateTimeFormat("en-GB", { day: "numeric", month: "short", year: "numeric", timeZone: "UTC" });
const monthFormat = new Intl.DateTimeFormat("en-GB", { month: "long", timeZone: "UTC" });

/** "11 May 2024" (in UTC, like the archive groups). Missing value: "—". */
export function formatDay(iso: string | null | undefined): string {
  if (!iso) return "—";
  const d = new Date(iso);
  return Number.isNaN(d.getTime()) ? "—" : dayFormat.format(d);
}

/** Month name (1 to 12), capitalized: "May". */
export function monthName(month: number): string {
  const name = monthFormat.format(new Date(Date.UTC(2000, month - 1, 1)));
  return name.charAt(0).toUpperCase() + name.slice(1);
}

/** Bounds [start, end[ in UTC of a year or a month, in RFC 3339 format. */
export function periodRange(year: number, month?: number): { after: string; before: string } {
  const start = month ? Date.UTC(year, month - 1, 1) : Date.UTC(year, 0, 1);
  const end = month ? Date.UTC(year, month, 1) : Date.UTC(year + 1, 0, 1);
  return { after: new Date(start).toISOString(), before: new Date(end).toISOString() };
}

/** The "latest import": everything uploaded in the 30 minutes before the latest upload. */
export function lastImportSince(latestUploadIso: string): string {
  return new Date(new Date(latestUploadIso).getTime() - 30 * 60 * 1000).toISOString();
}

/** Readable size: "6.5 MB". */
export function formatBytes(n: number): string {
  if (n < 1024) return `${n} B`;
  const units = ["KB", "MB", "GB", "TB"];
  let v = n / 1024;
  let i = 0;
  while (v >= 1024 && i < units.length - 1) {
    v /= 1024;
    i++;
  }
  return `${v.toLocaleString("en-GB", { maximumFractionDigits: v < 10 ? 1 : 0 })} ${units[i]}`;
}

/** `2024-05-11T22:10:00+00:00` → value of an `<input type="datetime-local">` (local time). */
export function toLocalInput(iso: string | null | undefined): string {
  if (!iso) return "";
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return "";
  const p = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}T${p(d.getHours())}:${p(d.getMinutes())}`;
}

/** Value of an `<input type="datetime-local">` → ISO 8601 (UTC), or `null` if empty or invalid. */
export function fromLocalInput(value: string): string | null {
  if (!value) return null;
  const d = new Date(value);
  return Number.isNaN(d.getTime()) ? null : d.toISOString();
}
