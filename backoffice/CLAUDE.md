# backoffice/CLAUDE.md: administration (SolidJS 2) rules

Complements the root `CLAUDE.md` (working method, commands, cross-cutting rules). Reference: `docs/BACKOFFICE.md`.
**SolidJS 2** + Router 2 + Tailwind 4 + Kobalte 2 + `@lucide/solid` (icons) + Solid Query 6; served under `/admin` by the server (`ADMIN_DIR`).

## SolidJS 2
This project uses Solid 2.0 (`solid-js` 2.x with `@solidjs/web`). Components run once; there is no re-render. The API differs from
Solid 1.x and React: read `node_modules/solid-js/CHEATSHEET.md` before writing Solid code, especially its last section,
"What changed from 1.x" (the packages are hoisted to the **root** `node_modules/` of the yarn workspace).

Rules that matter most:

- Props are read, never destructured: `props.name` inside JSX, a memo, or an effect.
  `function Comp({ name })` loses reactivity. Pass values, not accessors: `<Child count={count()} />`.
- `createEffect(compute, apply)` takes two functions. The first reads reactive values and
  returns a result; the second receives it and performs side effects. One argument is an error.
- Stores are written through the draft: `setStore(s => { s.user.name = "Ada" })`.
  There are no path setters and no `produce`.
- Read reactive values inside JSX, a memo, or an effect, never at the top of a component body.
- Do not write a signal or store from a memo, an effect's compute function, or a component body.
  Write from event handlers, `onSettled`, or actions.

Names that no longer exist, and what to use:

- `solid-js/web` -> `@solidjs/web`; `solid-js/store` -> `solid-js`
- `Suspense` -> `Loading`; `SuspenseList` -> `Reveal`; `ErrorBoundary` -> `Errored`
- `mergeProps` -> `merge`; `splitProps` -> `omit`; `unwrap` -> `snapshot`; `onMount` -> `onSettled`
- `createResource` -> an async `createMemo` or `createStore(fn)` read under `<Loading>`
- `createSelector` -> `createProjection`; `createComputed` -> `createMemo` or a two-function `createEffect`
- `batch` -> writes batch on a microtask (`flush()` applies them now); `on()` -> the compute half of `createEffect`
- `startTransition` / `useTransition` -> built in; `isPending()` reports an in-flight change
- `Index` -> `<For keyed={false}>`; `indexArray` -> `mapArray`; `createMutable` -> `createStore` with draft setters
- `onError` / `catchError` -> `<Errored>` or the `error` option of `createEffect`
- `classList` -> `class={{ active: isActive() }}`; `use:` directives -> `ref={factory(args)}`
- `Context.Provider` -> `<Context value={...}>`; `equalFn` -> `isEqual`; `getListener` -> `getObserver`

Project rules on top of Solid's (`docs/BACKOFFICE.md`, "SolidJS 2"):

- Queries only through `@/api/query` (non-suspending `data`); internal links and `navigate()` through `appHref()`.
- Effects read in `compute`, act in `apply` (never read a query-backed prop in `apply`).
- Boolean ARIA through `aria()`, `draggable="false"` as a string, lowercase attribute names (`maxlength`, `tabindex`).
- `flush()` after a write in tests; check with `python e2e/run.py` (`SOLID_DEV=1` build).

Tooling:

- Skills (read before writing or fixing Solid code): `node_modules/solid-js/skills/solid-2.0/SKILL.md` (primer, first),
  `node_modules/solid-js/CHEATSHEET.md` (whole API, migration from 1.x: check unfamiliar names there),
  `node_modules/solid-js/skills/reactivity-diagnostics/SKILL.md` (every warning code and its fix: `STRICT_READ_UNTRACKED`…),
  `node_modules/@solidjs/diagnostics/skills/agent-loops/SKILL.md` (capture evidence, assert budgets; `@solidjs/diagnostics` is a dev dependency),
  `node_modules/@solidjs/web/skills/server-components/SKILL.md` (server components and slots).
