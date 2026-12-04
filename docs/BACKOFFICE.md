# Backoffice (phase 7)

SolidJS application served by the Rust server under `/admin`, **behind the session**; the `/admin/login` page stays
rendered server-side, without JavaScript (`docs/ADMIN.md`). Code: `backoffice/`.

## Stack
(`tsconfig.json`: alias `@/*` → `./src/*` **without `baseUrl`** (deprecated); `@types/node` as a development dependency for `vite.config.ts`.)
**SolidJS 2** (`solid-js` + `@solidjs/web`) + `@solidjs/router` 2 (base `/admin`) · Tailwind CSS 4 · Kobalte 2 (accessible primitives, **alpha**)
with shadcn-style components (`src/components/ui`) · icons: `@lucide/solid` (the Solid 2 build of Lucide; `lucide-solid` stays on Solid 1) ·
logo of the top bar: `src/components/ui/logo.tsx` (an SVG component, `fill="currentColor"`, no `style` attribute: CSP) ·
TanStack Solid Query 6 (data, **release candidate**) · Vite 8 + `@solidjs/vite-plugin` 3 · Vitest 5 + `@solidjs/testing-library` 1 (jsdom).
API types generated from `docs/openapi.yaml` (`yarn gen:api`, `openapi-typesafe`); **the contract is versioned and tested on the server side**.
`vite.config.ts` sets `root` and the `@` alias to the **real path** of the project (`fs.realpathSync.native`): on Windows a terminal can
report `f:\…` while modules resolve to `F:\…`, the same file then gets two module ids, is bundled twice, and Solid contexts (the router's)
stop matching. `SOLID_DEV=1 yarn build` builds with Solid's development runtime (readable diagnostics, used for the E2E).

## SolidJS 2 (migration of 22/11/2026)
**Official references** (shipped with the packages, in the root `node_modules/`, written for coding agents but readable by anyone):
`solid-js/skills/solid-2.0/SKILL.md` (primer), `solid-js/CHEATSHEET.md` (whole API, migration from 1.x),
`solid-js/skills/reactivity-diagnostics/SKILL.md` (what each dev warning code means and how to fix it) and
`@solidjs/diagnostics/skills/agent-loops/SKILL.md` (checking reactive code with `captureArtifact` in Vitest tests: no warning, no extra
re-run). `@solidjs/diagnostics` (MIT) is a dev dependency since 24/11/2026: not shipped, so not in the third-party licenses.

Rules learned during the migration (each one was a real defect, most of them invisible to TypeScript and jsdom):
- **Writes are staged**: a setter applies on the next microtask; reading right after returns the old value. Tests call `flush()` after a write.
  In application code, **use the value you just wrote** instead of reading the signal back in the same tick (the text editor rendered
  `current()` right after `setH()` and the canvas was always one change behind; `requestRender(doc)` now takes the document). Logic
  that must see its own writes at once keeps a plain variable next to the signal (`features/texts/autosave.ts`).
- **Effects have two phases**: `createEffect(compute, apply, options?)`. Read reactive data **in `compute` only** and return plain values;
  `apply` does the side effect with them (it may return a cleanup). Never read a query-backed prop in `apply`: Solid Query creates primitives
  lazily on first read, and a primitive created in an effect callback aborts it silently (`PRIMITIVE_IN_EFFECT_CALLBACK`; the "New collection"
  dialog stopped opening). "Reset when X changes" effects return `{ id, … }` and compare with `prev` (no `defer`).
  `apply` gets `(value, prev)`: never pass a function whose second parameter means something else (`createEffect(ui, saveUi)` was a bug).
- `onMount` → `onSettled` (return the cleanup); `on()`, `batch`, `createResource`, `splitProps` (→ `omit`), `classList` (→ `class` arrays/objects) are gone.
- Initial values taken once from props: `createSignal(untrack(() => props.x))`; a prop copied into local state that must follow it:
  `createSignal(() => props.x)` (writable derived signal). Plain copies of store data: `snapshot()` (the undo history of the text editor).
- In `For` callbacks and plain functions called from JSX, items are read once: use accessors (`const key = () => …`) for anything that
  can change (a tree node keeps its identity when its children change).
- Event handler expressions are evaluated once: `onClick={() => props.onToggle?.()}` when the handler prop can change.
- **Attributes**: `false` **removes** an attribute and `true` writes it empty. Boolean ARIA states go through `aria()` (`lib/utils.ts`:
  `"true"` / `"false"`); `draggable="false"` as a **string** (the compiler drops `draggable={false}` entirely: Firefox native drag again);
  boolean `data-*` read by tests or CSS: `String(…)`. HTML attribute names are lowercase in JSX: `maxlength`, `tabindex`, `novalidate`.
- **Router 2**: routes are configuration (`createRouter`, `index.tsx`), links are plain `<a>`, there is no `<Navigate>` (a `redirect()` route
  component navigates during setup). A path starting with `/` is **not** relative to the base: build every internal `href` and `navigate()`
  target with `appHref()` (`lib/path.ts`). `useLocation()` still returns the full path (`appPath()` removes the prefix).
- **Queries**: Solid Query 6 makes `query.data` an async read that suspends into `<Loading>` (forever for a disabled query) and throws to
  `<Errored>`. Create queries with `useQuery` / `useInfiniteQuery` from `@/api/query` (never from `@tanstack/solid-query` directly): same
  result with a non-suspending `data` (`undefined` until there is data), so screens keep their inline spinner and error message.
  `index.tsx` wraps each section in `<Errored>` + `<Loading>` as a safety net only. A query function never resolves to `undefined` (use `null`).
- The thumbnail-size slider (`components/ui/slider.tsx`) is a native `<input type="range">` since 01/12/2026. Kobalte 2 alpha's `Slider`
  did not move (its thumb marked itself editable in `onSettled` with an index looked up too early, −1) and copied its `value` prop
  into its own state from an effect (`STRICT_READ_UNTRACKED`, `EFFECT_WRITES_OWN_SOURCE`, `EFFECT_RELAY_TEAR`, the last one also
  reported on `PhotoGrid.tsx` `hasMore`). Controlled, no local state; the filled part of the track is a gradient up to `--fill` (CSSOM).
- Pre-release libraries: Kobalte 2 (alpha) and Solid Query 6 (RC) may still change.
- Bundle: ~624 kB (198 kB gzip) against ~463 kB (140 kB gzip) with Solid 1 (bigger Solid, router, Kobalte and Query versions).
- **Code splitting** (02/12/2026): `vendor` (the libraries, 139 kB gzip: unchanged by a release of the application, so it stays in the
  browser cache) + `index` (shell, Library and shared code, 48 kB gzip) on the first load; one chunk per section loaded on demand
  (`src/sections/{texts,site,settings}.ts`: Texts 11 kB, Site 12 kB, Settings 6 kB gzip), fetched in the background 2 s after the page
  has loaded. A new screen of a section is exported by its `src/sections/*.ts` and routed with `page(loadX, "Name")` in `index.tsx`;
  never import it statically from `index.tsx` (it would join the first load). Libraries are 2/3 of the code and the Library needs most
  of them (Kobalte included), so the first load only shrank by 11 % (211 → 187 kB gzip); the gain is mostly the cache across releases.
  A tab left open during an upgrade asks for chunks that no longer exist: `vite:preloadError` reloads the page once (not for a
  background preload; a second failure within a minute shows the section's error screen).

**Package manager: yarn 4** (`packageManager` in `package.json`, enabled by `corepack enable`; the globally installed yarn 1 does not work).
**yarn workspace at the repository root** (root `package.json`, single `yarn.lock`, `.yarnrc.yml`): it contains `backoffice` and the theme
CSS tools (`yarn css:build`). CI and the `Dockerfile` run `yarn install --immutable` (no more `package-lock.json`). The interface
colors are in `themes/common/theme.css` (imported by `src/styles.css`), shared with the login page.

## Solid diagnostics (check of 24/11/2026)
Solid's dev runtime reports anti-patterns as `[CODE]` console warnings (`yarn dev`, or a `SOLID_DEV=1` build); each code's repair is in
`node_modules/solid-js/skills/reactivity-diagnostics/SKILL.md`. Fix the cause, never silence a code (`untrack`, a write deferred to a
microtask). Rules learned from the first check (41 reports, 11 codes → none left in our code):
- **Never keep derived state in sync with an effect** (`createEffect(source, v => setX(…))`): readers see the new source with the stale
  copy for one flush (`EFFECT_RELAY_TEAR`). Derive it: a `createMemo`, or for **editable state that starts from a source** (a form over
  server data, a selection reset with the view), a **writable derived signal** `createSignal((prev) => …)`: it re-derives in the same
  flush when its source changes, keeps what was written meanwhile, and receives it as `prev`. Examples: `useSelection` (pruned, reset per
  view, follows the photo shown), the Administrator form, the theme settings form, `TrashScreen`'s selection and confirmation.
- **A form per item** (inspectors) is created anew for each item with a keyed `Show` on its id (`Inspector`, `InspectorPanel`), its fields
  read once: no reset effect, and a reload of the same item keeps what is being typed.
- **No reactive read in an effect's apply half**, including through a helper (`selection.only` read the order there:
  `STRICT_READ_UNTRACKED`).
- **A memo returning a new array** for the same content needs `equals` (`UNSTABLE_MEMO_OUTPUT`, `useSelection.selected`).

How to check:
- **Vitest**: `captureArtifact` + `expectNoDiagnostics` from `@solidjs/diagnostics` (`useSelection.test.ts`, `AdminPage.test.tsx`). jsdom
  does not reproduce everything (the inspector's old tear only showed in Chrome).
- **Browser**: `e2e/scenario_smoke.py` prints every code seen (reported, not failing). With `@solidjs/diagnostics`
  declared, `yarn dev` also serves `/__solid/diagnostics` (`begin`, `end`, `whyDidRun`, `costs`): an `end` returns an artifact with every
  re-run and its cause chain, including the attribution-only codes (`UNSTABLE_MEMO_OUTPUT`, `ABANDONED_FLIGHTS`…). Captures must not
  reload the page (navigate inside the app).
- **Stable list identity** (`UNSTABLE_LIST_IDENTITY`): a `<For>` over objects derived on each read (`flattenAlbums`, `flattenSets`, the
  sidebar's visibility groups, inline `fields={[…]}` arrays) is keyed by a stable field (`keyed={(a) => a.id}`; the row then gets an
  accessor: `a().label`). Lists straight from a query need nothing (structural sharing keeps the objects). **Lucide icons take constant
  props**: `Icon` rebuilds its nodes on any prop change and its internal `<For>` recreates them all (the 5 nodes of `Trash2`). A
  changing class goes on a wrapper: `<span class={cn("inline-flex", on() && "text-primary")}><Trash2 class="size-4" /></span>`; color
  through `currentColor`, rotations on the span, a fill through `[&>svg]:fill-current` (Lucide sets `fill="none"` on the `<svg>`).
- **Query inputs derived from the URL are equality-gated**: a query's options accessor re-runs on every change of
  what it reads, and each re-run passes new options to Solid Query's observer (`EFFECT_RELAY_TEAR` on `router.location`,
  `ABANDONED_FLIGHTS` when it repeats). Read a memo that only changes when the key does: `usePhotoView` gives
  `photoQuery` `createMemo(() => (index() < 0 ? photoId() : null))`, not the expression itself (it changed on each step).
  Likewise, a key only holds what its own view uses (`photosKey`: `lastImport` for "Latest import" only). An effect that
  starts a fetch never reads that query's state in its compute (`hasNextPage`, `isFetchingNextPage`: the fetch changes it,
  `EFFECT_WRITES_OWN_SOURCE`); start it from the event handler when possible (`usePhotoView.step`).
