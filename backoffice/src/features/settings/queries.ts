import { useQueryClient } from "@tanstack/solid-query";
import { meKey } from "@/api/account";
import { api, json, type ApiToken, type CreatedToken, type Schemas, type SystemInfo } from "@/api/client";
import { useQuery } from "@/api/query";

export const sk = {
  system: ["system"] as const,
  tokens: ["tokens"] as const,
  siteIcon: ["site-icon"] as const,
  siteLogo: ["site-logo"] as const,
};

export type ProfilePatch = Schemas["PatchMe"];
export type NewToken = Schemas["CreateToken"];
export type PurgeResult = Schemas["PurgeResult"];
export type SiteIcon = Schemas["SiteIconDto"];
export type SiteLogo = Schemas["SiteLogoDto"];
/** `light`: the logo; `dark`: its variant for dark mode. */
export type LogoVariant = "light" | "dark";

/** Largest icon accepted by the server (`site/icon.rs::MAX_BYTES`). */
export const SITE_ICON_MAX_BYTES = 5 * 1024 * 1024;

export const systemQuery = () => useQuery(() => ({ queryKey: sk.system, queryFn: () => api<SystemInfo>("/system") }));

/** Largest logo accepted by the server (`site/logo.rs::MAX_BYTES`). */
export const SITE_LOGO_MAX_BYTES = 5 * 1024 * 1024;

/** The site logo and its variant for dark mode (each one optional). */
export const siteLogoQuery = () => useQuery(() => ({ queryKey: sk.siteLogo, queryFn: () => api<SiteLogo>("/site/logo") }));

/** The site icon (favicon): uploaded, the theme's own, or none. */
export const siteIconQuery = () => useQuery(() => ({ queryKey: sk.siteIcon, queryFn: () => api<SiteIcon>("/site/icon") }));

export const tokensQuery = () => useQuery(() => ({ queryKey: sk.tokens, queryFn: () => api<ApiToken[]>("/tokens") }));

/** Write operations of the Settings screens; each one then re-reads what it changed. */
export function useSettingsActions() {
  const qc = useQueryClient();
  const refresh = (key: readonly unknown[]) => qc.invalidateQueries({ queryKey: key });
  return {
    /** Saves the profile, then the password when one is given (the server then closes the other sessions). */
    saveProfile: async (profile: ProfilePatch, password?: { current: string; next: string }) => {
      await api("/me", json("PATCH", profile));
      if (password) await api("/me/password", json("PUT", { current_password: password.current, new_password: password.next }));
      await refresh(meKey);
    },
    /** Uploads the site icon (every size is made by the server). */
    uploadSiteIcon: async (file: File) => {
      const form = new FormData();
      form.append("file", file);
      await api<SiteIcon>("/site/icon", { method: "POST", body: form });
      await refresh(sk.siteIcon);
    },
    /** Removes the uploaded icon: the theme's own applies again. */
    removeSiteIcon: async () => {
      await api("/site/icon", { method: "DELETE" });
      await refresh(sk.siteIcon);
    },
    /** Uploads the logo or its dark variant (every height is made by the server). */
    uploadSiteLogo: async (variant: LogoVariant, file: File) => {
      const form = new FormData();
      form.append("file", file);
      await api<SiteLogo>(`/site/logo/${variant}`, { method: "POST", body: form });
      await refresh(sk.siteLogo);
    },
    removeSiteLogo: async (variant: LogoVariant) => {
      await api(`/site/logo/${variant}`, { method: "DELETE" });
      await refresh(sk.siteLogo);
    },
    purgeImageCache: async () => {
      const result = await api<PurgeResult>("/maintenance/image-cache/purge", { method: "POST" });
      await refresh(sk.system);
      return result;
    },
    purgePageCache: async () => {
      await api("/maintenance/page-cache/purge", { method: "POST" });
      await refresh(sk.system);
    },
    createToken: async (token: NewToken) => {
      const created = await api<CreatedToken>("/tokens", json("POST", token));
      await refresh(sk.tokens);
      return created;
    },
    revokeToken: async (id: number) => {
      await api(`/tokens/${id}`, { method: "DELETE" });
      await refresh(sk.tokens);
    },
  };
}