- A console warning with a bracketed code, such as `[REACTIVE_WRITE_IN_OWNED_SCOPE]`, is a defect.
  Look it up in the repair guide; do not suppress it.
- Verify a reactive change with `captureArtifact` and `expectNoDiagnostics` from `@solidjs/diagnostics` (in Vitest),
  or `POST /__solid/diagnostics` on the dev server with `{"method":"begin"}` ... `{"method":"end"}`.
- Lint with `eslint-plugin-solid/configs/v2` (or `v2-strict`).
- Docs: https://docs.solidjs.com/llms.txt; append `.md` to any page URL for its Markdown.

## Conventions
- Every network call goes through `src/api/client.ts`. API types: generated from the OpenAPI (`yarn gen:api` after any change to
  `docs/openapi.json`; regenerating the contract: `server/CLAUDE.md`, "API").
- A 401 sends back to the login page, except `invalid_credentials` (wrong password typed in a form: `isSessionLost`).
- **Lint and format block CI**: `yarn lint` (ESLint 10, typed rules, `eslint-plugin-solid`, project rules: see `docs/BACKOFFICE.md`,
  "Code structure and quality") and `yarn format:check` (Prettier, 140 columns). A feature never imports another feature: shared code goes
  to `api/`, `components/` or `lib/`. Components never call `api()` nor build query keys: `features/<name>/queries.ts`.
- One feature = one `src/features/<name>/` folder (screens, `queries.ts`, pure logic tested separately); generic components in `src/components/ui/` (Kobalte, shadcn style). No new UI library without an explicit decision.
- **Never add an inline script or style** (CSP `default-src 'none'; script-src 'self'; style-src 'self'`): dynamic styles through `style={{…}}` (CSSOM), not an HTML `style` attribute.
- The router returns paths **with** `/admin`: go through `appPath()` / `parseView()`. A reused JSX fragment is a component, never a constant.
- Every write calls `invalidateLibrary` (through `useLibraryActions`). `<select>`: `Select` component only.
- **TanStack queries**: freeze the parameters in the options accessor (never read later in `queryFn`); see `docs/BACKOFFICE.md`.
  **Settings**: `docs/SETTINGS.md` (a new known key is also declared on the server: `server/CLAUDE.md`).
- **Drag and drop**: internal = pointer events (`lib/dnd.ts`, `features/library/dnd.ts`, including drops on the trash); **do not** use native HTML drag
  and drop for that (except desktop files: `filedrop.ts`). Grabbable links and images must have `draggable="false"` (a string: Solid 2 drops
  `draggable={false}`) and `onDragStart → preventDefault` (otherwise Firefox starts a native drag that cancels pointer events).
  Every upload goes through `uploads.enqueue` (shared queue), never an ad hoc `fetch`.
- **Covers**: "Set as cover of the set" button in the inspector of a photo of one of the set's collections (`ancestorSets`,
  `features/library/cover.ts`), next to "Set as cover" (album). The rules themselves: `server/CLAUDE.md`, "Trash and covers".

## Text editor (canvas)
Reference: `docs/TEXTS.md`. The server renders every published HTML (`server/CLAUDE.md`, "Texts"); the editor edits a JSON block document.
- `public/app-assets/canvas.js|css` run in the iframe (the theme page); dialogue through `postMessage` (same origin, parent window),
  messages validated on both sides (`features/texts/bridge.ts`).
- Pure front-end logic (blocks, history, status) in `features/texts/{doc,status,bridge}.ts`, tested by Vitest.

## Checking in a real browser
`e2e/` (Playwright + Chromium, and Selenium + Firefox for library, collections, settings, site, drag and drop). Some defects were only
visible there; jsdom tests are not enough for the interface. `python e2e/run.py [names]` runs them, each against a throwaway server of its
own (SQLite, seeded copy of its data set; `e2e/README.md`); CI runs them all (job `e2e`): keep them green. A new scenario goes into
`SCENARIOS` of `run.py` and prints `N/M checks passed`.
Dev: `cargo run` (:8080) then `yarn dev` (:5173/admin/), log in first on :8080.
