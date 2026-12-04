/**
 * Site settings (`/api/settings`): queries and the form helper shared by the Settings and Site screens.
 * Known keys are listed in docs/SETTINGS.md (server side: `routes/settings.rs::validate_known`).
 */
import { useQueryClient } from "@tanstack/solid-query";
import { createMemo, createSignal } from "solid-js";
import { api, ApiError, errorMessage, json, type Setting } from "@/api/client";
import { useQuery } from "@/api/query";
import { notify } from "@/components/ui/toast";
import { effectiveLanguages } from "@/lib/languages";

/** Value of a setting as returned by the API (any JSON). */
export type Values = Record<string, unknown>;

const same = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b);

/** Settings to save: those whose entered value differs from the starting value. */
export function diffSettings(base: Values, edits: Values): Values {
  return Object.fromEntries(Object.entries(edits).filter(([k, v]) => !same(base[k], v)));
}

/** Every stored setting, as a `key → value` map. */
export const settingsQuery = () =>
  useQuery(() => ({
    queryKey: ["settings"],
    queryFn: () => api<Setting[]>("/settings").then((list): Values => Object.fromEntries(list.map((s) => [s.key, s.value]))),
  }));

/** Stored value of one setting; `null` when it is not stored (a query never resolves to `undefined`). */
export const settingQuery = (key: string) =>
  useQuery(() => ({
    queryKey: ["setting", key],
    staleTime: 60_000,
    queryFn: () =>
      api<{ value: unknown }>(`/settings/${key}`)
        .then((s): unknown => s.value)
        .catch((e: unknown) => {
          if (e instanceof ApiError && e.status === 404) return null;
          throw e;
        }),
  }));

/**
 * Languages of the site (`docs/I18N.md`): `all()` starts with the default one (`site.language`, "en" when not stored,
 * as on the server), then the other enabled ones (`site.languages`).
 */
export function useSiteLanguages() {
  const language = settingQuery("site.language");
  const enabled = settingQuery("site.languages");
  const all = createMemo(() => effectiveLanguages(language.data, enabled.data));
  return { all, default: () => all()[0] ?? "en", several: () => all().length > 1 };
}

/**
 * Settings form: stored values (or default values), changes in progress, saving of the changes
 * only. The "Save" button is only enabled when there is something to save.
 */
export function createSettingsForm(defaults: Values) {
  const qc = useQueryClient();
  const q = settingsQuery();
  const [edits, setEdits] = createSignal<Values>({});
  const [saving, setSaving] = createSignal(false);
  const [error, setError] = createSignal<string | null>(null);

  const base = createMemo<Values>(() => ({ ...defaults, ...q.data }));
  // Settings are untyped JSON: the caller states the type of the value it stored.
  // eslint-disable-next-line @typescript-eslint/no-unnecessary-type-parameters
  const value = <T>(key: string) => (key in edits() ? edits()[key] : base()[key]) as T;
  const dirty = createMemo(() => Object.keys(diffSettings(base(), edits())).length > 0);

  const set = (key: string, v: unknown) => {
    setError(null);
    setEdits((e) => (same(base()[key], v) ? Object.fromEntries(Object.entries(e).filter(([k]) => k !== key)) : { ...e, [key]: v }));
  };

  const save = async (after?: () => void) => {
    const changes = diffSettings(base(), edits());
    if (Object.keys(changes).length === 0) return;
    setSaving(true);
    setError(null);
    try {
      for (const [key, v] of Object.entries(changes)) await api(`/settings/${key}`, json("PUT", { value: v }));
      await qc.invalidateQueries({ queryKey: ["settings"] });
      await qc.invalidateQueries({ queryKey: ["setting"] });
      setEdits({});
      notify("Settings saved");
      after?.();
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      setSaving(false);
    }
  };

  return { value, set, dirty, saving, error, save, ready: () => q.isSuccess, loading: () => q.isPending, failed: () => q.isError };
}
