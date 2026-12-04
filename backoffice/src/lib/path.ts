/** Prefix under which the server serves the application (router `base`). */
export const BASE = "/admin";

/**
 * Path of the application without the `/admin` prefix under which the server serves it.
 * The router (`useLocation`) returns the full path: `/admin/library/album/3`.
 */
export function appPath(pathname: string): string {
  return pathname.replace(/^\/admin(?=\/|$)/, "") || "/";
}

/**
 * Full URL path of an application path (`/library/album/3` → `/admin/library/album/3`), for `<a href>` and
 * `navigate()`. Since Solid Router 2, a path starting with `/` is a full path, **not** relative to the router `base`:
 * every internal link and navigation goes through this function.
 */
export function appHref(path: string): string {
  if (path === "/" || path === "") return BASE;
  return `${BASE}${path.startsWith("/") ? path : `/${path}`}`;
}
