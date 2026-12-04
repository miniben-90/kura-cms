import { createSignal, Show } from "solid-js";
import { meQuery } from "@/api/account";
import { errorMessage } from "@/api/client";
import { Loading, SaveBar, SettingRow, SettingsPage } from "@/components/settings-page";
import { Input, Select } from "@/components/ui/input";
import { notify } from "@/components/ui/toast";
import { checkPasswordChange, emptyProfile, profileForm, profilePatch, type ProfileForm } from "../form";
import { useSettingsActions } from "../queries";

const noPassword = { current: "", next: "", confirm: "" };

export function AdminPage() {
  const actions = useSettingsActions();
  const me = meQuery();
  const initial = () => (me.data ? profileForm(me.data) : null);
  // The form being edited; a writable derived signal: back to the account's values whenever they are (re)loaded, in
  // the same flush. An effect copying them made the Save bar compare new values with the old form for one flush
  // (EFFECT_RELAY_TEAR).
  const [f, setF] = createSignal<ProfileForm>(() => initial() ?? emptyProfile);
  const [pw, setPw] = createSignal(noPassword);
  const [saving, setSaving] = createSignal(false);
  const [error, setError] = createSignal<string | null>(null);
  const dirty = () => {
    const i = initial();
    return !!i && (JSON.stringify(i) !== JSON.stringify(f()) || !!(pw().current || pw().next || pw().confirm));
  };
  const set = (k: keyof ProfileForm, v: string) => {
    setError(null);
    setF({ ...f(), [k]: v });
  };

  const save = async () => {
    const { current, next, confirm } = pw();
    const check = checkPasswordChange(current, next, confirm);
    setError(check.error ?? null);
    if (!check.ok) return;
    setSaving(true);
    try {
      await actions.saveProfile(profilePatch(f()), next ? { current, next } : undefined);
      setPw(noPassword);
      notify(next ? "Profile and password saved (your other sessions are closed)" : "Profile saved");
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      setSaving(false);
    }
  };

  return (
    <SettingsPage title="Administrator" intro="Your login account and the profile shown on the site.">
      <Show when={me.data} fallback={<Loading failed={me.isError} />}>
        <SettingRow label="Name" for="adm-first">
          <div class="grid grid-cols-2 gap-3">
            <Input
              id="adm-first"
              value={f().first_name}
              onInput={(e) => set("first_name", e.currentTarget.value)}
              placeholder="First name"
              aria-label="First name"
            />
            <Input
              value={f().last_name}
              onInput={(e) => set("last_name", e.currentTarget.value)}
              placeholder="Last name"
              aria-label="Last name"
            />
          </div>
        </SettingRow>
        <SettingRow label="E-mail address" for="adm-email" help="The address you log in with.">
          <Input id="adm-email" type="email" value={f().email} onInput={(e) => set("email", e.currentTarget.value)} />
        </SettingRow>
        <SettingRow label="Password" help="Leave empty to keep it. At least 10 characters; your other sessions will be closed.">
          <div class="grid grid-cols-3 gap-3">
            <Input
              type="password"
              autocomplete="current-password"
              value={pw().current}
              onInput={(e) => setPw({ ...pw(), current: e.currentTarget.value })}
              placeholder="Current password"
              aria-label="Current password"
            />
            <Input
              type="password"
              autocomplete="new-password"
              value={pw().next}
              onInput={(e) => setPw({ ...pw(), next: e.currentTarget.value })}
              placeholder="New password"
              aria-label="New password"
            />
            <Input
              type="password"
              autocomplete="new-password"
              value={pw().confirm}
              onInput={(e) => setPw({ ...pw(), confirm: e.currentTarget.value })}
              placeholder="Confirmation"
              aria-label="Password confirmation"
            />
          </div>
        </SettingRow>

        <h2 class="pt-2 text-[11px] font-medium uppercase tracking-wider text-muted-foreground">Public profile</h2>
        <SettingRow label="Public name" help="Used by themes that show the author.">
          <div class="grid grid-cols-2 gap-3">
            <Input
              value={f().public_first_name}
              onInput={(e) => set("public_first_name", e.currentTarget.value)}
              placeholder="First name"
              aria-label="Public first name"
            />
            <Input
              value={f().public_last_name}
              onInput={(e) => set("public_last_name", e.currentTarget.value)}
              placeholder="Last name"
              aria-label="Public last name"
            />
          </div>
        </SettingRow>
        <SettingRow label="Displayed name" for="adm-display">
          <Select id="adm-display" class="w-56" value={f().public_display} onChange={(e) => set("public_display", e.currentTarget.value)}>
            <option value="both">First and last name</option>
            <option value="first">First name only</option>
            <option value="last">Last name only</option>
          </Select>
        </SettingRow>
        <SettingRow
          label="Public e-mail"
          for="adm-pub-email"
          help="Shown on the site if the theme supports it. Leave empty to show nothing."
        >
          <Input id="adm-pub-email" type="email" value={f().public_email} onInput={(e) => set("public_email", e.currentTarget.value)} />
        </SettingRow>
        <SaveBar dirty={dirty()} saving={saving()} error={error()} onSave={save} />
      </Show>
    </SettingsPage>
  );
}
