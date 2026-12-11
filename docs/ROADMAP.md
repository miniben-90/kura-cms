# Scope and roadmap

## Status (03/12/2026)
This block is the current truth; the sections below are the reference (decisions, phases), `docs/HISTORY.md` the dated log.
Keep it short: update it at the end of each piece of work, and add the details to `docs/HISTORY.md` (newest first).

**Done**: phases 0 to 6 (6f: installation MVP); phase 7 almost entirely (Library, drag and drop, settings, Site, trash, texts, covers,
featured, site logo with a dark variant, theme installation from a zip); native HTTPS (files or Let's Encrypt) with optional HSTS; i18n lots 1 to 3, SEO per language, translatable theme texts; hardening (security reviews, timeouts, theme budget, image queue,
database pool, local-only health check, dependency audit); CI on SQLite and PostgreSQL, amd64 + arm64 image releases.

**Open**
- Server: public search (proposal below, "Public search"; on hold by decision of 02/12/2026).
- Themes: child-theme starter, CLI installation; marketplace later.
- i18n: backoffice languages (lot 4, by the user; theme setting labels already follow `lib/ui-language.ts`); native review of the catalogs (user reports).
- Dependencies: Solid Query 6 is a release candidate; `chrono` is unmaintained (through SeaORM, no fixed version: an audit warning).
- Documentation: no guide of the administration itself in `Documentation/` (installation and operations only).

**Decided against or postponed**: import from Koken (dropped, 26/11/2026); a separate origin for the administration (it stays under
`/admin`, 27/11/2026); backups (left to the administrator, documented); the theme marketplace (later);
translated tag names (not planned: free keywords, their name is their address).

## Goal
Replace Koken with kura-cms: Rust API (axum + SeaORM) + SolidJS administration. **Clean installation only**: no migration of Koken data (decided 26/11/2026).

## Scope

**MVP (v0.1)**: users and login; photo upload (images); on-demand image derivatives with cache;
albums (tree, manual order, covers); tags and categories; essays and pages; settings; public read API;
simple public site (MiniJinja).

**After the MVP**: theme marketplace, *smart* albums, favorites and "featured", video/audio, remote storage, drafts, trash, activity log,
plugins, Lightroom compatibility.

**Out of scope**: existing Koken themes, `<koken:…>` tags, Disqus comments, web installer.

## Decisions

| Topic | Chosen option (can change) | Reason |
|---|---|---|
| Database | PostgreSQL (the schema source is an extract of a MySQL database); code without specific SQL | Production target, tested in CI |
| ORM | SeaORM 2.0 (`~2.0.4`), `sea-orm-migration` | User's choice; same version as the axum example |
| TLS runtime | rustls | No dependency on OpenSSL |
| Server structure | `api` / `entity` / `migration` workspace | Mirrors the SeaORM example |
| Albums | `parent_id` + `position` | Simpler than the nested set |
| Authentication | Database sessions + HttpOnly cookie for the admin; hashed API tokens; argon2id | Only argon2id hashes are accepted |
| Images | `image` + `fast_image_resize` + EXIF reader, behind an `ImageProcessor` trait | Replaceable by libvips if needed |
| API contract | OpenAPI (utoipa with the axum flag) → TypeScript types (`openapi-typescript`) | A single contract for server and admin |
| Public site | MiniJinja | The SeaORM example uses Tera; the user chose MiniJinja for the front office |
| Front-office themes | Theme = self-contained folder on disk, default theme included (not embedded), zip installation, marketplace later; manifest + MiniJinja templates + assets, inheritance and own settings | See "Theme principles" below |
| Admin | SolidJS + `@solidjs/router` + TanStack Query | User's choice |
| Public URLs | Simple URLs (`/photos/{slug}`, `/albums/{slug}`, `/essays/{slug}`, `/{page}`), without a trailing "/"; 301 after a slug change and manual redirects | Search ranking kept; see `docs/URLS.md` |
| Language | English everywhere (code, comments, docs, interfaces) since 20/11/2026; sample data stays in French | Fewer tokens; see `docs/HISTORY.md`, "Everything in English" |

## Theme principles (modular front office)

