import { FileCode2, PackagePlus, TriangleAlert } from "@lucide/solid";
import { createSignal, For, type ParentProps, Show } from "solid-js";
import { errorMessage } from "@/api/client";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { notify } from "@/components/ui/toast";
import { formatBytes } from "./logic";
import { type InstallReport, installationQuery, useSiteActions } from "./queries";

/** One line of the report: a label and its value. */
function Fact(props: ParentProps<{ label: string }>) {
  return (
    <div class="flex gap-3 py-1 text-[13px]">
      <dt class="w-32 shrink-0 text-muted-foreground">{props.label}</dt>
      <dd class="min-w-0 break-words">{props.children}</dd>
    </div>
  );
}

/**
 * What an uploaded theme contains, before it is installed (`POST /api/themes/uploads`): its manifest, its files, what it
 * replaces, and above all its scripts, which run on the site with the administration's address.
 */
function ReportDialog(props: { report: InstallReport; busy: boolean; error: string | null; onInstall: () => void; onCancel: () => void }) {
  const r = () => props.report;
  const m = () => props.report.manifest;
  return (
    <Dialog open onOpenChange={(open) => !open && props.onCancel()}>
      <DialogContent class="max-w-xl">
        <DialogHeader>
          <DialogTitle>
            {r().replaces ? "Update" : "Install"} the theme "{m().name}"
          </DialogTitle>
          <DialogDescription>Checked by the server: nothing is installed until you confirm. It is not activated either.</DialogDescription>
        </DialogHeader>
        <div class="space-y-4 px-5 py-4" data-testid="theme-report">
          <Show when={r().replaces}>
            <p class="rounded-md border border-primary/40 bg-primary/10 px-3 py-2 text-[13px]">
              Replaces the installed version {r().replaces} with version {m().version}. Its settings are kept.
              <Show when={r().inheriting.length > 0}> Themes inheriting from it, checked with it: {r().inheriting.join(", ")}.</Show>
            </p>
          </Show>
          <dl>
            <Fact label="Version">{m().version}</Fact>
            <Show when={m().author}>
              <Fact label="Author">{m().author}</Fact>
            </Show>
            <Show when={m().description}>
              <Fact label="Description">{m().description}</Fact>
            </Show>
            <Fact label="Inherits from">{m().parent ?? "default"}</Fact>
            <Fact label="Files">
              {r().files} ({formatBytes(r().bytes)})
            </Fact>
            <Fact label="Own templates">
              {r().templates.length > 0 ? r().templates.join(", ") : `none (those of ${m().parent ?? "default"})`}
            </Fact>
            <Fact label="Languages">{r().languages.length > 0 ? r().languages.join(", ") : "those of its parent"}</Fact>
            <Fact label="Settings">{String(r().settings)}</Fact>
          </dl>
          <Show
            when={r().scripts.length > 0}
            fallback={
              <p class="flex items-center gap-2 text-[13px] text-muted-foreground" data-testid="theme-no-scripts">
                <FileCode2 class="size-4 shrink-0" /> No JavaScript: templates, styles and files only.
              </p>
            }
          >
            <div
              class="rounded-md border border-amber-500/50 bg-amber-500/10 px-3 py-2.5 text-[13px]"
              role="note"
              data-testid="theme-scripts"
            >
              <p class="flex items-center gap-2 font-medium">
                <TriangleAlert class="size-4 shrink-0 text-amber-500" /> This theme contains JavaScript
              </p>
              <p class="mt-1.5 text-foreground/85">
                Its scripts run in your visitors' browsers and in yours, at the address of your site, which is also that of this
                administration: a malicious script could act as you while you are logged in. Install it only if you trust its author.
              </p>
              <ul class="mt-2 list-disc ps-5 font-mono text-xs">
                <For each={r().scripts}>{(s) => <li>assets/{s}</li>}</For>
              </ul>
            </div>
          </Show>
          <Show when={props.error}>
            <p class="rounded-md border border-destructive/50 px-2.5 py-1.5 text-xs text-destructive" role="alert">
              {props.error}
            </p>
          </Show>
        </div>
        <DialogFooter>
          <Button variant="secondary" disabled={props.busy} onClick={() => props.onCancel()}>
            Cancel
          </Button>
          <Button disabled={props.busy} onClick={() => props.onInstall()}>
            {r().replaces ? "Update" : "Install"}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}

/**
 * "Install a theme…": picks a zip, the server checks it and describes it, then the owner confirms (docs/THEMES.md,
 * "Installing a theme"). Hidden when the server has installation disabled (`THEME_INSTALL=false`).
 */
export function ThemeInstall() {
  const installation = installationQuery();
  const site = useSiteActions();
  const [report, setReport] = createSignal<InstallReport | null>(null);
  const [busy, setBusy] = createSignal(false);
  const [uploadError, setUploadError] = createSignal<string | null>(null);
  const [installError, setInstallError] = createSignal<string | null>(null);
  let input: HTMLInputElement | undefined;

  const pick = async (file: File | undefined) => {
    if (!file) return;
    setUploadError(null);
    const max = installation.data?.max_archive_bytes ?? 0;
    if (max > 0 && file.size > max) {
      setUploadError(`The archive is larger than ${formatBytes(max)}.`);
      return;
    }
    setBusy(true);
    try {
      setInstallError(null);
      setReport(await site.uploadTheme(file));
    } catch (e) {
      // Refused archives say why (a file not allowed, a template that does not compile…).
      setUploadError(errorMessage(e));
    } finally {
      setBusy(false);
    }
  };

  const install = async () => {
    const r = report();
    if (!r) return;
    setBusy(true);
    try {
      const installed = await site.installTheme(r.token);
      setReport(null);
      notify(r.replaces ? `Theme "${installed.name}" updated` : `Theme "${installed.name}" installed`);
    } catch (e) {
      setInstallError(errorMessage(e));
    } finally {
      setBusy(false);
    }
  };

  const cancel = () => {
    const r = report();
    setReport(null);
    if (r) void site.discardUpload(r.token).catch(() => undefined);
  };

  return (
    <Show when={installation.data?.enabled}>
      <div class="space-y-2">
        <input
          ref={input}
          type="file"
          accept=".zip,application/zip"
          class="hidden"
          aria-label="Theme archive"
          onChange={(e) => {
            void pick(e.currentTarget.files?.[0]);
            e.currentTarget.value = "";
          }}
        />
        <Button variant="secondary" disabled={busy()} onClick={() => input?.click()}>
          <PackagePlus class="size-4" /> {busy() && !report() ? "Checking the theme…" : "Install a theme…"}
        </Button>
        <Show when={uploadError()}>
          <p
            class="rounded-md border border-destructive/50 px-2.5 py-1.5 text-xs text-destructive"
            role="alert"
            data-testid="theme-upload-error"
          >
            {uploadError()}
          </p>
        </Show>
        <Show when={report()}>
          {(r) => <ReportDialog report={r()} busy={busy()} error={installError()} onInstall={() => void install()} onCancel={cancel} />}
        </Show>
      </div>
    </Show>
  );
}
