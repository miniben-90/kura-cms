import type { Visibility } from "@/api/client";

/** Labels of the visibilities, with the API values. */
export const VISIBILITIES: { value: Visibility; label: string }[] = [
  { value: "public", label: "Public" },
  { value: "unlisted", label: "Unlisted" },
  { value: "private", label: "Private" },
];

/** Largest size visitors can download, with the API values. */
export const DOWNLOADS: { value: string; label: string }[] = [
  { value: "none", label: "None" },
  { value: "original", label: "Original" },
  { value: "huge", label: "Huge (2048 px)" },
  { value: "xlarge", label: "Extra large (1600 px)" },
  { value: "large", label: "Large (1024 px)" },
  { value: "medium_large", label: "Medium+ (800 px)" },
  { value: "medium", label: "Medium (480 px)" },
];
