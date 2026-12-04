import { useQueryClient } from "@tanstack/solid-query";
import type { Accessor } from "solid-js";
import { api, json, type Page, type Redirect, type Schemas, type ThemeDetail, type ThemeInfo } from "@/api/client";
import { useQuery } from "@/api/query";
import { uiLanguage } from "@/lib/ui-language";
import type { ThemeTranslations, ThemeValues } from "./logic";

export const sk = {
  redirects: ["redirects"] as const,
  themes: ["themes"] as const,
  /** Every language of a theme's detail (prefix of `themeIn`): what a write invalidates. */
  theme: (name: string) => ["theme", name] as const,
  themeIn: (name: string, lang: string) => ["theme", name, lang] as const,
  anyTheme: ["theme"] as const,
  installation: ["themes-installation"] as const,
};

export type InstallReport = Schemas["InstallReport"];

export type NewRedirect = Schemas["CreateRedirect"];

export const REDIRECTS_PER_PAGE = 25;

/** One page of redirects, optionally filtered by a search on both paths. */
export function redirectsQuery(page: Accessor<number>, search: Accessor<string>) {
  return useQuery(() => {
    // Frozen here: see docs/BACKOFFICE.md (TanStack queries).
    const p = page();
    const q = search().trim();
    const params = new URLSearchParams({ per_page: String(REDIRECTS_PER_PAGE), page: String(p) });
    if (q) params.set("q", q);
    return { queryKey: [...sk.redirects, p, q], queryFn: () => api<Page<Redirect>>(`/redirects?${params}`) };
  });
}

/** Address of a theme packed as a zip (`GET /api/themes/{name}/archive`): a plain link downloads it with the session cookie. */
export function themeArchiveUrl(name: string): string {
  return `/api/themes/${encodeURIComponent(name)}/archive`;
}

/** Whether themes can be installed from here (`THEME_INSTALL`), and the archive size limit. */
export const installationQuery = () =>
  useQuery(() => ({ queryKey: sk.installation, queryFn: () => api<Schemas["InstallationInfo"]>("/themes/installation") }));

export const themesQuery = () => useQuery(() => ({ queryKey: sk.themes, queryFn: () => api<ThemeInfo[]>("/themes") }));

/** Detail of a theme, its setting labels in the administration's language (docs/THEMES.md, "Settings"). */
export function themeQuery(name: Accessor<string>) {
  return useQuery(() => {
    const n = name(); // frozen here
    const lang = uiLanguage();
    const params = new URLSearchParams({ lang });
    return { queryKey: sk.themeIn(n, lang), queryFn: () => api<ThemeDetail>(`/themes/${encodeURIComponent(n)}?${params}`) };
  });
}

/** Write operations of the Site screens; each one then re-reads what it changed. */
export function useSiteActions() {
  const qc = useQueryClient();
  const refresh = (key: readonly unknown[]) => qc.invalidateQueries({ queryKey: key });
  return {
    createRedirect: async (redirect: NewRedirect) => {
      await api("/redirects", json("POST", redirect));
      await refresh(sk.redirects);
    },
    deleteRedirect: async (id: number) => {
      await api(`/redirects/${id}`, { method: "DELETE" });
      await refresh(sk.redirects);
    },
    /** Checks the theme completely on the server first: a theme that would not render is never activated. */
    activateTheme: async (name: string) => {
      await api(`/themes/${name}/activate`, { method: "POST" });
      await refresh(sk.themes);
      await refresh(sk.anyTheme);
    },
    /** Uploads a theme archive: checked and described, **not installed** (`installTheme` does it). */
    uploadTheme: async (file: File) => {
      const form = new FormData();
      form.append("file", file);
      return api<InstallReport>("/themes/uploads", { method: "POST", body: form });
    },
    /** Installs (or updates) an uploaded theme; it is not activated. */
    installTheme: async (token: string) => {
      const installed = await api<ThemeInfo>(`/themes/uploads/${encodeURIComponent(token)}/install`, { method: "POST" });
      await refresh(sk.themes);
      await refresh(sk.anyTheme);
      return installed;
    },
    /** Drops an uploaded theme without installing it (it would expire on its own after an hour). */
    discardUpload: async (token: string) => {
      await api(`/themes/uploads/${encodeURIComponent(token)}`, { method: "DELETE" });
    },
    /** Restores the version an update replaced (the replaced one is kept in turn). */
    rollbackTheme: async (name: string) => {
      const restored = await api<ThemeInfo>(`/themes/${encodeURIComponent(name)}/rollback`, { method: "POST" });
      await refresh(sk.themes);
      await refresh(sk.anyTheme);
      return restored;
    },
    /** Shows the public site with this theme to the logged-in owner only, for an hour (a cookie). */
    previewTheme: async (name: string) => {
      await api(`/themes/${encodeURIComponent(name)}/preview`, { method: "POST" });
    },
    /** Ends a theme preview. */
    stopPreview: async (name: string) => {
      await api(`/themes/${encodeURIComponent(name)}/preview`, { method: "DELETE" });
    },
    /** Removes an installed theme and its settings. */
    removeTheme: async (name: string) => {
      await api(`/themes/${encodeURIComponent(name)}`, { method: "DELETE" });
      await refresh(sk.themes);
      await refresh(sk.anyTheme);
    },
    /** `translations` missing: the stored ones are kept (a theme without translatable field). */
    saveThemeSettings: async (name: string, values: ThemeValues, translations?: ThemeTranslations) => {
      await api(`/themes/${name}/settings`, json("PUT", { values, translations }));
      await refresh(sk.theme(name));
    },
    resetThemeSettings: async (name: string) => {
      await api(`/themes/${name}/settings`, { method: "DELETE" });
      await refresh(sk.theme(name));
    },
  };
}
