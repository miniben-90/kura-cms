import { afterEach, describe, expect, it, vi } from "vitest";
import { ApiError, api, isSessionLost } from "./client";

function reply(status: number, body: unknown) {
  return vi.fn(() => Promise.resolve(new Response(JSON.stringify(body), { status, headers: { "Content-Type": "application/json" } })));
}

describe("api()", () => {
  const location = window.location;
  afterEach(() => {
    vi.unstubAllGlobals();
    Object.defineProperty(window, "location", { configurable: true, value: location });
  });

  function stubLocation() {
    const assign = vi.fn();
    // `loginUrl()` reads `pathname` and `search`.
    Object.defineProperty(window, "location", { configurable: true, value: { pathname: "/admin/settings", search: "", assign } });
    return assign;
  }

  it("tells a lost session from a wrong password", () => {
    expect(isSessionLost(401, "unauthorized")).toBe(true);
    expect(isSessionLost(401, undefined)).toBe(true);
    expect(isSessionLost(401, "invalid_credentials")).toBe(false);
    expect(isSessionLost(403, "forbidden")).toBe(false);
  });

  it("goes back to the login page when the session is gone", async () => {
    const assign = stubLocation();
    vi.stubGlobal("fetch", reply(401, { error: { code: "unauthorized", message: "authentication required" } }));
    await expect(api("/me")).rejects.toMatchObject({ status: 401, code: "unauthorized" });
    expect(assign).toHaveBeenCalledOnce();
    expect(assign.mock.calls[0]?.[0]).toMatch(/^\/admin\/login\?next=/);
  });

  it("keeps the page on a wrong current password: the form shows the error", async () => {
    const assign = stubLocation();
    vi.stubGlobal("fetch", reply(401, { error: { code: "invalid_credentials", message: "invalid credentials" } }));
    const error = await api("/me/password", { method: "PUT" }).catch((e: unknown) => e);
    expect(error).toBeInstanceOf(ApiError);
    expect(error).toMatchObject({ status: 401, code: "invalid_credentials", message: "invalid credentials" });
    expect(assign).not.toHaveBeenCalled();
  });
});