The public site is never hard-coded: it is rendered by an interchangeable **theme**. The core provides the data and
the helper functions; the theme only decides the presentation.

### Structure of a theme
```
themes/<name>/
├── theme.toml            manifest: name, version, author, api_version, parent (optional), handled pages
├── settings.schema.json  settings editable from the admin (colors, fonts, grid, logo…)
├── templates/
│   ├── base.html         base template (head, header, footer)
│   ├── home.html  albums.html  album.html  photo.html
│   ├── essays.html  essay.html  page.html  tag.html  category.html  search.html  404.html
│   └── partials/         reusable fragments (photo grid, pagination, navigation…)
└── assets/               CSS, JS, fonts, images of the theme (served under /themes/<name>/assets/)
```

### Rules
1. **Versioned data contract**: each page type receives a documented and stable context (`site`, `album`, `photos`,
   `photo`, `essay`, `pagination`, theme `settings`…). The manifest declares `api_version`; the core rejects (with a clear message)
   a theme whose version is incompatible.
2. **Functions and filters provided by the core** (registered in MiniJinja): `image_url(photo, preset)`, `srcset(photo)`,
   `url_for("album", slug=…)`, date formatting, `markdown`, etc. The theme never writes an image URL by hand.
3. **Layered resolution**: a file is looked up in the active theme, then in its **parent theme** (`parent = "…"`),
   then in the core's default theme. A child theme therefore only overrides what it changes.
4. **Per-theme settings**: the JSON schema describes the fields; the admin generates the form; values are stored in the database
   (JSON) and injected into the context under `settings`.
5. **One active theme at a time**, chosen in the admin (`site.theme` key); preview of an inactive theme possible.
6. **Security**: MiniJinja has no file access nor code execution; template and asset paths are validated
   (no `..`); only an administrator can install or activate a theme.
7. **Performance**: in production, templates compiled once and pages cached (invalidated on publication);
   in development, hot reload of templates.
8. **Default theme on disk**: `themes/default/` ships with the project like the other themes (nothing is embedded
   in the binary). It is the safety net if the active theme is broken or deleted. At startup, the server checks it is
   present and refuses to start with an explicit message if it is missing. The themes folder is set by `THEMES_DIR`
   (default `./themes`).
9. **Installation from a zip file**: the admin uploads a `.zip` that is validated (manifest present and valid, compatible
   `api_version`, *zip slip* protection, no symbolic links, size and file count limits),
   extracted into a temporary folder, checked, described to the admin, then moved atomically into **`THEMES_DIR`** (one themes
   folder and Docker volume, apart from `STORAGE_DIR`, decided 03/12/2026; the bundled themes are copied into it at startup from
   `BUNDLED_THEMES_DIR`). `default` and the bundled themes cannot be overwritten nor deleted from the administration. Scripts allowed with a warning,
   SVG assets served sandboxed. Reserved to administrators. Details: `docs/THEMES.md`, "Installing a theme".

### Planned evolution
Once the project works: **theme marketplace** (download and update from the admin, package
signing). Out of scope: conversion of Koken themes (`<koken:…>`), incompatible by nature.

## Phases

- [x] **0. Audit and scoping**: this folder.
- [x] **1. Foundations**: Cargo workspace, axum server (config, logs, JSON errors, `/api/health`, graceful shutdown), tests, CI,
      minimal SolidJS backoffice with proxy, development PostgreSQL.
- [x] **2. Data model**: 6 SeaORM migrations (17 tables, see `DATA_MODEL.md`), entities with typed enums,
      sample data (`cargo run -- seed`), 8 tests (SQLite); migrations also validated on PostgreSQL 17 (up, down, up).
- [x] **3. Authentication**: `sessions` + `api_tokens` migration, argon2id, verification of old hashes
      (bcrypt, phpass) with re-hashing at login (removed 26/11/2026), HttpOnly session cookie, API tokens (read / write),
      CSRF protection through an `Origin` check, `Auth` extractor, `create-admin` and `set-password` commands,
      19 dedicated tests; full journey validated with the real server on PostgreSQL.
