/** The logged-in account (`/api/me`, `/api/sessions`): used by the top bar and the Administrator settings page. */
import { api, type User } from "@/api/client";
import { useQuery } from "@/api/query";

export const meKey = ["me"] as const;

export const meQuery = () => useQuery(() => ({ queryKey: meKey, queryFn: () => api<User>("/me"), staleTime: 5 * 60_000 }));

/** Closes the session, then goes to the login page (even if the server could not be reached). */
export async function logout(): Promise<void> {
  try {
    await api("/sessions", { method: "DELETE" });
  } finally {
    window.location.assign("/admin/login");
  }
}
