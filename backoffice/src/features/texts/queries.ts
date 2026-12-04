import { useQueryClient } from "@tanstack/solid-query";
import type { Accessor } from "solid-js";
import { api, json, type Page, type Photo, type Text } from "@/api/client";
import { parseDoc, type Doc } from "./doc";
import { useQuery } from "@/api/query";

/** Fields added to the server for the block editor (the generated schema does not know them before `yarn gen:api`). */
export type TextItem = Text & { unpublished_changes?: boolean };

export interface DocResponse {
  doc: Doc;
  from_legacy: boolean;
  unpublished_changes: boolean;
}

export const tk = {
  list: ["texts"] as const,
  text: (id: number) => ["text", id] as const,
  doc: (id: number) => ["text-doc", id] as const,
};

export function createTextsQuery(
  filters: Accessor<{ q: string; kind: "" | "essay" | "page"; state: "" | "draft" | "published"; locale: string }>,
) {
  return useQuery(() => {
    const f = filters(); // frozen here (see createPhotosQuery)
    const p = new URLSearchParams({ per_page: "200", sort: "-modified_at" });
    if (f.q.trim()) p.set("q", f.q.trim());
    if (f.kind) p.set("kind", f.kind);
    if (f.state) p.set("published", String(f.state === "published"));
    if (f.locale) p.set("locale", f.locale);
    return { queryKey: [...tk.list, f], queryFn: () => api<Page<TextItem>>(`/texts?${p}`) };
  });
}

export function createTextQuery(id: Accessor<number>) {
  return useQuery(() => {
    const i = id();
    return { queryKey: tk.text(i), queryFn: () => api<TextItem>(`/texts/${i}`), staleTime: 0 };
  });
}

export function createDocQuery(id: Accessor<number>) {
  return useQuery(() => {
    const i = id();
    return {
      queryKey: tk.doc(i),
      staleTime: Infinity,
      gcTime: 0,
      queryFn: async (): Promise<DocResponse> => {
        const r = await api<{ doc: unknown; from_legacy: boolean; unpublished_changes: boolean }>(`/texts/${i}/doc`);
        return { ...r, doc: parseDoc(r.doc) };
      },
    };
  });
}

/** Re-reads the text lists after a write, and the text itself when `id` is given (`listsToo: false`: the text only). */
export function useInvalidateTexts() {
  const qc = useQueryClient();
  return (id?: number, { listsToo = true } = {}) => {
    if (listsToo) void qc.invalidateQueries({ queryKey: tk.list });
    if (id !== undefined) void qc.invalidateQueries({ queryKey: tk.text(id) });
  };
}

export const createText = (kind: "essay" | "page") => api<TextItem>("/texts", json("POST", { kind, title: null }));
export const patchText = (id: number, body: Record<string, unknown>) => api<TextItem>(`/texts/${id}`, json("PATCH", body));
export const deleteText = (id: number) => api(`/texts/${id}`, { method: "DELETE" });
export const saveDoc = (id: number, doc: Doc) => api<{ saved_at: string }>(`/texts/${id}/doc`, json("PUT", { doc }));
export const publishText = (id: number, publishedAt?: string | null) =>
  api<TextItem>(`/texts/${id}/publish`, json("POST", publishedAt ? { published_at: publishedAt } : {}));
export const unpublishText = (id: number) => api<TextItem>(`/texts/${id}/unpublish`, json("POST", {}));
export const renderDoc = (doc: Doc) => api<{ html: string }>("/texts/render", json("POST", { doc }));
export const canvasUrl = (id: number, edit: boolean) => `/api/texts/${id}/canvas?edit=${edit}`;

/** Photos offered by the photo picker (most recent captures first), only while it is open. */
export function photoPickerQuery(search: Accessor<string>, open: Accessor<boolean>) {
  return useQuery(() => {
    const term = search().trim(); // frozen here
    const enabled = open();
    const p = new URLSearchParams({ per_page: "120", sort: "-captured_at" });
    if (term) p.set("q", term);
    return { queryKey: ["photo-picker", term], enabled, queryFn: () => api<Page<Photo>>(`/photos?${p}`) };
  });
}