- [x] **4. API**: albums (tree, manual order, covers), photos (metadata), texts, tags, categories, settings;
      shared pagination, sorting and filters; centralized visibility rules; OpenAPI (utoipa) served on `/api/openapi.json`,
      versioned in `docs/openapi.json` and converted to TypeScript types for the backoffice; 52 tests.
- [x] **5. Media pipeline**: multipart upload (JPEG, PNG, TIFF, GIF, WebP, RAW through the embedded preview), originals kept
      as is, EXIF/IPTC reading, on-demand JPEG/WebP derivatives with cache, ICC → sRGB conversion, EXIF orientation,
      focal point crop, `@2x`, downloads subject to `max_download`, `Storage` and `ImageProcessor` traits;
      95 tests, including 15 media integration tests.
- [x] **6. Public site and themes**:
  - [x] 6a. Engine: theme loader, layered resolution (theme → parent → default), manifest, versioned data contract
        (`docs/THEMES.md`), startup refused if `default` is broken, fallback to `default`.
  - [x] 6b. MiniJinja functions and filters (`image_url`, `srcset`, `url_for`, `asset`, `markdown`, `excerpt`, `date`), hot reload.
  - [x] 6c. Default theme on disk: home, photos, photo (EXIF, album context), albums, essays, pages, tags, categories, 404.
        Remaining: search.
  - [x] 6d. Theme administration API: `GET /api/themes`, `GET /api/themes/{name}`, `PUT|DELETE /api/themes/{name}/settings`,
        `POST /api/themes/{name}/activate` (full check before activation). The backoffice form remained (phase 7).
  - [x] 6e. SEO: canonical tags, `sitemap.xml`, `robots.txt`, Atom feeds, URL scheme, 301 redirects, **page cache**
        (`docs/URLS.md`). Remaining: search (`hreflang`: done with i18n lot 2).
  - [x] 6f. Theme installation from a zip, MVP (03/12/2026): upload → report → confirm, update, removal; then preview (owner only)
        and rollback to the replaced version, download as a zip. Remaining: child-theme starter, CLI installation; marketplace even later.
- [x] **Streaming of large files**: originals and derivatives sent **as a stream** (64 KiB blocks, constant memory),
      `Range` / `If-Range` / `ETag` / `HEAD` (resumed downloads); uploads received as a stream to disk, temporary file deleted even if
      the client aborts, early rejection based on `Content-Length`, capped text fields, cleanup of stale temporary files.
      **Measured** (60 MB TIFF, 20 MP, real PostgreSQL, development build): upload + thumbnails in 0.6 s; server memory
      **constant (34 MB)** during a full download as during three concurrent ones; resume at 20 MB rebuilt identically;
      upload cut after 1 s: the temporary file disappears and no photo is created.
- [x] **Administration login page** (`/admin/login`): server HTML form, **no SPA nor JavaScript**; CSRF, login
      throttling, validated `next`, strict headers (`docs/ADMIN.md`).
- [~] **7. Administration** (`docs/BACKOFFICE.md`): SolidJS + Tailwind + Kobalte + lucide, in the spirit of Koken's administration.
  - [x] Base: served under `/admin` behind the session (strict CSP), shell, components, typed client, tests, check in a real browser.
  - [x] **Library**: filters, date archive, collection tree, grid/list, mouse and keyboard selection, sorting, search (text, tag),
        inspector (single and batch), import with progress, creation of albums and sets, albums ↔ photos, deletion.
  - [x] **Drag and drop** (photos of an album, photos to an album, albums in the tree) and **import by dropping files** on the grid or on an album.
  - [x] **Settings** (`docs/SETTINGS.md`) · [x] **Site**: site publication, SEO, themes (checked activation, generated settings) and redirects.
  - [x] **Trash** (list, restore, permanent deletion and emptying API; screen; drag and drop to and from the trash).
  - [x] **Texts**: visual block editor, rendered with the active theme, draft / publication (see `docs/TEXTS.md`).
        · [x] categories (02/12/2026) · [x] small screens (03/12/2026) · [x] keyboard alternative to reorder (02/12/2026)
        · [x] tags screen: usage, rename, merge, delete, photos of a tag (02/12/2026).
