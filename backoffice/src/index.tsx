import { render, type JSX } from "@solidjs/web";
import { createRouter, useNavigate } from "@solidjs/router";
import { createEffect, Errored, lazy, Loading, type Component } from "solid-js";
import { QueryClient, QueryClientProvider } from "@tanstack/solid-query";
import { ApiError } from "@/api/client";
import { Shell } from "@/shell/Shell";
import { Toaster } from "@/components/ui/toast";
import { Loader2 } from "@lucide/solid";
import Library from "@/features/library/Library";
import { NotFound } from "@/shell/Placeholder";
import { BASE, appHref } from "@/lib/path";
import { createMediaQuery, WIDE } from "@/lib/media";
import "./styles.css";

const queryClient = new QueryClient({
  defaultOptions: {
    queries: {
      staleTime: 15_000,
      refetchOnWindowFocus: false,
      // A 4xx error is not fixed by retrying.
      retry: (count, error) => !(error instanceof ApiError && error.status < 500) && count < 2,
    },
  },
});

/*
 * Sections: the Library (the landing screen) is in the main chunk; Texts, Site and Settings are each one chunk
 * (`src/sections/*.ts`), loaded on the first visit of the section, or earlier when the browser is idle (`preloadSections`).
 * While a chunk loads, `SectionBoundaries` shows its spinner.
 */
const loadTexts = () => import("@/sections/texts");
const loadSite = () => import("@/sections/site");
const loadSettings = () => import("@/sections/settings");

/** A page of a section module, as a lazy route component (every page of a section shares its chunk). */
function page<M>(load: () => Promise<M>, name: keyof M) {
  return lazy(() => load().then((m) => ({ default: m[name] as Component })));
}

/** Background loads in flight: their failure (a network blip) must not reload the page under the user's work. */
let preloading = 0;

/**
 * The other sections are fetched in the background, 2 s after the page has loaded and when the browser is idle: they do
 * not compete with the Library's own requests, and later clicks do not wait.
 */
function preloadSections() {
  const run = () => {
    preloading += 1;
    void Promise.all([loadTexts(), loadSite(), loadSettings()])
      .catch(() => undefined) // opening the section tries again (and reloads if a new version is the cause)
      .finally(() => (preloading -= 1));
  };
  const idle = () => ("requestIdleCallback" in window ? requestIdleCallback(run, { timeout: 5000 }) : run());
  const later = () => setTimeout(idle, 2000);
  if (document.readyState === "complete") later();
  else window.addEventListener("load", later, { once: true });
}

/**
 * A new version was deployed while this tab was open: its chunks (hashed names) are gone, so a section no longer loads.
 * Reload once to get the new version. The router only commits a navigation once its chunk is there, so the reload shows
 * the page the user was on (now up to date) and the next click works. A second failure within a minute is a real error.
 */
window.addEventListener("vite:preloadError", (event) => {
  if (preloading > 0) return;
  const key = "kura.chunk-reload";
  const last = Number(sessionStorage.getItem(key) ?? 0);
  if (Date.now() - last < 60_000) return;
  sessionStorage.setItem(key, String(Date.now()));
  event.preventDefault();
  window.location.reload();
});

/** Route that only sends elsewhere (Router 2 has no `<Navigate>`: navigate during setup). */
const redirect = (to: string) => () => {
  useNavigate()(appHref(to), { replace: true });
  return null;
};

/**
 * Index of a section with a menu (Site, Settings): its first page from a tablet up; on a phone, nothing, so that
 * `SectionLayout` shows the section's menu as a page of its own (`docs/BACKOFFICE.md`, "Small screens").
 */
const sectionIndex = (to: string) => () => {
  const navigate = useNavigate();
  const wide = createMediaQuery(WIDE);
  createEffect(wide, (isWide) => {
    if (isWide) navigate(appHref(to), { replace: true });
  });
  return null;
};

/**
 * Routes of the application, under `/admin` (`BASE`). Links and `navigate()` take full paths: build them with
 * `appHref()` (`lib/path.ts`).
 */
const Router = createRouter({
  base: BASE,
  routes: [
    { path: "/", component: redirect("/library") },
    { path: "/library/*", component: Library },
    { path: "/text", component: page(loadTexts, "TextsList") },
    { path: "/text/:id", component: page(loadTexts, "TextEditor") },
    {
      path: "/site",
      component: page(loadSite, "SiteLayout"),
      children: [
        { path: "/", component: sectionIndex("/site/themes") },
        { path: "/site", component: page(loadSite, "SitePage") },
        { path: "/seo", component: page(loadSite, "SeoPage") },
        { path: "/themes", component: page(loadSite, "ThemesPage") },
        { path: "/redirects", component: page(loadSite, "RedirectsPage") },
        { path: "/code", component: page(loadSite, "CodePage") },
      ],
    },
    {
      path: "/settings",
      component: page(loadSettings, "SettingsLayout"),
      children: [
        { path: "/", component: sectionIndex("/settings/admin") },
        { path: "/admin", component: page(loadSettings, "AdminPage") },
        { path: "/import", component: page(loadSettings, "ImportPage") },
        { path: "/images", component: page(loadSettings, "ImagesPage") },
        { path: "/tokens", component: page(loadSettings, "TokensPage") },
        { path: "/system", component: page(loadSettings, "SystemPage") },
      ],
    },
    { path: "*", component: NotFound },
  ],
});

/**
 * Safety net of a section: screens read query data without suspending (`api/query.ts`), so these boundaries
 * only catch what escapes that rule (a lazy chunk, a missed async read, an unexpected error). The top bar stays.
 */
function SectionBoundaries(props: { children: JSX.Element }) {
  return (
    <Errored
      fallback={(err, reset) => (
        <div role="alert" class="p-8 text-center text-sm">
          <p class="text-destructive">This screen failed: {String(err())}</p>
          <button type="button" class="mt-3 text-primary hover:underline" onClick={reset}>
            Try again
          </button>
        </div>
      )}
    >
      <Loading
        fallback={
          <div class="flex h-full items-center justify-center text-muted-foreground">
            <Loader2 class="size-5 animate-spin" aria-label="Loading" />
          </div>
        }
      >
        {props.children}
      </Loading>
    </Errored>
  );
}

const root = document.getElementById("root");
if (!root) throw new Error("index.html has no #root element");

render(
  () => (
    <QueryClientProvider client={queryClient}>
      <Router>
        {(props) => (
          <Shell>
            <SectionBoundaries>{props.children}</SectionBoundaries>
          </Shell>
        )}
      </Router>
      <Toaster />
    </QueryClientProvider>
  ),
  root,
);
preloadSections();