- **Keyed rows read their item in a tracking scope** (`STRICT_READ_UNTRACKED`): with `keyed={(x) => x.id}` the row gets an accessor;
  read `x()` in JSX, a memo or inside a handler (`onClick={(e) => select(p(), e)}`, not `onClick={select(p())}`). A component taken
  from the item goes through `dynamic(() => item().icon)`. A row that keeps the same object for its whole life (keyed by id on a store
  reconciled by id, the album tree) may read it once with `untrack(n)` and say why in a comment.
- Known reports **not from our code** (no change): unnamed `signal` relays and `store.status`
  writes inside Solid Query 6 rc (located in the router's `components.jsx` or at a query's call site, e.g. `PhotoGrid.tsx` `hasMore`,
  the translations in the inspectors); `ABANDONED_FLIGHTS` on a direct link to a photo not loaded yet
  (one request each for the photo and its translations, re-read by Solid Query while pending), or while the site languages load (one network request per item, checked in the server log); Chrome's
  `[DOM] Password field is not contained in a form` (Administrator page).

## Developing
```bash
cd server && cargo run -- seed && cargo run            # API + pages on :8080
cd backoffice && yarn install && yarn dev              # http://localhost:5173/admin/
```
First log in on `http://localhost:8080/admin/login` (the session cookie is shared between ports), then open `:5173/admin/`.
`yarn build` produces `dist/` (files under `app-assets/`); the server serves it from `ADMIN_DIR` (default `../backoffice/dist`).
Without `dist/`, `/admin` shows a fallback console.