- [~] **i18n** (`docs/I18N.md`): multilingual content, Fluent, ICU.
  - [x] Lot 1: data model (texts per language, photo/album translations), `site.language` / `site.languages`, administration API.
  - [x] Lot 2: public URLs per language (prefix removed before routing), translated content, `hreflang`, switcher, multilingual sitemap and feeds.
  - [x] SEO per language (`site.seo`, Site → SEO, `og:locale`). · [x] Lot 3: Fluent catalogs in themes, `t()`, ICU dates (`format_date`), language names.
  - [x] Administration pages in several languages (`?lng=`, `kura_lang` cookie, `Accept-Language`). · [x] `settings.schema.json` labels per language (03/12/2026).
  - [x] (01/12/2026) Default theme in every enabled language: glossary (`docs/GLOSSARY.md`), 23 new catalogs, right-to-left layout
        (ar, he), French EXIF and lightbox labels fixed, `photo-previous` / `photo-next` apart from the pagination, letter spacing and label
        size for Arabic, Hebrew and CJK. Native review: through user reports.
  - [ ] Lot 4: backoffice (by the user). · [x] **SolidJS 2 migration** (22/11/2026): merged into `main` (Kobalte 2.0.0); Solid Query 6
        is still a release candidate (see `docs/BACKOFFICE.md`, "SolidJS 2").
        · [x] **Code quality** (22/11/2026, `solid-2`): ESLint (typed, Solid, project rules) and Prettier, blocking in CI; data access
        through feature `queries.ts`; large screens split into hooks; no cross-feature import. Fixed on the way: canvas one change behind
        (Solid 2 staged writes), password-change message never shown, import into a set offered, upload login redirect losing the query.
  - [x] Full view of a photo (double click), then (23/11/2026) Koken's single photo view in place of the grid: in the URL (`?photo=`),
        Prev/Next in the footer, zoom 100% on the original (`PhotoDto.original_url`) with panning, focal point editing
        · [x] (23/11/2026) translations of photos and albums in the inspector (language tabs), loading state of every admin image
        (`LoadingImage`), pre-commit hook (husky + lint-staged: ESLint, Prettier, rustfmt on staged files)
        · [x] (23/11/2026) **site icon** (favicon): uploaded in Site → Site publication, every size made by the server (ICO + PNG 32/180/192/512),
        `<link>` tags on every public page whatever the theme, bundled kura icon as the default theme's (`docs/THEMES.md`, "Site icon") · [x] reorder an album from any sort (switches to manual) · [x] Site → Code and resources
        (`site.code`: analytics, fonts, scripts; 22/11/2026, on the `solid-2` branch).
- [-] **8. Import from Koken: dropped** (26/11/2026). kura-cms starts from a clean installation; an export script and an
      import tool were written then removed the same day (decision of the project owner). Koken compatibility removed
      with it: old password formats (bcrypt, phpass: only argon2id now), Koken URL rules (`redirects::legacy`), the Koken
      audit and reference schema (`docs/AUDIT.md`, `docs/reference/`, `scripts/fetch-reference.sh`).
- [~] **9. Hardening**: rate limits, backups, production Docker, documentation.
  - [x] Server review of 21/11/2026 (`docs/HISTORY.md`, "Server security review"). · [x] timeouts and accept loop · [x] dependency audit (cargo-deny, npm)
        · [x] theme rendering budget · [x] HSTS, optional, with native HTTPS for servers without a proxy (03/12/2026, `docs/DEPLOY.md`)
        · [x] backups: left to the administrator (decided 25/11/2026), documented in `Documentation/06-operations.md`.

## Recommended next step
See "Open" in the status above; public search is on hold (proposal below).

## Public search (proposal of 02/12/2026, on hold)
Not started: kept here so that the analysis is not lost. To confirm with the project owner before starting.
- **For visitors**: `/search?q=` (and `/{lang}/search`), a plain GET form in the header of the default theme (no JavaScript). Results
  grouped: photos (grid, paginated), albums and sets (cards), essays and pages (list); titles in the page language; case and accents
  ignored; every word must match; empty states for no result and a too short query.
