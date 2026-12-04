import { describe, expect, it } from "vitest";
import type { User } from "@/api/client";
import { checkPasswordChange, emptyProfile, profileForm, profilePatch } from "./form";

describe("checkPasswordChange", () => {
  it("nothing to change: valid", () => expect(checkPasswordChange("", "", "")).toEqual({ ok: true }));
  it("rejects incomplete or inconsistent entries, with a clear message", () => {
    expect(checkPasswordChange("", "a-new-password", "a-new-password").error).toMatch(/current/);
    expect(checkPasswordChange("old-password", "short", "short").error).toMatch(/10 characters/);
    expect(checkPasswordChange("old-password", "a-new-password", "something-else-entirely").error).toMatch(/confirmation/);
    expect(checkPasswordChange("same-password", "same-password", "same-password").error).toMatch(/differ/);
    expect(checkPasswordChange("old-password", "x".repeat(9), "x".repeat(9)).ok).toBe(false);
  });
  it("accepts a correct change (exactly 10 characters)", () => {
    expect(checkPasswordChange("old-password", "x".repeat(10), "x".repeat(10))).toEqual({ ok: true });
  });
});

describe("profile form", () => {
  const user = {
    id: 1,
    email: "me@example.com",
    first_name: "Ada",
    last_name: null,
    public_first_name: null,
    public_last_name: null,
    public_display: "first",
    public_email: null,
  } as unknown as User;

  it("shows missing fields as empty strings", () => {
    expect(profileForm(user)).toEqual({ ...emptyProfile, email: "me@example.com", first_name: "Ada", public_display: "first" });
  });
  it("sends empty optional fields as null, keeps the required ones", () => {
    const patch = profilePatch({ ...profileForm(user), last_name: "", public_email: "" });
    expect(patch).toMatchObject({
      first_name: "Ada",
      last_name: null,
      public_email: null,
      email: "me@example.com",
      public_display: "first",
    });
  });
});