## Code structure and quality
```bash
cd backoffice && yarn lint && yarn format:check && yarn test && yarn build   # what CI runs (lint and format block)
yarn lint:fix && yarn format                                               # fix what can be fixed automatically
```
- **Pre-commit hook** (husky + lint-staged, installed by `yarn install` at the root through `postinstall`; config: root
  `lint-staged.config.mjs`): on the **staged** files only, ESLint `--fix` then Prettier `--write` for `backoffice/`, `rustfmt` for
  `server/**/*.rs`; the fixes are added to the commit, an error that cannot be fixed blocks it. Clippy, tests and typecheck stay in CI
  (minutes). Skip in an emergency: `git commit --no-verify`. Nothing happens without `.git` (Docker build) or with `HUSKY=0`.
- **ESLint 10** (`eslint.config.mjs`, flat config): `typescript-eslint` *strict* and *stylistic* with type information, `eslint-plugin-solid`.
  `solid/reactivity` is off: written for Solid 1, it does not know split effects (the "SolidJS 2" rules above replace it).
  Project rules enforced: `useQuery` only from `@/api/query`; `fetch` only in `api/client.ts`; **a feature never imports another feature**;
  `draggable={false}` and HTML `style` attributes rejected; no comma-operator control flow, no non-null assertion, no `any` outside tests.
  An `eslint-disable` needs a comment saying why (two today: the control-character check of `isSafeLink`, the typed setting reader).
- **Prettier** (`.prettierrc.json`, 140 columns; ignore list: root `.prettierignore`). The one formatting commit is listed in
  `.git-blame-ignore-revs` (`git config blame.ignoreRevsFile .git-blame-ignore-revs`).