- **What is searched**: photos (title, caption, tags, categories, translations), albums (title, summary, description, tags, categories,
  translations), texts (title, excerpt, plain text of the published version, in the page language only). Only what a visitor may see:
  `visibility.rs` conditions, never `Viewer::Authenticated`.
- **How (portable, SQLite and PostgreSQL)**: a normalized `search_text` column on photos, albums and texts (every searchable field and
  language, lower case, accents folded with the `slug.rs` folding), rewritten on every write of the item, its translations, tags or
  categories; a migration fills it. Query: the same normalization, one `LIKE '%word%'` per word (AND). Ranking: title matches first,
  then the most recent. Avoided: per-database full-text search (two code paths, different results) and a search engine library (heavy,
  an index to keep in sync). Limits: no stemming nor typo tolerance (can come later without changing the page).
- **Protections**: never in the page cache (`site/cache.rs` keys only `page` and `album`: a cached search would answer every query
  the same), `noindex` and not in the sitemap; 2 to 100 characters, at most 5 words, the usual pagination.
- **Themes**: a `search.html` template (`query`, `photos`, `albums`, `texts`, `pagination`, `total`), `url_for("search")` in `urls.rs`;
  a theme without it falls back to `default` (layered resolution); additive, so `API_VERSION` does not change. New Fluent keys in all
  25 catalogs (native review through user reports).
- **Open questions**: match any language (more forgiving; results still shown in the page language) or the page language only;
  switch the administration search to the same column (it would become accent-insensitive).

## Phase 6 decisions to know
- **The public site is always anonymous**: no public page varies with the cookie (simple cache and SEO).
- **One photo = one canonical URL** (`/photos/{slug}`); the album context is in the path (`/albums/{album}/photos/{slug}`, since
  27/11/2026; before: `?album=`, now redirected) and does not change the canonical.
