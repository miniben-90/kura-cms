/** Error returned by the API: `{ error: { code, message } }`. */
export class ApiError extends Error {
  constructor(
    public status: number,
    public code: string,
    message: string,
  ) {
    super(message);
  }
}

/** Message to show for any thrown value (API error, network error, other). */
export function errorMessage(e: unknown): string {
  return e instanceof Error ? e.message : String(e);
}

/** Body of an API error response, when it has the expected shape. */
export function parseErrorBody(body: unknown): { code?: string; message?: string } {
  if (typeof body !== "object" || body === null || !("error" in body)) return {};
  const error = body.error;
  if (typeof error !== "object" || error === null) return {};
  const { code, message } = error as Record<string, unknown>;
  return { code: typeof code === "string" ? code : undefined, message: typeof message === "string" ? message : undefined };
}

export function loginUrl(): string {
  const here = window.location.pathname + window.location.search;
  return `/admin/login?next=${encodeURIComponent(here)}`;
}

/**
 * Does this error response mean the session is gone? A 401 `invalid_credentials` is a wrong password typed in a form
 * (e.g. the current password of a password change): the session is still valid, the form shows the error.
 */
export function isSessionLost(status: number, code: string | undefined): boolean {
  return status === 401 && code !== "invalid_credentials";
}

/** JSON API call. An expired session (401) sends back to the login page. */
export async function api<T = void>(path: string, init?: RequestInit): Promise<T> {
  // `Headers` accepts every `HeadersInit` form (object, array, `Headers`); a spread would lose the last two.
  const headers = new Headers(init?.headers);
  if (!headers.has("Accept")) headers.set("Accept", "application/json");
  const res = await fetch(`/api${path}`, { credentials: "same-origin", ...init, headers });
  if (!res.ok) {
    const body = parseErrorBody(await res.json().catch(() => null));
    if (isSessionLost(res.status, body.code)) {
      window.location.assign(loginUrl());
      throw new ApiError(401, "unauthorized", "Session expired");
    }
    throw new ApiError(res.status, body.code ?? "unknown", body.message ?? res.statusText);
  }
  if (res.status === 204) return undefined as T;
  return (await res.json()) as T;
}

export const json = (method: string, body: unknown): RequestInit => ({
  method,
  headers: { "Content-Type": "application/json" },
  body: JSON.stringify(body),
});

// Types generated from the server's OpenAPI contract (`yarn gen:api`, openapi-typesafe, source: ../docs/openapi.yaml).
import type { components } from "./schema";

export type Schemas = components["schemas"];
export type Health = Schemas["Health"];
export type User = Schemas["UserDto"];
export type Photo = Schemas["PhotoDto"];
export type PhotoDetail = Schemas["PhotoDetail"];
export type Album = Schemas["AlbumDto"];
export type AlbumDetail = Schemas["AlbumDetail"];
export type AlbumNode = Schemas["AlbumNode"];
export type Text = Schemas["TextDto"];
export type Tag = Schemas["TagDto"];
export type Category = Schemas["CategoryDto"];
export type PageMeta = Schemas["PageMeta"];
export type MediaUrls = Schemas["MediaUrls"];
export type Exif = Schemas["ExifDto"];
export type Redirect = Schemas["RedirectDto"];
export type ThemeInfo = Schemas["ThemeInfo"];
export type ThemeDetail = Schemas["ThemeDetail"];
export type ArchiveYear = Schemas["ArchiveYear"];
export type AlbumCard = Schemas["AlbumCard"];
export type TrashContent = Schemas["TrashContent"];
export type ApiToken = Schemas["ApiTokenDto"];
export type CreatedToken = Schemas["CreatedToken"];
export type Setting = Schemas["SettingDto"];
export type SystemInfo = Schemas["SystemInfo"];
export type Visibility = Photo["visibility"];
export type MaxDownload = Photo["max_download"];

/** Envelope of every API list. */
export interface Page<T> {
  data: T[];
  meta: PageMeta;
}