- **Layout** of `src/`:
  - `api/`: the HTTP client (`errorMessage`, `parseErrorBody`), the non-suspending query hooks (`query.ts`), data shared by several
    features (`account.ts`: the logged-in user; `settings.ts`: settings queries and `createSettingsForm`).
  - `components/`: generic UI (`ui/`, Kobalte wrappers, `confirm-dialog`) and `settings-page.tsx` (building blocks of section pages).
  - `lib/`: framework-light helpers, each tested: `selection` (with `gridKeyAction`), `debounce` (`createDebounced`, cleared on
    unmount), `action` (`useAsyncAction`: busy flag and toasts), `text` (`plural`), `languages`, `options`, `dates`, `dnd`, `upload`.
  - `features/<name>/`: screens, `queries.ts` (query factories and a `use…Actions()` hook whose writes invalidate what they change:
    **components never call `api()` nor build query keys**), `use…` hooks for screen logic, pure modules with tests.
- A large screen is split by responsibility, e.g. the library: `useLibraryScreen` (view from the URL, display options, queries),
  `useSelection`, `useLibraryDnd`, `useCreateCollection`, `usePhotoActions`, `fileImport`, then display components
  (`PhotoListState`, `FeaturedAlbums`, `InspectorPanel`); `Library.tsx` composes them.

## Application security
Strict CSP (`default-src 'none'; script-src 'self'; style-src 'self'; connect-src 'self'; img-src 'self' data: blob:`): **no inline script nor
style, no `eval`**. Dynamic styles go through the CSSOM (`style={{…}}`), never through an HTML `style` attribute.
Expired session (401) → redirect to `/admin/login?next=…`, except a 401 `invalid_credentials` (wrong password typed in a form,
e.g. the current password of a password change: the form shows it; `isSessionLost` in `api/client.ts`). The index is never cached; hashed files are cached forever.

## Layout
| Folder | Content |
|---|---|
| `src/index.tsx` | routes (lazy sections), query client, background preload, reload after a deploy |
| `src/sections/` | entry module of each lazy section (Texts, Site, Settings): one chunk each |
| `src/shell/` | top bar (phone: ☰ menu in a sheet), account menu, upcoming sections |
| `src/features/library/` | **Library**: `Library.tsx` (page), `Sidebar`, `PhotoGrid`, `LibraryToolbar`, `BottomBar`, `Inspector`, `ImportDialog`, `CollectionDialog`, `CategoryField`, `CategoryInspector`, `categories.ts`, `model.ts` (views ⇄ URL ⇄ API parameters), `queries.ts` |
| `src/lib/` | selection (click, Ctrl, Shift), uploads with progress, dates, licenses, paths, media queries (`media.ts`) |
| `src/components/ui/` | buttons, fields, dialogs, sheets, menus, tooltips, notifications, slider, progress |
| `src/api/` | client and generated types |

## Small screens (design of 02/12/2026, done on 03/12/2026)
Three widths: **desktop** from 1024 px (`lg`, unchanged), **tablet** 768–1023 px, **phone** below 768 px (`md`). Layout is CSS first
(`md:` / `max-md:` classes); `lib/media.ts` (`createMediaQuery`, `WIDE`) only where the code depends on the width.

- **Step 1 (done)**: foundations.
  - `components/ui/sheet.tsx`: panel sliding in from an edge (left, right, bottom), built on the Kobalte dialog (focus trap, Escape,
    outside tap), title bar with a close button.
  - Top bar (`shell/Shell.tsx`): on a phone, ☰ opens a sheet with the sections, "View the site", the account and "Log out" (rows of
    44 px; closed with `onFlush` when a link is chosen); the bar shows the current section. Tablet and desktop unchanged.
  - Site and Settings (`SectionLayout`, `root` prop): on a phone, the section's address (`/site`, `/settings`) shows its menu as a page,
    and every page starts with "‹ Site" back to it; from a tablet up the index still opens the first page (`sectionIndex` in
    `index.tsx`, also on rotation to a wider screen). `SettingRow` stacks its label above the control, forms of Tokens and Redirects stack
    their fields, theme cards never exceed the width.
  - Dialogs (`DialogContent`) take the whole screen on a phone; `compact` keeps a short confirmation as a card (`ConfirmDialog`).
