import { For } from "solid-js";
import { appHref } from "@/lib/path";

export function Placeholder(props: { title: string; items: string[] }) {
  return (
    <div class="mx-auto mt-16 max-w-md px-6 text-center">
      <h1 class="text-xl font-medium">{props.title}</h1>
      <p class="mt-2 text-muted-foreground">This section is not built yet. Planned:</p>
      <ul class="mt-4 space-y-1 text-left text-muted-foreground">
        <For each={props.items}>{(i) => <li class="list-inside list-disc">{i}</li>}</For>
      </ul>
      <a href={appHref("/library")} class="mt-6 inline-block text-primary hover:underline">
        ← Back to the library
      </a>
    </div>
  );
}

export function NotFound() {
  return (
    <div class="mx-auto mt-16 max-w-md px-6 text-center">
      <h1 class="text-xl font-medium">Page not found</h1>
      <a href={appHref("/library")} class="mt-4 inline-block text-primary hover:underline">
        ← Back to the library
      </a>
    </div>
  );
}
