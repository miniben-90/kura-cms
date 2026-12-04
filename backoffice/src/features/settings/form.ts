import type { User } from "@/api/client";
import type { ProfilePatch } from "./queries";

export interface PasswordCheck {
  ok: boolean;
  error?: string;
}

/** Server rules: at least 10 characters; identical confirmation; current password required. */
export function checkPasswordChange(current: string, next: string, confirm: string): PasswordCheck {
  if (!current && !next && !confirm) return { ok: true }; // nothing to change
  if (!current) return { ok: false, error: "Enter your current password." };
  if (next.length < 10) return { ok: false, error: "The new password must be at least 10 characters long." };
  if (next !== confirm) return { ok: false, error: "The confirmation does not match the new password." };
  if (next === current) return { ok: false, error: "The new password must differ from the current one." };
  return { ok: true };
}

/** Profile fields as edited in the Administrator page (empty string = not set). */
export interface ProfileForm {
  first_name: string;
  last_name: string;
  email: string;
  public_first_name: string;
  public_last_name: string;
  public_display: string;
  public_email: string;
}

export const emptyProfile: ProfileForm = {
  first_name: "",
  last_name: "",
  email: "",
  public_first_name: "",
  public_last_name: "",
  public_display: "both",
  public_email: "",
};

export function profileForm(user: User): ProfileForm {
  return {
    first_name: user.first_name ?? "",
    last_name: user.last_name ?? "",
    email: user.email,
    public_first_name: user.public_first_name ?? "",
    public_last_name: user.public_last_name ?? "",
    public_display: user.public_display,
    public_email: user.public_email ?? "",
  };
}

/** Body of `PATCH /me`: an empty optional field is cleared (`null`). */
export function profilePatch(form: ProfileForm): ProfilePatch {
  return {
    ...form,
    first_name: form.first_name || null,
    last_name: form.last_name || null,
    public_first_name: form.public_first_name || null,
    public_last_name: form.public_last_name || null,
    public_email: form.public_email || null,
  };
}