- **Step 2 (done)**: the Library (`Library.tsx`, `DESKTOP` in `lib/media.ts`).
  - Columns: the left column from a tablet up, on a phone a left sheet opened by the view title of the toolbar ("Content ▾",
    `onLibraryMenu`); the inspector column on a desktop only, below a "Details" sheet (ⓘ of the toolbar, `onDetails`): from the right on
    a tablet, from the bottom on a phone (`InspectorPanel` `embedded`: no border nor title bar). Both close when the view changes
    (writable derived signals reset by `view()`). The Tags screen does the same for its inspector (a sheet titled with the tag's name,
    opened by choosing a tag, closing it leaves the choice).
  - Toolbar: labels become icons below the desktop width; on a phone the search is an icon that shows a full-width field. The Edit,
    Adjust and Share menus are unchanged (every action of a selection is still there). Bottom bar on a phone: the sort, the count,
    "Select all", an import button (the phone's file picker through the import dialog); no size slider, and the display mode group only
    in the photo view ("Thumbnails" back to the grid).
  - Grid (`PhotoGrid` `compact`, below the tablet width): three square thumbnails a row, no labels, a check badge on selected ones.
  - Touch (by `pointerType`; a mouse keeps the desktop behaviour at every width): a **tap opens the photo**, a **long press** (450 ms,
    10 px of slop, a short vibration where supported) starts the **selection mode**: taps then add or remove photos, and a
    `SelectionBar` replaces the bottom bar (✕ to leave, "N selected", "Select all", "Details", delete). Removing the last photo, ✕, a
    deletion or another view leaves the mode. Its own state (`selecting`), because leaving the photo view keeps that photo selected.
    The click that follows a long press and the context menu are swallowed; `-webkit-touch-callout: none` on thumbnails.
  - Album and set cards: a tap opens them (a mouse click still selects, a double click opens).
  - Photo view: a horizontal swipe (50 px, mostly horizontal) goes to the previous / next photo; `touch-pan-y` keeps vertical scrolling;
    the focal point mode takes every gesture (`touch-none`); the zoom pan ignores touch.
  - No drag and drop on touch (`lib/dnd.ts` ignores `pointerType === "touch"`): a scroll never starts a drag; every drag has a menu or
    inspector equivalent (Edit menu, "Add to an album", the collection's Place).
- **Step 3 (done)**: the text editor (`docs/TEXTS.md`, "Small screens"). Tablet: "Blocks" (palette, structure) and "Block settings" as
  sheets. Phone: limited editing, the text of the existing blocks, formatting, undo, preview and publication (the canvas gets
  `{t: "mode", limited: true}` and hides its block toolbar). Texts list adapted to a phone.
- Decided (03/12/2026): tap = open, long press = select; the editor on a phone is limited to the text of the existing blocks.

## Drag and drop and import
As in Koken, everything can be grabbed:
- **Photos of an album**: reorderable by drag and drop (orange insertion line) **whatever the sort**. In an album sorted by a field (date,
  title…), the first drop turns the order shown into the manual order and switches the album to "Manual" (`POST /albums/{id}/photos/move`
  with `from_current_sort`, one transaction; photos in the trash keep their place), a hint says so during the drag and a toast confirms it.
  Changing the sort from the menu does not touch the positions: a previous manual order comes back when "Manual" is chosen again.
  Grabbing an unselected photo selects it; grabbing a selected photo takes the whole selection.
- **Featured photos** (`/library/featured`): always shown in the **order of the site** (home, `/featured`; `?sort=featured`, the sort menu is
  replaced by a note) and reorderable like the photos of an album (`POST /photos/featured/move`, optimistic). **Featured albums**
  (`/library/featured-albums`): cards reordered by dragging (`FeaturedAlbums.tsx`, its own `createDnd`) or with the "Move earlier / later"
  arrows (keyboard alternative; `POST /albums/featured/move`). Rule: a newly featured item shows first until moved (`queries::featured_order`).
- **Without dragging** (keyboard, 02/12/2026): wherever photos can be reordered by dragging (an album, "Featured"), the selected photos
  move with **Alt + ← / →** (also ↑ / ↓: one place), **Alt + Home / End** (start, end), or the same four entries of the toolbar's Edit
  menu (disabled when the move does nothing). Same server move as a drop (a sorted album switches to the manual order, explained);
  `preventDefault` keeps Alt + ← from going back in the history; each move is announced (`aria-live`, "2 photos moved one place
  later"). A collection's **Place** (inspector): its set (a `Select`: top level or any set but itself and its own sets) and four position
  buttons among the collections the left column shows next to it (at the root: its visibility group). Logic: `reorder.ts` `moveTarget`
  (block of the selection in the order shown; "after X" = before the item that follows X in the full order; not past the last loaded
  photo while more are to load) and `albumTree.ts` `siblingOrder`, both tested.
- **Photos onto an album** of the left column (target highlight): added without duplicates. Sets reject photos.
- **Albums**: reordered among their siblings (top/bottom of the row) or put **into a set** (middle of the row); never into themselves nor into a
  descendant; at the root, only within a visibility group. The receiving set expands.
- **Desktop files** dropped on the grid (or on an album of the column): imported right away, **private**, into the open album if any;
  the import dialog is no longer needed. A file dropped elsewhere is never opened by the browser.
- **Progress panel** (at the bottom, next to the left column) shared by the import dialog and drops: 2 concurrent uploads, batches
  following each other, cancellation, per-file errors; it tucks itself away after 6 s if there is no error.
- Escape cancels a drag; auto-scroll near the edges only starts after 350 ms in the edge zone.

Technique: internal drag uses **pointer events** (`lib/dnd.ts`), not native HTML drag and drop: same behavior everywhere, controlled preview and
indicators, testable with real mice. Desktop files go through native events instead (`filedrop.ts`). Targets are
recognized by attributes (`data-photo-id`, `data-album-row`, `data-parent`, `data-next-sibling`, `data-group`, `data-photo-list`, `data-autoscroll`):
`features/library/dnd.ts` is the only place that interprets them (a `photo-slot` with `albumId: null` = the featured order). Server side:
`POST /api/albums/{id}/photos/move`, `POST /api/albums/{id}/move`, `POST /api/{photos,albums}/featured/move`
(the list is paginated: the browser cannot send back the full order). Photo reordering is **optimistic** (`moveInPages`).

## Categories (02/12/2026)
- **Left column**: a "Categories" section (collapsible), each category with its photo count (`usage.photos` of `GET /categories`, logged-in
  only, photos and albums in the trash not counted), then "New category…" (inline field: Enter creates it, or finds the existing one of
  that name, case ignored, and opens it).
- **View** `/library/category/<slug>` (slug escaped in the path): the photos filed under it (`?category=`), every Library tool available.
- **Inspector**, nothing selected (`CategoryInspector`, mounted once per category id): title (saved on blur; the slug, hence the public
  address, does not change; language tabs for its translations, as for photos and albums), what it holds ("3 photos, 1 album"), link to its public page, deletion with a confirmation that names what
  loses the category (the content stays). Then back to Content.
- **Photo and album inspectors** share `CategoryField`: chips, "edit" menu (check existing categories), "new" (a field beside the menu,
  not in it: a menu takes the keys): creates or reuses, then assigns. `invalidateLibrary` now also re-reads the categories (their counts
  change with every assignment, deletion or restoration).

## Tags (02/12/2026)
- **Screen** `/library/tags` ("Tags" in the left column, under "Private"; it stays highlighted in a tag's view): every tag (`tagsQuery`
  reads all pages of `GET /tags`, 200 at a time, shared with the tag suggestions) with what carries it (`usage`, logged-in only, photos and
  albums in the trash not counted, "unused" otherwise); filter (case and accents ignored), sort by name, most or least used; ↑ / ↓ move
  the choice. Pure logic in `tags.ts` (`filterTags`, `sortTags`, `renameOutcome`), tested.
- **Inspector** of the chosen tag (`TagInspector`, mounted once per id): name (saved on blur; spaces normalized as on the server; the
  name is the address of its public page, so renaming changes it); **typing the name of another tag** (case ignored) asks to **merge**
  the two (`POST /tags/{id}/merge`: whatever carried it carries the other one, once; it is deleted; cancel restores the name), then
  chooses the remaining tag; what carries it; "Show its photos"; link to its public page; deletion with a confirmation that names what
  loses the tag.
- **View** `/library/tag/<name>` (escaped in the path): the photos carrying it (`?tag=`, exact name, case ignored), every Library tool
  available; there the toolbar search stays in the title and the caption.

## Collections (albums and sets)
- **Views**: `/library/group/{public|unlisted|private}` (the root collections of a visibility, like the sections of the left column) and opening
  a **set** show their collections as **cards** (stack of two "sheets", cover, counter, favorite/unlisted/private badges). An album shows its photos.
- **Cards**: click = selection (the inspector shows the collection), double click = open, drag = reorder (left/right edge) or put into a set (center);
  photos or files dropped on an album card are added to it. Same bans as in the tree.
- **Collection inspector** (open album or set, or chosen card): covers (removable; "Edit → Set as cover" from an album), title, description,
  summary, categories, tags, visibility, featured (with "Featured since …", from `featured_at`), public link, publication date (editable), creation, modification, deletion (rejected for a non-empty set).
  Group inspector: number of albums and sets.
- **Creation**: title required (message "This field cannot be empty"), starting visibility = `import.collection_visibility` setting, summary, tags (with the recent
  tags in one click), existing or new categories, parent set (by default the open set).
- Server: `GET /api/albums/cards` (cover: `queries::album_cover`, same rule as the site).

## Site (`/admin/site/…`)
Everything that shapes the public site: **Site publication**, **SEO**, **Themes**, **Redirects** (`/admin/site` opens Themes).
- **Site publication** (`/admin/site/site`): **site icon** (`SiteIconField.tsx`: preview at 16, 32 and 64 px on a light and a dark background,
  Upload/Replace and Remove, saved at once; size checked before sending; see `docs/THEMES.md`, "Site icon"), **logo** (`SiteLogoField.tsx`: the
  logo and its dark variant, previewed 40 px high on a light and a dark background, the logo itself on the dark one while there is no
  variant; the variant can only be added once a logo exists; "Site logo" in `docs/THEMES.md`), default language, enabled languages,
  copyright notice; public address read only (`PUBLIC_URL`).
- **SEO** (`/admin/site/seo`): a tab per enabled language (title, description, keywords: `site.seo`, see `docs/I18N.md`). Keys and validation: `docs/SETTINGS.md`.
- **Code and resources** (`/admin/site/code`, `features/site/code.tsx`, logic in `siteCode.ts`): analytics, fonts, scripts and stylesheets on every
  public page (`site.code`, `docs/THEMES.md`, "Site code"): resources list (kind, https address, defer/async, attributes), raw `<head>` and end of
  page code, one-click **Plausible** (domain), **Google Analytics** (measurement ID, validated before it goes into the snippet) and **Google Fonts**.
  Both pages are components of `features/settings/pages.tsx` (`SitePage`, `SeoPage`) mounted in the Site layout (`features/site/layout.tsx`, `index.tsx`).
- **Themes**: cards (author, version, parent, **Active**), activation that **checks the whole theme** (a broken template is rejected, the faulty file is named, the active theme does not change),
  invalid or incompatible theme listed with its reason (neither activatable nor configurable). **Settings generated from the theme's `settings.schema.json`** (color, number, checkbox, list, text) with immediate
  validation (mirror of the server); only values **different from the theme defaults** are saved (the defaults of a future version will therefore apply); "Reset to default values".
  Translatable text fields (`"translatable": true`): with several site languages, a tab per language; the other languages' tabs show only those
  fields, an empty one shows the default language's text in grey (`docs/I18N.md`, "Theme settings").
  **Install a theme…** (`ThemeInstall.tsx`, 03/12/2026): a zip is uploaded, the server's report is shown in a dialog (version, author, parent,
  files, own templates, languages, settings, the version replaced on an update, and the **scripts with a warning**, or "No JavaScript"); Cancel drops the upload,
  Install / Update installs it (not activated). Installed themes carry an "Installed" badge and a Remove button, disabled with the reason in its title
  for the active theme or a parent (`removalBlock` in `logic.ts`); removal asks for confirmation. Hidden when the server disables installation.
  **Preview** (every valid theme but the active one): the site opens in a new tab with that theme, for this session only (the tab is opened before
  the request, otherwise it is blocked as a pop-up); a status bar on the page says so, with "End the preview". **Restore** (installed themes with a
  kept version, "Previous version: vX"): confirmation naming both versions, then the swap (`docs/THEMES.md`). **Download** (every theme): a plain
  link to `GET /api/themes/{name}/archive` (`themeArchiveUrl` in `queries.ts`), the browser saves `<name>-<version>.zip`.
- **Redirects**: creation (old path, destination path or full URL, 301/302/307/308), check before sending, list with origin (manual, address change), visits,
  search, pagination, deletion with a confirmation of the consequence (404).
- Code: `features/site/` (pure and tested `logic.ts`, `themes.tsx`, `redirects.tsx`, `layout.tsx`); the navigation-column layout is shared with the Settings (`SectionLayout`).

## Trash (`/admin/library/trash`)
- **API** (`routes/trash.rs`): `GET /api/trash` (deleted photos and collections, most recent first), `POST /api/trash/restore`, `POST /api/trash/delete`
  (**permanent** deletion: database rows then files on disk), `DELETE /api/trash` (empty). Bodies carry `photo_ids` and `album_ids`;
  ids that are not in the trash are ignored and the response gives the number actually affected. Texts have no soft delete.
- **Restore**: a photo gets its albums back (links are never erased by the soft delete); a collection whose parent is still
  in the trash goes back to the root. Slugs are unique even for deleted content: a restore cannot cause a conflict.
- **Permanent deletion of a collection**: its remaining sub-collections move to the root (the parent foreign key is restrictive).
- A logged-in user can load the previews of a deleted photo (`/media/…`), so that the screen shows them; an anonymous visitor gets 404.
- **Screen** (`TrashScreen.tsx`): deleted collections as a list, photos as a grid, restore / delete permanently (with confirmation) / empty.
  A photo is selected by its id, a collection by `-(id + 1)` (−1 stays "deselect all").
- **Drag and drop**: any photo or collection can be dropped on the **Trash** entry of the left column (`data-trash-drop` target, no confirmation:
  it is reversible). From the trash, drop on **Content** (`data-restore-drop`) to restore, or on a standard album to restore **and** add
  the photos to it. A collection that still contains albums is rejected by the server (409) and the message is shown.

## Settings
See `docs/SETTINGS.md` (Administrator, Import, Images, API tokens, System; Site publication and SEO are in the Site section).
Languages and SEO texts: `features/settings/languages.ts` (pure, tested; language names through `Intl.DisplayNames`).

## Single photo view (Koken's "photo" display)
Third display mode of the footer (Thumbnails | List | **Photo**), as in Koken: the photo replaces the grid **in place** (columns, toolbar and
inspector stay). Opened by a double click, Enter, or the footer button (enabled when a photo is selected). Code: `usePhotoView.ts` (URL,
history, selection, pages), `PhotoStage.tsx` (display and tools), pure logic in `viewer.ts` (tested).
- **The photo is in the URL** (`/library/album/3?photo=12`, `model.ts::photoParam/viewHref`): opening adds a history entry, Prev/Next replace it,
  so Back returns to the thumbnails and the address can be reloaded or shared. A photo not loaded yet is read on its own while the next pages load;
  an unknown photo goes back to the thumbnails. Only grid/list are remembered (`localStorage`); "photo" never is.
- Leaving: the Thumbnails or List button, another view in the left column (the URL changes), Escape, Back. The photo shown stays selected.
- While it is shown: the selection follows the photo (inspector, Edit and Share act on it); the footer shows **Prev · "2 of 70" · Next** instead of the
  sort, the counts and the thumbnail size; Filter and search are disabled. Under the photo: title | file name | size.
- Keys (on the window, ignored in input fields, menus and dialogs): ← → previous/next, Escape leaves the current tool, then the view.
- **Zoom 100%** (button, or double click on the photo: centred on that point; double click again to fit): the original
  (`PhotoDto.original_url`, authenticated only) when browsers display its format (JPEG, PNG, GIF, WebP, AVIF), otherwise (RAW, TIFF) the
  largest derivative; if the original fails to load, the derivative is used. Dragged to pan.
- **Focal point** (⊕ button): a marker on the photo, dragged and saved on release (`PATCH focal_point`, the server purges the derivatives).

## Image loading
Every admin image of a photo goes through `components/ui/loading-image.tsx` (`LoadingImage`): a pulsing placeholder until it has
loaded, a short fade-in, the "preview unavailable" icon if it fails; the state belongs to the current `src` (another photo in the same
element starts over). **Its parent must be positioned** (`relative`): the placeholder fills it. Used by the grid and the list, album
cards, the inspectors, the trash and the text photo picker. The single photo view shows the small version (already cached by the grid)
blurred, with a spinner, until the large one has loaded (also after Prev/Next); the zoom shows a spinner while the full resolution loads.

## Translations of photos and albums
Reference: `docs/I18N.md`. With **several site languages** (`useSiteLanguages` in `api/settings.ts`), the photo and album inspectors
show language tabs above the translatable fields (`TranslationFields.tsx`: `Translatable`, `LanguageTabs`, `TranslationFields`; pure
logic in `translations.ts`, tested). The default language edits the base fields; another one edits the translation (photo: title,
caption; album and set: title, description, summary), with the default-language text as placeholder (grey italics: what the site
shows while the field is empty). Saved on blur (`PUT /photos|albums/{id}/translations/{locale}`, every field: the API replaces the
translation); a translation left empty is deleted, as with "Remove the translation". A dot marks the languages that have one. The
language chosen is kept from one item to the next, and shared by both inspectors (translating a series = choosing the language once).
With one language, nothing changes. Not offered for a multiple selection.

## Conventions
- A library view **is a URL** (`/library`, `/library/album/3`, `/library/date/2024/5`, `/library/favorites`…): no hidden view state.
- The router returns the **full path** (`/admin/library/…`): always go through `appPath()` / `parseView()`; links and navigation go through `appHref()`.
- **TanStack queries: freeze the parameters in the options accessor**, never in the query function (`const id = idAccessor(); return { queryKey: [..., id], queryFn: () => api(`/x/${id}`) }`).
  TanStack keeps the last query function registered for a key and calls it back as is: two components sharing a key (the open album and the inspected album)
  would get mixed up. Regression test: `queries.test.tsx`.
- After any write: `invalidateLibrary` (through `useLibraryActions`). `<select>` elements go through the `Select` component (which reapplies the value
  after the options are rendered). A DOM node cannot be reused: a repeated fragment is a **component**, not a constant.
- Display settings (sort, thumbnail size, mode) are kept in `localStorage`; neither the search nor the filters.
- Interface text in English, directly in the components (no i18n for now). Dates use the `en-GB` format ("11 May 2024").

## Status
Done: shell, complete **Library** (filters, date archive, collection tree, grid and list, mouse/keyboard selection, sorting, text
and tag search, single and batch inspector, import with progress, creation of albums and sets, adding to/removing from albums, deletion).
Drag and drop and import by dropping files are done (see above).
Collection views, the album inspector, the **Settings** and the **Site** section (site publication, SEO, themes, redirects) are done.
The **trash** (API, screen, drag and drop both ways) is done.
Cover: in an album, a photo's inspector offers "Set as cover" (a second click removes it); the cover has a badge in the grid, and without a choice the first photo (dimmed badge) is used as the cover.
A **set** has no photos of its own: in a collection of a set (up to 3 levels), a photo's inspector also offers "Set as cover of the set "…""
(one button per ancestor set). A collection's inspector shows the **effective cover** and its origin (chosen, first photo, or cover of a child collection),
and **warns** when the site will not show this photo (not public), with "Make the photo public". Dropping photos on a set stays impossible (also rejected by the server). Texts: visual block editor (see `docs/TEXTS.md`). Categories, tags (screen, merge) and the keyboard alternative to reordering are
done, and small screens (see "Small screens"). Remaining: dark/light mode.

## Tests
`yarn test` (Vitest: logic, drop targets, upload queue, forms, themes, text editor and its autosave, components, dialogs, query regression)
and `backoffice/e2e/`: 12 scenarios in a real browser (Selenium/Firefox: library, collections, settings, site, drag and drop;
Playwright/Chromium: trash, texts, cover, site icon, translations, photo view, smoke), run by **`python e2e/run.py`**, each against a
throwaway server of its own (SQLite, temporary storage, a seeded copy of its data set: no snapshot nor fixed path), and in CI (job `e2e`).
See `e2e/README.md`. The smoke scenario (36 checks: links, redirects, inspector saved on the server, ARIA states, `draggable`, Kobalte menu
and dialog, `Select`, drag and drop, text canvas, no console error nor CSP violation) also lists the Solid diagnostics seen in our code.

## Screenshots
`docs/screenshots/`: library, list, multiple selection (batch inspector), import, new collection, dragging photos, photo to an album, dragging an album, dropping files, import panel (Firefox, demo data, French interface at the time).