- **Tags `noindex,follow`** and absent from the sitemap (low-value archives); categories indexable.
- **Empty or out-of-range index pages** (`?page=99`): real 404, no indexable empty page.
- **HTML escaping**: custom formatter without escaping `/` (MiniJinja's produces `&#x2f;`).
- **Markdown**: raw HTML removed and `javascript:` links neutralized (texts cannot inject a script).
- **Public URL**: `PUBLIC_URL` (recommended); otherwise derived from `Host` / `X-Forwarded-*` (validated values).
- **Sitemap**: photos (with `image:image`), albums, essays, pages; limited to 50,000 URLs (a sitemap index will be needed beyond).
- Photos **without a slug**: absent from the public site (they have no URL).

## Phase 6 decisions (continued): streaming, cache, administration
- **Files served as a stream**: never loaded in memory. Single-range `Range` (`a-b`, `a-`, `-n`); multiple or invalid ranges ignored
  (full file, as the RFC allows); range outside the file → 416; `If-Range` with a strong ETag. A range does not bypass `max_download`.
- **Upload**: `MAX_UPLOAD_MB`; immediate rejection if the announced `Content-Length` exceeds the limit (+ 1 MB margin); text fields limited to 64 KB
  (the default body limit is disabled on this route); `TmpFile` deletes the temporary file on drop; sweep of
  temporary files older than one hour at startup, then every 15 minutes.
- **Page cache**: in memory (`moka`), full response replayed without touching the database. Emptied entirely after every successful
  API write (except login, tokens, account). `PAGE_CACHE_TTL_SECS` (300; 0 disables) also bounds the delay of a **scheduled publication**;
  `PAGE_CACHE_MAX_MB` (16; 64 before 11/12/2026). Key: host + path + only `page`/`album`. Never: `/api`, `/media`, `/themes`, `/admin`, redirects,
  responses with a cookie. Disabled with `THEME_RELOAD`. Diagnostic header `X-Cache`. Entries are kept **compressed** (brotli
  and gzip, 08/12/2026); everything else is compressed on the fly (`api/src/compression.rs`), so a proxy no longer needs to.
  **Known limit**: a change on disk (theme files) or in the database outside the API does not invalidate the cache before expiry;
  restart the server or wait for the lifetime.
- **Themes (API)**: the list only reads manifests (a broken theme is listed with its reason); **activation** compiles every template
  before changing `site.theme`. `PUT …/settings` replaces all stored values and rejects everything invalid, at once (translations of
  the translatable texts: `docs/I18N.md`, "Theme settings").
- **Login throttling**: 5 failures per account and 20 per IP over 15 minutes, counters shared by the API and the administration
  page, in memory. **Behind a reverse proxy, `TRUST_PROXY=true` is essential** (otherwise every request seems to come
  from the proxy and 20 failures lock everyone out); only enable it if the proxy is trusted and overwrites `X-Forwarded-For`.

## Phase 7 decisions to know
- **The application is served by the Rust server** (`ADMIN_DIR`), under `/admin`, behind the session; login stays a server form without JavaScript.
- **API additions for the library**: `GET /api/photos/archive` (per year/month, aggregated in Rust: independent of the DBMS), filters `published_after/before` and
  `uploaded_after`, `GET /api/albums?featured=`, `POST /api/albums/{id}/photos` (append without duplicates) and `DELETE /api/albums/{id}/photos/{photo_id}`.
- **Sort by capture date**: without a date, the upload date (same rule as the grid caption and the public site); otherwise PostgreSQL
  puts photos without EXIF first in descending order.
- **The OpenAPI contract is checked**: "no orphan reference" test (a schema only used in a parameter was not declared: the type generator
  failed). Such schemas must be declared in `ApiDoc` (`components(schemas(…))`).
- **Defects found only in a real browser** (all fixed, with tests): Firefox sends `Origin: null` under `Referrer-Policy: no-referrer` (login rejected);
  router paths with the `/admin` prefix; `<select>` value applied before its options; `<option>` node shared by three menus.
- **Deletion**: soft (`deleted_at`); the trash allows restoring or deleting permanently (see `docs/BACKOFFICE.md`).
- "Latest import" = photos uploaded in the 30 minutes before the latest upload (approximation: there is no notion of an import batch).

## Phase 7 decisions (continued): drag and drop
- **Server-side "move" operations** (`POST /api/albums/{id}/photos/move`, `POST /api/albums/{id}/move`) rather than sending the full order back: lists are
  paginated (100 per page). Ordering logic in a pure function (`reorder`), contiguous renumbering in a transaction; an album can only be put into a **set**,
  never into itself nor a descendant.
- **Internal drag based on pointer events**, no native HTML drag and drop (testable with real mice, controlled preview and indicators). Desktop
  files: native events, with a global safeguard (without it, a file dropped next to a zone would be opened by the browser and the application left).
- **A single upload queue** for the import dialog, the grid and the albums of the column; new photos are **private** (like the API).
- **Auto-scroll** with a delay (350 ms): without it, aiming at a row near the edge scrolled the list under the pointer (found in a real browser).
- Limits: no drag and drop by touch; the keyboard alternative came on 02/12/2026 (Alt + arrows, Edit menu, a collection's Place); dropped
  folders rejected (message); putting an album into a non-public set makes it invisible to the public (that is the ancestor visibility rule, not shown in the interface).

## Phase 7 decisions (continued): collections and settings
- **Settings reduced to the essentials** (`docs/SETTINGS.md`); import defaults are **read by the server** on every import (not only offered by the interface); everything is
  **private by default**; an invalid setting in the database falls back to the default.
- **Collection cards**: dedicated endpoint (`/albums/cards`) rather than N requests per card; cover inherited from a set's first child.
- **Defect found in a real browser**: TanStack queries whose function read an accessor late (see `docs/BACKOFFICE.md`, Conventions). Others: publication date saved
  only on blur (now on validation); import by drop that forced "private" (now the setting).
- Out of scope for now: quick collection, time zone ("Texts" and "Site" were done afterwards).

## Renaming to kura-cms
The project is called **kura-cms** (folder, `kura-cms-server` crates, `kura-cms-backoffice` package). Visible changes: `kura_cms_session` and `kura_cms_csrf` cookies (open sessions
are therefore closed once), `kura_cms` database and `kura` user in `docker-compose.yml` and `.env.example`, local storage key `kura-cms.library.ui`. Nothing else to migrate.

## Phase 7 decisions (Site)
- A **theme's settings** are saved **as a difference** with its defaults; the interface validates before sending (mirror of `SettingsSchema::validate`), the server stays the authority.
- Theme installation from an archive: done (6f MVP, 03/12/2026), `docs/THEMES.md`, "Installing a theme".

## Phase 5 decisions to know
- **Libraries**: `image` (decoding), `fast_image_resize` (Lanczos3), `moxcms` (ICC → sRGB), `jpeg-encoder` (progressive
  JPEG), `webp` (libwebp, lossy), `kamadak-exif`. The `ImageProcessor` trait allows switching to libvips.
- **RAW**: the largest **embedded JPEG preview** of the file is used; there is no development of the sensor data
  (camera rendering). Only tested on a synthetic container: to validate with real files.
- **Truncated files**: decoders accept a cut JPEG and fill with grey; any JPEG whose end marker is missing is
  rejected (422).
- **Default visibility of an upload**: `private`. The original is never modified; derivatives have neither EXIF nor GPS.
- **Presets** (like Koken): `tiny` 60, `small` 100, `medium` 480, `medium_large` 800, `large` 1024, `xlarge` 1600,
  `huge` 2048 px, image fitted in the box, **never upscaled**. Suffixes: `-crop` (square on the focal point), `@2x`.
  `small.jpg`, `medium.jpg`, `medium.webp` and `medium_large.webp` are prepared at upload (one decoding), the others on demand,
  cut from the photo's 2048 px **master** (`master.jpg`, made at upload; since 02/12/2026) rather than from the original.
- **Focal point**: JSON `{"x":50,"y":50}` in percentages (Koken format); changing it empties the cache and changes `v`.
- **Settings** (`settings` table): `image.jpeg_quality` (default 85), `image.webp_quality` (default 80).
- **Download**: `/media/{id}/original` and `?download=true` follow `max_download` for an anonymous visitor; a logged-in user
  can always download. `max_download = original` allows everything, `none` forbids everything.
- **HTTP cache**: public photo → `public, max-age=3600`, or `immutable` (1 year) if the URL carries `?v=`; otherwise
  `private, no-cache`. `ETag` and `304` supported.
- **Limits**: `MAX_UPLOAD_MB` (256), `MAX_IMAGE_MEGAPIXELS` (200), `MEDIA_CONCURRENCY` (number of cores).
- **Performance** (1 core, 24 MP JPEG): ≈ 0.2 to 0.5 s per derivative in development, cache at 0.01 s. Out of scope
  for now: AVIF, sharpening, RAW development, video/audio, object storage.
- `/media/...` is outside `/api` and therefore outside the OpenAPI contract (binary responses).

## Phase 4 decisions to know
- **Visibility**: an anonymous visitor only sees *public* content, not deleted and already published (`published_at` missing or
  past). *Unlisted* and *private* content is invisible to them, **even by id** (404). Unlisted therefore only differs
  from private by its label, as long as no share-link mechanism exists.
- A photo's visibility only depends on itself; an album's also depends on its **ancestors** (a public album
  inside a private album stays hidden).
- An API token with the `read` scope also reads non-public content; only writes require the `write` scope.
- Deletion: soft for photos and albums (`deleted_at`), permanent for texts, tags and categories. The trash API
  (added in phase 7): `/api/trash` lists, restores, deletes permanently (files included) and empties.
- **Trash**: defect found in a real browser: after a deletion, the inspector re-read the detail of the deleted photo (404); that detail is no longer re-read.
  The trash scenario uses Playwright/Chromium (Firefox could not be installed in that session's environment); the five Firefox scenarios were not replayed after this change.
- Settings: only the `site.*` keys are public.

## CI / Docker
- [x] GitHub CI (fmt, clippy, tests on SQLite and PostgreSQL, minimum Rust version, API types, admin build), amd64 + arm64 image, GHCR + Docker Hub
      publication, weekly audit, Dependabot: see `docs/DEPLOY.md`.
- [x] Smoke scenario in CI (02/12/2026). · [x] every E2E scenario self-contained and in CI (`e2e`, 03/12/2026) · [x] amd64 image (multi-arch, 04/12/2026).
