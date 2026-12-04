import { Toast, toaster } from "@kobalte/core/toast";
import { CircleAlert, CircleCheck, X } from "@lucide/solid";
import { Portal } from "@solidjs/web";

type Kind = "success" | "error" | "info";

/** `notify("Saved")`, `notify("Failed…", "error")`. */
export function notify(message: string, kind: Kind = "success") {
  return toaster.show((props) => (
    <Toast
      toastId={props.toastId}
      duration={kind === "error" ? 7000 : 3500}
      class="pointer-events-auto flex w-80 items-start gap-2 rounded-md border border-border bg-panel-2 p-3 text-[13px] shadow-xl data-[opened]:animate-in data-[opened]:slide-in-from-right-4 data-[closed]:animate-out data-[closed]:fade-out-0"
    >
      {kind === "error" ? (
        <CircleAlert class="mt-0.5 size-4 shrink-0 text-destructive" />
      ) : (
        <CircleCheck class="mt-0.5 size-4 shrink-0 text-primary" />
      )}
      <Toast.Description class="flex-1">{message}</Toast.Description>
      <Toast.CloseButton class="text-muted-foreground hover:text-foreground" aria-label="Close">
        <X class="size-4" />
      </Toast.CloseButton>
    </Toast>
  ));
}

export function Toaster() {
  return (
    <Portal>
      <Toast.Region limit={4}>
        <Toast.List class="fixed bottom-4 right-4 z-[70] flex w-80 flex-col gap-2 outline-none" />
      </Toast.Region>
    </Portal>
  );
}
