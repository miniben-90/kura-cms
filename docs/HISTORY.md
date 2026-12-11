# History

Dated log of the work, **newest first**: what was done, why, and how it was checked. The current status and the decisions
are in `docs/ROADMAP.md`; add a section here at the end of each piece of work.

## Memory kept while idle: the page cache (11/12/2026)
- Reported: memory still growing after 3 days with no real traffic. Analysis of the whole server: the login throttle (capped at
  50,000), the theme cache (one entry per theme), the background tasks (temporary-file sweep), the connections (permit dropped
  with the connection, hyper timeouts) hold nothing that grows. Measured on the Docker image (`anon` of the cgroup):
  - Docker's health check (a `curl` process every 30 s) and plain requests: 8,640 + 8,640 requests, **0 byte** of growth;
    the kernel memory of the processes came back.
  - **Bot traffic** (20,000 random paths, 3,000 `/?page=N`, `/photos?page=N`), three identical waves: 45 → 53 → 74 MB, still
    74 MB after the pages' lifetime. The same with the page cache disabled: flat at 12.5 MB. Causes: the cache fills up to its
    limit (`/?page=2999` answers the home page with 200, and `page` is part of the key: one entry per invented number); moka
    only drops expired entries when it is used; glibc keeps the freed memory (trimmed only after image jobs).
- Fix: every minute, `PageCache::sweep` (`run_pending_tasks` on both caches) then `release_free_memory` (`malloc_trim`);
  `ENTRY_OVERHEAD` 1 KB per entry instead of 256 bytes (the real cost was about twice the counted weight); `PAGE_CACHE_MAX_MB`
  default 16 instead of 64 (pages are compressed since 08/12).
- Measured after the fix, same three waves: 33 → 35 → 41 MB at the peaks, 28 MB after 6 minutes idle (start: 12 MB). A trim
  only when expired entries were dropped gave 32 → 43 → 61 MB, then 23 MB idle.
- Not done: `?page=N` on a page without pagination still makes a separate entry (bounded by the size limit now); possible
  follow-up: identical bodies shared, or such pages answered 404.
- Checked: new test `the_sweep_drops_expired_entries_while_idle`; fmt, clippy, all server tests; the measurements above.

## Compression; theme files streamed (08/12/2026)
- **Compression** (`api/src/compression.rs`), so far left to the reverse proxy (none with native HTTPS: pages went out uncompressed):
  - Page cache: a page of 1 KB or more is kept **compressed only**, brotli 6 and gzip 6, on a blocking thread before the miss is
    answered (the next request is still a hit); replayed in the client's preferred encoding (`Accept-Encoding` with `q` weights),
    `Vary: Accept-Encoding`, weak ETag when compressed; identity = gzip copy decompressed. The cache's weight counts the
    compressed bytes. Levels measured on a 42 KB gallery page: brotli 9 + gzip 9 took 12 ms for the same sizes as 6 + 6 (2.7 ms).
  - Everything else: tower-http `CompressionLayer` (features `compression-br`, `compression-gzip`), level 4; never images
    (except SVG), fonts, zip/gzip, `application/octet-stream` (RAW originals), ranges, nor an already encoded response.
  - `weak_etag_when_encoded`: compressed responses get `W/` ETags; comparisons already ignored `W/`.
  - New crates: `brotli` 9 (BSD-3-Clause AND MIT; also used by tower-http's codec) and `flate2` (already in the tree).
- **Theme files** (`site/assets.rs`): served by `routes/media.rs::serve_file` (streamed, `ETag` → `304`, ranges) instead of being
  read in memory without ETag; SVG still sandboxed.
- Docs: reverse-proxy guide (no compression needed in the proxy, blocks removed, a `curl` check; a broken `-w '%{http_code}\n'`
  fixed), configuration (`PAGE_CACHE_MAX_MB`), ROADMAP, `server/CLAUDE.md`.
- Your uncommitted bump of `rustls` to 0.23.48 deprecates `rustls::crypto::ring::default_provider` (no post-quantum key exchange;
  rustls points to aws-lc-rs): `#[allow(deprecated)]` with a note in `tls.rs` and `tests/tls.rs`, so clippy `-D warnings` passes.
  Moving to aws-lc-rs is left open (C build, licenses).
- Checked: new tests `cached_pages_are_served_compressed` (br/gzip/identity same page, `Vary`, weak and strong ETags, `304` across
  encodings), `other_responses_are_compressed_on_the_fly` (API, theme CSS with `304`, WOFF2 not compressed), unit tests of the
  negotiation, the round trip and the weak ETags; fmt, clippy, all server tests, E2E.

## Docker: cargo cache locked between stages (05/12/2026)
- GitHub's image build failed at random: `failed to unpack package tower v0.5.3` (`.cargo-ok`: File exists) in `licenses`,
  `Cargo.toml` missing in `server`. Both stages mount the same cargo registry cache and BuildKit runs them in parallel; cache
  mounts are `sharing=shared` by default, so on a cold cache both unpacked the same crate at once.
- Fix: `sharing=locked` on the registry and git cache mounts of both stages: one waits for the other (no time lost, the final
  stage needs both).
- Checked: a build with a new, empty BuildKit builder (`docker buildx create`, the runners' cold cache): `licenses` waits for
  `cargo build`, then succeeds; the image builds.

## Memory after image jobs (05/12/2026)
- Reported: an idle production container at 468 MB (`anon` 420 MB: the process's own memory, not disk cache). Cause: glibc's
  allocator keeps the memory freed by image jobs (a decoded 24 MP photo is ~100 MB, plus resizing buffers) in up to 8 arenas
  per core, and never returns most of it.
- Fix (`api/src/media/memory.rs`): `ImageJob` guard in `NativeProcessor::render` and `Media::blocking` counts running jobs; the
  last one to end calls `malloc_trim(0)`; `limit_arenas()` at the top of `api::start()` sets `M_ARENA_MAX` to 2 (`mallopt`), unless
  `MALLOC_ARENA_MAX` is set. glibc only (`cfg(target_env = "gnu")`); nothing elsewhere.
- Measured (Docker, 4 CPUs, 3.9 GB limit, 40 uploads of 24 MP JPEGs, 4 at a time, then their 560 derivatives; `anon` of the cgroup):

  | Variant | Peak | Idle after | Time |
  | --- | --- | --- | --- |
  | Before | 405–451 MB | 251–313 MB | 21.0 s |
  | `MALLOC_ARENA_MAX=2` only | 340 MB | 123 MB | |
  | mimalloc (v3) instead of glibc | 675 MB | 400 MB (after 60 s) | |
  | `malloc_trim` only | 445 MB | 257 MB | |
  | `malloc_trim` + 2 arenas (kept) | 332–377 MB | 12–36 MB | 19.8 s |

  mimalloc was rejected: the image jobs run on short-lived blocking threads whose freed memory it kept.
- Checked: fmt, clippy (Windows and Linux), server tests (new `trimming_after_the_last_job_is_harmless`), Docker build and the
  measurements above. Docs: requirements, configuration (`MALLOC_ARENA_MAX`), troubleshooting.

## Docker image for amd64 too (04/12/2026)
- The published image was linux/arm64 only (amd64 users had to build it). `release.yml`: the `image` job is now a matrix, one
  native runner per architecture (`ubuntu-24.04`, `ubuntu-24.04-arm`; no QEMU, the Rust build stays fast), each pushing its image
  by digest to GHCR and Docker Hub; a new `manifest` job joins the two digests into the tags (`X.Y.Z`, `X.Y`, `latest`, `edge`)
  with `docker buildx imagetools create`, one registry at a time; the GitHub release waits for it. Image names lowercased (GHCR
  refuses capitals). `ci.yml`: the `docker` job (pull requests) builds both architectures too, with the same cache scopes.
- New pinned actions: `actions/upload-artifact` v7.0.2, `actions/download-artifact` v8.0.2 (their inputs checked).
- Docs: DEPLOY, ROADMAP (amd64 done), CLAUDE.md, the admin guide (`Documentation/01`, `02`, `06`, `README`: no more "build it
  yourself on amd64"; that section stays for other architectures).
- Checked: both workflows parse; the manifest script dry-run with fake digests. **Not run**: the workflows themselves (they need
  GitHub's runners and the registry secrets), and the `jq` filter (no jq locally): check the first `edge` run on `main`.

## Docker: corepack installed in the administration stage (04/12/2026)
- The release build failed on GitHub at `RUN corepack enable` (`corepack: not found`): Node 25+ no longer bundles corepack,
  and the stage uses `node:26-bookworm-slim`. The stage now runs `npm install --global corepack@0.36.0` first (pinned, MIT).
- Checked: local `docker build` of the whole image (admin stage, `yarn install --immutable`, backoffice build, licenses stage,
  final image with `/app/admin` and `/app/licenses/third-party`). Not checked: the arm64 build on GitHub.

## API types from a YAML contract, `openapi-typesafe` (04/12/2026)
- The user replaced `openapi-typescript` by `openapi-typesafe` (`gen:api` reads `docs/openapi.yaml`), with TypeScript 6 and
  `@testing-library/dom`. `docs/openapi.yaml` is now versioned next to `docs/openapi.json` (still served at `/api/openapi.json`
  and linked from Settings → System): the `committed_openapi_file_is_up_to_date` test writes both with `UPDATE_OPENAPI=1` (bytes:
  UTF-8 and LF on every platform) and checks both (the YAML as text, CRLF ignored), so CI's `server` job fails on a stale YAML
  (checked by editing it) and the `backoffice` job still regenerates the types from it and diffs them.
- `openapi-typesafe` is MIT, a month old, one maintainer, release candidate (1.0.0-rc.16): a development tool only, but it runs in CI.
- Checked: the committed YAML equals the server's output; the types regenerate identical but for the header; fmt, clippy, lint,
  format, Vitest 236, typecheck and build with TypeScript 6.

## GitHub Actions updated to their latest versions (04/12/2026)
- Every action pinned to the commit of its latest release (resolved with `git ls-remote --tags`): `actions/checkout` v4.4.0 →
  v7.0.1, `actions/setup-node` v4.4.0 → v7.2.0, `actions/setup-python` v5.6.0 → v7.1.0, `docker/build-push-action` v6.19.2 →
  v7.4.0, `docker/login-action` v3.7.0 → v4.8.0, `docker/metadata-action` v5.10.0 → v6.2.0, `docker/setup-buildx-action` v3.12.0
  → v4.4.1, `taiki-e/install-action` v2.90.11 → v2.90.13. Already current: `Swatinem/rust-cache` v2.9.3, `dtolnay/rust-toolchain`
  (`master` head unchanged).
- Checked against each new version's `action.yml` (every input we pass still exists; all run on Node 24) and its breaking changes:
  none applies (no `registry-url` / `always-auth` for setup-node, yarn caching already explicit, no `pull_request_target`, no
  `DOCKER_BUILD_*` variables). The workflows parse; **not run yet**: the next push runs CI, the next `v*` tag the release.

## Administration guide; theme download (03/12/2026)
- **Guide** `Documentation/08-administration.md` (linked from `Documentation/README.md`): day-to-day use for the site's owner, not
  developers: logging in, the sections, visibility / publication date / albums and sets, the Library (import, selection, inspector,
  search, menus, photo view, collections, covers, featured, categories, tags, trash), Texts, Site, Themes (install with the script
  warning, preview, restore, download, remove), Settings, languages, phones and tablets, keyboard shortcuts. Labels taken from the
  interface's code; behaviour checked against the server where in doubt.
- **Defect found while writing it**: Settings → Import said an *unlisted* item is "visible through its address only"; it is not
  (404 to visitors, like private: `visibility.rs`, decision of phase 4). The text now says so. No data was exposed (the opposite:
  the promise was wrong), so no server test; the guide explains it.
- **Theme download**: `GET /api/themes/{name}/archive` (`install::export`), "Download" on every theme card. Tests:
  `an_exported_theme_installs_again` (only allowed files, hidden and foreign ones left out, re-staged as an update of itself,
  `default` exports), `a_theme_downloads_as_a_zip_that_installs_again` (headers, 404, 401), E2E `theme_install` 35 checks (the
  browser saves `sepia-1.1.0.zip` with its files).
- Checked: fmt, clippy, server tests, Vitest, lint, build, E2E (full suite).

## One themes folder: `THEMES_DIR` (03/12/2026)
- **Why**: the user wanted the themes kept apart from `STORAGE_DIR`, not a second themes folder; `INSTALLED_THEMES_DIR` (added
  with the installation MVP the same day) was a misunderstanding. Removed: installed themes now go into `THEMES_DIR`, next to
  `default` and `admin`; `THEME_INSTALL=false` replaces an empty `INSTALLED_THEMES_DIR` to disable installation.
- **Bundled themes**: `BUNDLED_THEMES_DIR` (Docker image: `/app/themes`; `THEMES_DIR=/themes`, the volume) is copied into
  `THEMES_DIR` at every start (`theme::install::sync_bundled`), so a new image still updates `default` in an existing volume. Its
  themes, and `default`, are `system`: never replaced nor removed from the administration; any other theme of `THEMES_DIR` is
  `installed`. An upload being checked is looked up before `THEMES_DIR`, except for system names.
- Docker: `VOLUME /data /themes`, compose volume `themes:/themes`. Source installs: `THEMES_DIR=/var/lib/kura-cms-themes`,
  `BUNDLED_THEMES_DIR=/opt/kura-cms/themes`. Development: installed themes land in `server/themes/`, ignored by git and by
  `.dockerignore` (except `default` and `admin`). E2E servers use a `THEMES_DIR` of their work directory filled the same way. No
  release had the old variable: no migration.
- Checked: fmt, clippy, 388 server tests (new `bundled_themes_are_copied_into_the_themes_folder`; integration tests install into a
  temporary themes folder filled by `sync_bundled`), Vitest, build, E2E 14/14, the Docker image rebuilt and probed in a container
  (14/14: `default` and `admin` copied into the volume, owned by uid 10001, a theme installed there, `default` refreshed on
  restart while the installed theme stays, HTTPS health check).

## Theme preview and rollback; Docker image checked (03/12/2026)
- **Docker image**: it did not build since the "Add license" commit (`407429f`): the `RUN` of the licenses stage had literal `\n`
  instead of line continuations. Fixed, built (amd64, locally) and checked in a container (11/11, SQLite): health check over HTTP,
  `create-admin`, `/installed-themes` owned by uid 10001, a theme uploaded, installed and activated inside the container, still
  there after a restart; with `TLS_CERT` / `TLS_KEY` the health check passes through its HTTPS fallback. Still not checked: a real
  Let's Encrypt order (needs a public domain).
- **Preview** (`site/preview.rs`): `POST|DELETE /api/themes/{name}/preview` sets / clears a cookie; public pages use that theme only
  with a valid session too (`auth::has_session`), add a banner, and bypass the page cache (`private, no-store`). Security test:
  `a_theme_preview_is_shown_to_its_owner_only_and_never_cached` (with the page cache on); it fails when the cache bypass is removed
  (checked). Administration: "Preview" on the cards, status bar with "End the preview".
- **Rollback** (`theme/install.rs`): an update keeps the replaced version in `.previous/<name>/`; `POST /api/themes/{name}/rollback`
  checks it (refused if its parent was removed since, nothing moved) and swaps it, so it can be undone; removal deletes it.
  `ThemeInfo.previous_version`. Administration: "Previous version: vX · Restore" with a confirmation. Test
  `rollback_restores_the_replaced_version_and_can_be_undone`.
- Checked: fmt, clippy, 389 server tests, Vitest, build, the full E2E suite (14/14; `theme_install` now 34 checks, screenshots of
  the Themes page and of the banner on the public site looked at). Contract and types regenerated.

## Native HTTPS and HSTS (03/12/2026)
- Asked by the user: HSTS as an option, for someone running the server outside a container with its port exposed directly. Browsers
  ignore HSTS over plain HTTP, so the server now serves HTTPS itself; decided with the user: both certificate files and automatic
  Let's Encrypt.
- Server: `tls.rs` (certificate files reloaded on change; Let's Encrypt through `rustls-acme`, TLS-ALPN-01; redirect listener);
  `server.rs` (TLS handshake inside each connection's task, bounded by the header timeout, ALPN `http/1.1`, `Https` request marker);
  `routes::hsts` (only on HTTPS responses, also behind a trusted proxy); `config.rs` (`TLS_*`, `HTTP_REDIRECT_PORT`, `HSTS_*`,
  `COOKIE_SECURE` on by default with TLS, exclusive sources and domain names checked); `lib.rs` (both listeners stop together).
  New dependencies: `rustls`, `tokio-rustls`, `rustls-acme` (ring backend; `rcgen` for the tests); `cargo deny` ok; builds with 1.94.
- Checked: 4 unit tests (sources, reload, redirects), 5 integration tests (`tests/tls.rs`), and the real binary with a self-signed
  certificate (8/8: 200 over HTTPS, `http/1.1` when `h2` is offered, HSTS on HTTPS and not on the redirect, Secure cookies, 308 with
  the path kept, plain HTTP on the HTTPS port refused) and every misconfiguration refused at startup. **Not checked**: a real
  Let's Encrypt order (needs a public domain), and the Docker health check over HTTPS.
- Docs: Documentation 03 to 06 and README, `.env.example`, DEPLOY, ROADMAP.

## Theme installation from a zip (03/12/2026)
- Phase 6f, MVP. Decided with the user: installed themes in a folder of their own, `INSTALLED_THEMES_DIR` (a separate Docker
  volume, apart from the photos); JavaScript in themes allowed with a warning; SVG assets allowed; MVP first.
- Server: `theme/install.rs` (upload unpacked into `.staging/<token>/` with limits, safe paths and an allow list, full check of the
  theme and of the themes inheriting from it, report; install by renames; discard; removal; staging swept at startup and after an
  hour); `Themes` looks up `THEMES_DIR` first, then the installed folder (`ThemeOrigin`, `origin` in `ThemeInfo`), reserved names;
  routes `GET /api/themes/installation`, `POST /api/themes/uploads`, `POST|DELETE /api/themes/uploads/{token}…`, `DELETE /api/themes/{name}`
  (console session only); SVG assets served with `Content-Security-Policy: sandbox`. Dependency `zip` 9 (deflate only, MIT). Contract and types regenerated.
- Administration: "Install a theme…" and its report dialog (`ThemeInstall.tsx`), "Installed" badge and Remove on the cards (`removalBlock`).
- Docker: `INSTALLED_THEMES_DIR=/installed-themes`, `VOLUME /data /installed-themes`, `themes` volume in `docker-compose.prod.yml`.
- Checked: 7 unit tests (unsafe paths, symlinks, duplicates, allow list, root folder, limits), 3 integration tests
  (`tests/theme_install.rs`: upload → report → install → activate → update → remove; refused archives leave nothing; session
  required, installation disabled), Vitest (`removalBlock`, `formatBytes`), E2E `theme_install` (24 checks, Chromium) and the full
  E2E suite. Docs: THEMES ("Installing a theme"), ROADMAP, BACKOFFICE, DEPLOY, Documentation 01 to 04 and 06.
  The Docker image build itself was not run.
- E2E fix: the Firefox `settings` scenario failed once (the language `<select>` under the sticky save bar): `helpers.centre()`
  centres an element before WebDriver clicks it, used by `fill()`, that select and the languages checkbox.

## Site logo (03/12/2026)
- Asked by the user: a logo for the site title of the default theme. Decided with them: a choice in the theme settings (title, logo,
  or both), an optional variant for dark mode, raster formats only (PNG, JPEG, WebP: an SVG can carry scripts).
- Server: `site/logo.rs` (upload of `light` and `dark`, PNGs 64/128/192 px high never enlarged, versioned folders, settings `site.logo`
  and `site.logo_dark` refused by the settings API, public route `/site-logo/{variant}-{height}.png`, `site.logo` in the templates: a dark
  variant alone is ignored); `routes/site_logo.rs` (`GET /api/site/logo`, `POST|DELETE /api/site/logo/{variant}`, console session only);
  decoding with limits and the versioned folders moved from `icon.rs` to `site/upload.rs`, shared by both. Contract and types regenerated.
- Default theme: setting `header_brand` (Logo by default, asked by the user: an uploaded logo shows in the header and footer at once, the
  title while there is none; Logo and title; Title; labelled in its 24 catalogs), macro `ui.brand`: a
  `<picture>` whose dark source follows `prefers-color-scheme`, 40/56 px high in the header, 32 px in the footer, `sizes` from the aspect
  ratio; the title is the logo's `alt` when it stands alone.
- Backoffice: Site → Site publication, "Logo" (`SiteLogoField.tsx`), next to the icon.
- E2E helper `fill` centres a field before clicking it: the new row moved the copyright field to where WebDriver's own scrolling left it
  under the sticky save bar (Firefox `settings` scenario).
- Checked: unit tests (heights, refusals, settings, file names, versions), integration tests `site_logo` (the three header choices, the
  dark source, the served files and their cache, replacement, refusals: SVG, GIF, too small, too wide, unknown variant; session only;
  settings API), the theme tests; fmt, clippy, `cargo test --workspace`; Vitest, lint, format, build; new E2E scenario `site_logo`
  (22 checks: admin previews and buttons, GIF refused, Logo by default with nothing stored, public header in light and dark mode and on a phone, removal), and
  the whole suite: 13/13 scenarios, 413 checks. Screenshots looked at (admin, light, dark, logo and title, phone).

## Two scroll bars on Site → Themes (03/12/2026)
- Reported by the user: on Site → Themes the window had a scroll bar of its own beside the one of the page, and scrolling it moved
  the header and the section menu away. Kobalte's checkbox renders a hidden native input in `position: absolute`; with no positioned
  ancestor its containing block is the window, so the scrolling `<main>` did not clip it, and in Chromium a checkbox below the fold
  (Show EXIF data, Protect images) lengthened the document (1,169 px for a 950 px window). Firefox does not count it, which is why the
  Firefox scenarios never saw it.
- Fix: the root of `components/ui/Checkbox` is always `relative` (every checkbox of the administration goes through it).
- Checked: new check in the `smoke` scenario (Chrome): on Site → Themes, Site publication and Settings → Import the document fits
  the window; it fails without the fix (`[1169, 950, 1322]`) and passes with it; `smoke` 39/39, `site` 39/39;
  lint, format, Vitest.

## Theme setting labels per language (03/12/2026)
- Site → Themes showed the labels of `settings.schema.json` in the theme author's language only, and the options of a select as
  their raw values (`masonry`, `grid`). The labels now come from the theme catalogs, in the **administration's** language (decided:
  not the site's languages, which are for visitors).
- Server: message `setting-<key>`, options as Fluent attributes (`Messages::format_attribute`); `SettingsSchema::labelled` fills
  `label` (catalog, then the schema's `label`) and the new `option_labels` of a select (otherwise the option itself; cleared when a
  schema is loaded, so a theme file cannot set it). `?lang=` on `GET /api/themes/{name}`, the PUT of the settings and the activation
  (missing or invalid code: English). Contract and TypeScript types regenerated.
- Default theme: its nine settings labelled in its 24 catalogs (`pt-PT`: only what differs, *grelha*, *guardar*).
- Backoffice: `lib/ui-language.ts` (English until lot 4 lets the user choose), the language in the theme query key, `optionLabel`
  for the options of a select (Masonry / Grid).
- Checked: unit tests (fallbacks: base language, English, schema label, key; option labels), the catalog test now compares the
  attributes with English, API test `setting_labels_follow_the_requested_language` (French, Portuguese of Portugal, invalid code, a
  child theme renaming its parent's setting, PUT and activation); fmt, clippy, `cargo test --workspace`; Vitest 234, lint, format,
  build; browser (Chrome, `SOLID_DEV=1`): 14/14 checks (options labelled, the value stored, no diagnostics); E2E `site` and
  `translations` again.

## End-to-end scenarios self-contained and in CI (03/12/2026)
- Only the smoke scenario ran in CI; the 11 others depended on a PostgreSQL snapshot, `/tmp` paths and a Firefox installed by hand,
  had not been replayed since the interface went English, and had gone stale (`scenario_texts.py` still clicked French labels).
- `backoffice/e2e/run.py` (Python, portable) replaces `run.sh`, `snapshot.sh`, `restore.sh` and `themes_fixture.sh`: each scenario gets
  a throwaway server of its own (SQLite, temporary storage, free port) on a copy of its data set, seeded once per run (`sample` by
  `seed.py` through the API, `dev` and `dev120` by the server's `seed`); the themes fixture of `scenario_site.py` is made in Python.
  `common.py` gives every scenario its address, output folder and browser; Selenium finds Firefox and geckodriver itself. Scenarios
  that need a real image (the `dev` data has none) make and upload it (`photo_view`: a large JPEG for zoom and focal point, no longer
  skipped). CI job `e2e-smoke` became `e2e`: all 12 scenarios, Chromium and Firefox, output and server log of the failed ones.
- Defects found by replaying them:
  - **API tokens list** and **import dialog**: a keyed `<For>` hands its rows an accessor, but `t.name` / `f.name` were read as plain
    values, which gives the accessor function's own name: tokens were listed as "bound …" (also in the Revoke button's label) and so
    were the files chosen for import; the import list was also keyed by `lastModified`, which two files can share (now by identity).
    Vitest regressions `TokensPage.test.tsx` and `ImportDialog.test.tsx` (both fail on the old code); no other keyed `<For>` reads
    its item that way (searched).
  - Album inspector, publication date: `onChange` read the signal written by `onInput`; within one task the write is not applied
    yet (Solid 2), so an `input` and a `change` of the same task saved nothing. It now reads the field's own value.
  - Settings pages: a field reached by Tab (or scrolled to) could sit under the sticky save bar; `scroll-pb-24` on the scroll
    container (WCAG 2.4.11, focus not obscured).
  - Library on a phone (step 2): the search toggle had the search field's name ("Search"); now "Open the search".
- Scenarios brought up to date: tag search cleared without `clear()` (it fires no `input`), five Site pages, layout checked on
  `/photos` (the home shows the featured photos), a sorted album switching to the manual order on the first drop (documented since
  02/12/2026), `fr` as a non-default site language, `Last name`, the "N/M checks passed" summary everywhere.
- Checked: `python backoffice/e2e/run.py`: **12/12 scenarios, 390 checks** (Firefox 159 and Chrome on Windows); Vitest 233, lint,
  format, build; the small screen checks of steps 2 and 3 again (45/45, 44/44) and the tags one (30/30). The CI job itself is new:
  its first run on GitHub is still to be watched (Linux, Playwright's Chromium, the runner's Firefox).

## Small screens, step 3: the text editor (03/12/2026)
- Last step of the design (`docs/BACKOFFICE.md`, "Small screens"); decided: a phone edits the text of the existing blocks only.
- Tablet: "Blocks" and "Block settings" sheets (block settings were not reachable at all below 1024 px before). Phone: limited editing,
  two-row header, a dismissible hint; new canvas message `{t: "mode", limited}` (`bridge.ts`, `canvas.js`: no block toolbar, no drop,
  no block outline); canvas toolbar buttons of 40 px on touch screens. Texts list: filters on a grid, badges under the title.
- Administrators' guide: `Documentation/01-requirements.md`, "Browsers (administration)", says what a tablet and a phone can do.
- `e2e/scenario_texts.py` still clicked two French palette labels ("Paragraphe", "Galerie") from before the interface went English:
  fixed.
- Checked in Chrome (44 checks, `SOLID_DEV=1`): 390 px phone (list without overflow, badges under the title; editor without side
  columns nor Blocks button, canvas told limited, no toolbar on a tapped block, typed text saved with the same blocks, Bold on a
  selection saved, hint hidden, still limited after a preview, publication dialog full screen); 820 px tablet (canvas not limited,
  toolbar of 40 px, Block settings sheet on the tapped paragraph, Blocks sheet listing the blocks, adding a block closes it, undo);
  1400 px desktop unchanged; 0 diagnostics, no console error. `scenario_texts.py` against the same server: 29/32, the three failures
  from that database (its first photos are unlisted and private, so the public page omits them; texts of the same title left by
  aborted runs). Smoke 36/36, Library step 2 45/45, tags 30/30; Vitest 231, lint, format, build.

## Small screens, step 2: the Library (03/12/2026)
- Second step of the design (`docs/BACKOFFICE.md`, "Small screens"); decided: a tap opens a photo, a long press selects.
- Left column as a sheet on a phone, inspector as a "Details" sheet below the desktop width (right on a tablet, bottom on a phone; the
  Tags screen too), compact toolbar and bottom bar, three-column square grid, touch selection mode with its `SelectionBar`, swipe
  between photos, cards opened by a tap, no drag and drop on touch (`lib/dnd.ts`). A mouse keeps the desktop behaviour at every width.
- Checked in Chrome with real touch input (CDP `Input.dispatchTouchEvent`, 45 checks, `SOLID_DEV=1`): 390 px phone (grid of 3, library
  sheet and closing on navigation, tap opens, swipe left and right, back to thumbnails, long press starts the mode, taps add and remove,
  leaving when the last one goes, Details bottom sheet, Edit menu with a selection, delete confirmation then leaving the mode, a vertical
  scroll selects nothing, full-width search, import dialog, card tap opens, tag sheet, no horizontal overflow); 820 px tablet (Details
  from the right, a mouse click selects); 1400 px desktop unchanged; 0 diagnostics, no console error. Smoke scenario 36/36, tags
  scenario 30/30; Vitest 231, lint, format, build.

## Small screens, step 1: foundations (03/12/2026)
- The administration was built for a large screen only (fixed 230 px columns, one-row top bar). Design agreed in three steps
  (`docs/BACKOFFICE.md`, "Small screens"); this is the first: everything outside the Library and the text editor.
- New: `components/ui/sheet.tsx` (sliding panel on the Kobalte dialog), `lib/media.ts` (`createMediaQuery`). Top bar with a ☰ menu on a
  phone; Site and Settings with their menu as a page and a back link on a phone (`SectionLayout` `root`, `sectionIndex`); settings rows,
  the Tokens and Redirects forms and the theme cards fit a phone; dialogs full screen on a phone (`compact` keeps confirmations as cards).
  Tablet and desktop unchanged.
- Checked in Chrome with touch emulation (40 checks): 390 px phone (menu, its rows of 40 px or more, closing on navigation, section menu
  page, back link, all 10 Site and Settings pages without horizontal overflow and screenshotted, a full-screen dialog, a confirmation as
  a card, rotation to a wider screen opening the first page); 820 px tablet and 1400 px desktop as before; 0 diagnostics. Smoke scenario
  36/36 and the tags scenario 30/30 (desktop unchanged); Vitest 231, lint, format, build.

## Public site module split (02/12/2026)
- `server/api/src/site/mod.rs` had grown to 1,962 lines (context, rendering, queries and every page handler); public search would have
  added to it. Split, **without any behavior change**, into `context.rs` (shared page context, SEO metadata, `theme_text`),
  `render.rs` (theme rendering, responses, editor canvas, 404, redirects), `content.rs` (visible content, pagination, translations,
  featured), `photo_pages.rs`, `album_pages.rs`, `text_pages.rs`, `taxonomy_pages.rs` and `assets.rs`; `mod.rs` keeps the routes
  (54 lines) and re-exports what the rest of the crate uses (`canvas_page`, `render_not_found`, `content_type`, `base_url`).
  Items shared between the files are `pub(super)` (visible in `site` only); the others stayed private.
- Checked: every line of the old file is in the new ones (compared as a multiset, imports and section comments aside: only signatures
  rewrapped by rustfmt differ); fmt, clippy `-D warnings`, server 152 unit + 200 integration tests unchanged.

## Tags screen and tag merge (02/12/2026)
- Gap: tags could only be typed on a photo or a collection; nothing listed them, and a typo or a near duplicate ("amas" and "Amas
  ouvert") could not be fixed without editing every item (the API had rename and delete, no screen).
- Server: `GET /tags` gives a logged-in user what carries each tag (`usage`: photos and albums out of the trash, texts), counted by
  the same function as the categories (`count_links` / `usage` over the join tables; `CategoryUsage` renamed `ContentUsage`).
  `POST /tags/{id}/merge {into}`: in a transaction, what carries the tag and not yet `into` gets `into`, then the tag is deleted (its
  links go with it); 400 into itself or an unknown tag, 404 for an unknown tag. Contract and TypeScript types regenerated.
- Administration: `/library/tags` (list, filter, sort, inspector: rename, merge by typing another tag's name, delete, its photos, its
  public page) and the view `/library/tag/<name>` (`docs/BACKOFFICE.md`, "Tags").
- Checked: integration test `tag_usage_and_merge` (counts, trash, merge without duplicates, errors, anonymous refused); Vitest 231
  (`tags.test.ts`; model: views `tags` and `tag`, search inside a tag view); in Chrome (`SOLID_DEV=1`, 30 checks): list and counts,
  filter, sorts, arrows, rename with spaces normalized, merge asked then cancelled then done, the target chosen with its new count, the
  tag's photos (and after a reload), active entry, deletion; 0 diagnostics. Smoke scenario 36/36. Server 152 unit + 200 integration
  (SQLite; PostgreSQL in CI).
- Public search: a proposal written down in `docs/ROADMAP.md` ("Public search"), on hold.

## Reordering without dragging (02/12/2026)
- Accessibility gap: the manual order of an album, the featured photos and the place of a collection could only be changed with a
  mouse (the featured albums already had arrows).
- Photos (an album, "Featured"): Alt + ← / → / ↑ / ↓ (one place), Alt + Home / End, and the same moves in the toolbar's Edit menu with
  their keys, disabled when they would do nothing; the drop's own move (`useLibraryDnd.movePhotos`: optimistic, a sorted album switches
  to the manual order); announced in an `aria-live` region. Collections: inspector section "Place": set (`Select`, never itself nor one of
  its own sets) and first / earlier / later / last among the collections shown next to it (`POST /albums/{id}/move`).
- Pure logic, tested: `moveTarget` (`reorder.ts`: a selection moves as one block; root collections are shown per visibility but ordered
  together; nothing past the last loaded photo while more pages remain), `siblingOrder` and `flattenSets` (moved from the dialog to
  `albumTree.ts`), `gridKeyAction` (Alt keys). Vitest 218.
- Checked in Chrome (`SOLID_DEV=1`, 26 checks): Alt + ← does not go back in the history; earlier, start, end, nothing at the end;
  selection kept; a block of two from the menu; disabled entries; a sorted album switched to manual; featured order of the site;
  a collection moved earlier, out of its set and back; a set not offered itself; 0 diagnostics. Smoke scenario 36/36.

## Category titles per language (02/12/2026)
- Decision changed by the user: categories are translated (photos, albums, texts and theme texts already were; a category's page and
  chips showed the default language on every page). Tags stay untranslated.
- `category_translations` (migration `000013`), API `GET|PUT|DELETE /api/categories/{id}/translations[/{locale}]` (the photo rules:
  enabled language other than the default one; the list for the administration only), `translate_categories` on the category page and
  the photo page chips (sorted in the page language). Language tabs in the category inspector (`Translatable`, `kind="categories"`).
- Tests: `api::category_translations` (rules, administration only, cascade), `site::category_titles_follow_the_page_language` (heading,
  `<title>`, chip and its address, fallback). Checked in Chrome (`SOLID_DEV=1`, 16 checks): tabs, placeholder, save on blur, "translated"
  tab, public pages in both languages, rename of the default title keeps the translation, clearing deletes it; 0 diagnostics.

## Categories in the Library (02/12/2026)
- Gap: the API created, renamed and deleted categories, the site had their pages, but the administration could only create one from the
  "New collection" dialog; nothing renamed or deleted them, and the photo inspector sent to "the settings", which had no such screen.
- Server: `CategoryDto.usage` (`photos`, `albums`, `texts`; photos and albums in the trash not counted), filled by `GET /categories` for a
  logged-in user only (it counts private content); absent everywhere else, so the site and the embedded categories are unchanged. Test:
  `api::categories_crud_and_assignment` (counts, trash, nothing for a visitor). OpenAPI and TS types regenerated.
- Administration: "Categories" section of the left column (counts, inline "New category…" that reuses an existing name), view
  `/library/category/<slug>`, `CategoryInspector` (rename, usage, public page, deletion naming what it touches), `CategoryField` shared by
  the photo and album inspectors (the two copies of the menu removed; "new" creates and assigns). Fixed on the way: `invalidateLibrary`
  did not re-read the categories, so one created from the collection dialog could miss from the menus for up to 15 s.
- Checked in Chrome (`SOLID_DEV=1`, 26 checks): section and counts, creation from the column and reuse of a name, assignment by "new" and by
  the menu, the view and its photos, usage, public link, rename (same address), deletion (dialog text, photos kept), album inspector,
  direct and unknown links. Found there: the inspector read its title at the top of its body (`STRICT_READ_UNTRACKED`): now `untrack`,
  as the collection inspector does. Smoke scenario 36/36; Vitest 210 (view ⇄ URL with an escaped slug, filter, usage text, name reuse).

## Code splitting of the administration (02/12/2026)
- From the review of 25/11/2026: one 666 kB chunk (211 kB gzip). Measured first (rendered size per module, temporary Vite plugin):
  libraries 67 % (Solid 283 kB, Kobalte 153 kB, Query 66 kB…), Library screen 19 %, Texts + Site + Settings 12 %. The Library uses
  Kobalte (dialogs, menus, toasts), so splitting the sections could only save about 12 % of the first load.
- Now: `vendor` (139 kB gzip, `codeSplitting` group in `vite.config.ts`: its name does not change with a release of the application)
  + `index` (48 kB gzip) on the first load, 187 kB gzip in all (-11 %); Texts, Site and Settings in one chunk each (`src/sections/*.ts`,
  `lazy` routes in `index.tsx`), fetched in the background 2 s after the load when the browser is idle. `vite:preloadError` (a tab
  open during an upgrade) reloads once; not for a background preload (a network blip must not reload under the user's work); a
  second failure within a minute shows the section's error screen. The router only commits a navigation once its chunk is there:
  the reload shows the page the user was on, and the next click works.
- Checked in Chrome (`SOLID_DEV=1` build, 17 checks): first load = index + vendor, sections only after the load; direct links to five
  section pages and navigation between all sections; a blocked section chunk: background preload silent, one reload on opening, error
  screen on the second failure, no loop, the section opens once the chunk is back; 0 Solid diagnostics. Smoke scenario 36/36. A rebuild
  after an `index.tsx` change kept the vendor chunk's name.

## One decode of the original per photo (02/12/2026)
- From the review of 25/11/2026: each of a photo's variants not cached decoded the original again (24 MP: about 0.5 s and 72 MB of
  pixels per job), so the first visits of a new photo, or a crawler, cost one full decode per size.
- A photo larger than 2048 px now has a **master** in its derivative cache (`media::MASTER_NAME`): sRGB, upright, fitted in 2048 px,
  JPEG q95 without chroma subsampling, made by the decode of the upload (or of the first miss, for photos uploaded before). Every
  variant it covers (`processor::master_covers`: all the presets of `srcset`, small and medium crops, `large@2x`) is cut from it,
  planned on the original's size (`RenderOptions::source_size`) so its dimensions stay exactly those announced to the themes;
  `xlarge@2x`, `huge@2x` and large square crops still decode the original. An unreadable master falls back to the original, which
  rewrites it. Cost: one cached file of 1.5 to 3 MB per large photo, purged and rebuilt with the other derivatives.
- Measured (release build, a textured 6000×4000 JPEG, best of 3): `medium.jpg` 498 → 55 ms, `large.webp` 568 → 126 ms, `huge.jpg`
  551 → 92 ms; 8 MB of pixels per job instead of 72 MB. Smooth images gain less (a gradient: 180 → 125 ms, WebP encoding dominates).
- Tests: `media::processor::tests` (what the master covers in landscape and portrait, master only above its box, variants from the
  master with the same dimensions and a mean difference under 3/255), `media::derivatives_are_cut_from_the_master_without_reading_the_original`
  (variants served with the original moved away, `huge@2x` not; master rebuilt when missing; unreadable master replaced). Found by that
  test: an unreadable master was not rewritten, so every miss would have decoded the original.

## Bigger seed, smoke scenario in CI (02/12/2026)
- `seed --photos N` (`seed::run_with`, at most 10,000): N public photos one capture day apart, in the root album "Lot de test" (manual
  order). Rows only, like the other sample photos. Enough to page the Library and an album (100 per page): the paging defects of
  01/12/2026 only showed above 100 photos. Test: `api::seed_can_add_photos_for_paging`.
- `scenario_smoke.py`: the album reorder check read the whole album from the API and dragged its last photo, outside the first page
  of a long album; it now drags the 3rd photo shown onto the 1st and checks the first three. `BROWSER=chromium` uses Playwright's own browser.
- CI job `e2e-smoke` (`.github/workflows/ci.yml`): debug server on SQLite seeded with `--photos 120`, administration built with `SOLID_DEV=1`,
  the scenario in Chromium; the Python packages are pinned in `backoffice/e2e/requirements.txt` (Dependabot `pip`). The arm64 image job
  now waits for it.
- Checked: on a fresh database seeded with `--photos 120`, 36/36 checks in Chrome, 0 Solid diagnostics (the two misses of the old seed,
  album of 3 photos and multi-width `srcset`, pass). The job itself has not run yet: its first pull request is its test.

## Dependency advisories, roadmap split (02/12/2026)
- Project review (02/12/2026): findings in the status block of `docs/ROADMAP.md` ("Open").
- Advisories: `cross-spawn` 7.1.2 (critical, through ESLint: the weekly audit failed on it) and `tar` 7.5.24 (`yarn up -R`); `url` 2.5.9
  (stack overflow in `Url::origin()`, transitive, not called by our code; `cargo update -p url --precise 2.5.9`, a plain update had kept
  2.5.8). Left: `tar` advisories that need tar 8, which `node-gyp` (added by yarn for `@parcel/watcher` and `fsevents`, install time only)
  does not accept yet, all below the CVSS 9 gate; `chrono` unmaintained (SeaORM, no fixed version), a warning in CI.
- `docs/ROADMAP.md` (669 lines of mixed status and log, with contradicting claims) now starts with a short **Status** block and keeps the
  reference (decisions, phases); the 28 dated sections moved here, newest first. Stale claims fixed (Solid 2 merged, `hreflang` done,
  CI on PostgreSQL, Texts and Site done, theme settings translations). `CLAUDE.md`, `README.md`, `Documentation/07-development.md` point here.
- `docs/DATA_MODEL.md`: migration `000012` (translations of the theme texts) was missing.
- Checked: `yarn npm audit --severity critical` clean; `cargo deny check advisories` only reports `chrono`; backoffice lint, format, 205 tests,
  build; server 149 + 195 tests, clippy.

## Untracked reads in keyed rows (01/12/2026)
- `STRICT_READ_UNTRACKED` seen in Chrome after the keyed lists of `157bc6e`: `SectionLayout` (`components/settings-page.tsx`) read
  `item()` at the top of the row (now `dynamic(() => item().icon)`, the active color on a wrapper per the lucide rule), `PhotoGrid`
  built its click handlers with `select(p())` (now read at click time), `Sidebar` passed `n()` / `c()` to `renderNode` (now
  `untrack`: one node proxy per row, keyed by id on the reconciled tree). Rule in `docs/BACKOFFICE.md`.
- Checked in Chrome (`SOLID_DEV=1` build): click, Shift and Ctrl selection in grid and list, sidebar groups expanded, Site navigation
  (active item, icon colors, in-app navigation): 0 diagnostics; smoke scenario 35/36 (the miss: generated test photos are too small
  for a multi-width `srcset`).

## Translatable theme texts (01/12/2026)
- Gap: a `text` theme setting (`hero_eyebrow`, `hero_title`, `tagline` of the default theme) had a single value, shown in every page
  language. Now `"translatable": true` in `settings.schema.json`: value = default language, `theme_settings.translations` (migration
  `m20261201_000012`) for the other ones, resolved in the page language with a fallback to the default language's text (option chosen by the user).
- API (`translations` in the theme detail and the settings body, checked with the values; the texts of a language no longer enabled are
  kept), OpenAPI and TS types regenerated. Backoffice: language tabs in Site → Themes (`components/language-tabs.tsx`, now also used by SEO).
- Docs: `docs/THEMES.md` ("Settings"), `docs/I18N.md` ("Theme settings"), `docs/BACKOFFICE.md`.
- Checked in Chrome (`SOLID_DEV=1` build): tabs, placeholder in the default language, save, reload, clearing, single language without
  tabs, public `/` and `/en` with their own tagline; no diagnostic from the Themes screen.

## Photo view without relays nor abandoned flights (01/12/2026)
- User report: `ABANDONED_FLIGHTS` and `EFFECT_RELAY_TEAR` (`router.location`) at `<Library> › computed` when stepping through
  photos. Reproduced with `yarn dev` and 115 photos: the fallback `photoQuery` of `usePhotoView` read `index()` and `photoId()`
  directly, so each step re-ran its options. Now fed by an equality-gated memo (`null` while the photo is loaded).
- `EFFECT_WRITES_OWN_SOURCE` past the 100th photo: the next page is now requested from `open`/`step` (`loadMoreNear`,
  `cancelRefetch: false`); the effect left (photo not loaded: link, reload) is keyed on the loaded count only.
- Found on the way: `photosKey` held `lastImport` in every view, so the latest-upload query re-keyed the view at startup and
  page 1 was fetched twice on each Library load. Now only in "Latest import" (`queries.test.tsx`, regression test).
- Checked in Chrome on the Vite dev server (diagnostics on): fast arrows, across the page boundary, held key: 0 reports; direct
  link to a page-2 photo found ("101 of 115"); one page-1 request per load. Left: `ABANDONED_FLIGHTS` on a direct link or quick
  jumps between unloaded photos (one request each, re-read while pending; docs/BACKOFFICE.md, known reports).

## Stable list identity in the Library (01/12/2026)
- User report: `UNSTABLE_LIST_IDENTITY` "recreated 5 of 5 rows". Source: the Trash icon of the sidebar (`Trash2`, 5 nodes) whose class
  changed with the view, so lucide's `Icon` rebuilt its nodes. Reactive classes moved to a wrapping `<span>` on every icon that had one
  (`Sidebar` Trash and group chevrons, `SidebarRow` chevrons, `UploadTray` chevron, Heart/Star of `PhotoInspector` and
  `MultiPhotoInspector`, whose "Favori" label is now "Favorite").
- Lists over derived objects keyed by a stable field: `LibraryToolbar` albums (`id`), `CollectionDialog` parent sets (`id`), `Sidebar`
  visibility groups (`visibility`), `TranslationFields` (`key`: an inline `fields` array no longer recreates the inputs while typing).
- Rule in `docs/BACKOFFICE.md` ("Stable list identity"). Checked in Chrome (`SOLID_DEV=1` build): Trash and back 3 times, favorite toggled
  twice, 0 diagnostics; smoke scenario 34/35 (the unrelated miss of "Thumbnail slider without Kobalte").

## Thumbnail slider without Kobalte (01/12/2026)
- User report: `STRICT_READ_UNTRACKED`, `EFFECT_WRITES_OWN_SOURCE` and `EFFECT_RELAY_TEAR` (the slider's input and `PhotoGrid.tsx`
  `hasMore`) when using the Library's thumbnail slider. All from Kobalte 2 alpha's `Slider` (untracked prop read, effect copying the
  controlled value into its own signal), which also did not move. `components/ui/slider.tsx` is now a native `<input type="range">`
  (same props, controlled, no effect). `e2e/scenario_smoke.py` no longer sets the slider's reports apart.
- Checked in Chrome (`SOLID_DEV=1` build, seeded server): keys, click and drag resize the thumbnails, the size survives a reload, no
  Solid diagnostic nor console error; smoke scenario 34/35 (the miss: the seed has no album with 3 photos for the reorder check,
  unrelated).

## Health check local by default (01/12/2026)
- `/api/health` answers only a **local** caller by default: loopback connection (`127.0.0.1`, `::1`, IPv4-mapped) without a proxy
  header (`Forwarded`, `X-Forwarded-For`, `X-Real-IP`: a reverse proxy on the same machine also connects over loopback). Others get
  the API's `404` (the route looks absent; the running version is not public). `HEALTH_PUBLIC=true` opens it (external monitor,
  orchestrator probes from outside the container). The `Dockerfile` `HEALTHCHECK` (curl on `127.0.0.1` inside the container) and
  `backoffice/e2e/run.sh` are local: unchanged.
- `Config::health_public`; `docker-compose.prod.yml` passes `HEALTH_PUBLIC` (default `false`); `.env` examples, `Documentation/04`,
  `05` (proxy check now expects 404), `06` ("Health and monitoring"), `docs/DEPLOY.md`, `docs/ADMIN.md`. OpenAPI: 404 documented.
- Tests: `health::tests::only_loopback_without_proxy_headers_is_local` (unit), `health::health_is_local_only_unless_public`
  (remote, other container, local proxy, no address: 404; `HEALTH_PUBLIC`: 200).

## Default theme redesign (01/12/2026)
The public `default` theme follows the user's mockup (home light and dark, photo page, album page): editorial layout, Lora titles and
Inter interface (fonts shipped in the theme, SIL OFL), numbered sections, album cards with an arrow, photo page with a technical-data band,
footer band. Tailwind 4 sources in `themes/default/theme.css` (`@apply`), theme version **1.1.0**, `api_version` unchanged (no server change,
same template variables). Details: `docs/THEMES.md`, "Design of the default theme".
- New optional settings `hero_eyebrow`, `hero_title`, `tagline` (empty by default: translated label, site title, no tagline).
- Choices against the mockup: the album cards keep the **photo count** instead of the index `01` (useful to visitors, and
  `album_queries::one_batch_follows_the_cover_rule_of_each_album` checks its rule through it); with a single home photo the featured
  block uses one wide image; the photos beyond the first two stay on the home page, in the grid below.
- Tests updated for the new markup (same checks: position `<b>01</b> / 02`, link to `/featured`, download button, language switcher,
  theme version and settings count; the cache test now reads the `tagline` setting on the home page).
- Checked in Chrome on the development server (1440 px light and dark, 390 px): home, album, photo, albums, essays, photos; fonts loaded,
  no console message nor failed request.
- Fix (user report): the language switcher of a photo seen in an album led to `/{lang}/photos/{photo}` (it followed the canonical URL).
  It now keeps `/{lang}/albums/{album}/photos/{photo}` (`Seo::switch_path`, not given to templates); `hreflang` alternates stay canonical.
  Test: `site::multilingual_urls_and_content` (fails without the fix).
- 404 page after a second mockup: large serif "404" on the left, a two-line title (`not-found-title`, `|` splits it), the text
  and two ways out on the right (solid `.button` to the home page, "Browse albums" link); one column on small screens. Keys
  `not-found-title` and `browse-albums` added, `see-photos` removed. Checked in Chrome (1440 px light and dark, 390 px, French and English).
- Phones (design details: `docs/THEMES.md`, "Design of the default theme"): full-screen menu with the languages and the feed,
  shorter header, two-column photo grids, edge-to-edge photo, 44 px touch targets, hover effects only with a pointer
  (`@media (hover: hover)`), tighter spacing. Checked in Chrome at 390 px (menu open and closed, page scroll locked while open)
  and no horizontal overflow at 320, 600, 768 and 1024 px on the home, album, set, photo, photos, featured and 404 pages;
  desktop unchanged. Not checked: essays and text pages (no public essay on the development site), a real touch device.
  Test: `site::multilingual_urls_and_content` checks the switcher in the mobile menu.
- Photo page: full view (`<dialog>` lightbox) and swipe / ← → through the album (`assets/photo.js`, details in `docs/THEMES.md`,
  "Scripts"); without JavaScript the photo links to its `huge` size. Checked in Chrome: open by click and tap, close by Escape,
  button, Back and swipe down; keys and swipes on the page and in the full view (which stays open on the next photo); a photo outside
  an album; no console error. Test: `site::a_photo_in_an_album_has_its_own_path_and_keeps_the_canonical_url` (script, link, dialog).
  Not checked on a real touch device (touch events simulated through Chrome DevTools).

## PostgreSQL 18 (01/12/2026)
`docker-compose.yml`, `docker-compose.prod.yml` and the `server-postgres` CI job move from `postgres:17` to **`postgres:18`** (user request: latest
stable major; 18 has had bug-fix releases since September 2025). The volume is mounted on `/var/lib/postgresql` (layout of the 18+ images).
- No code change: the whole suite passes on PostgreSQL 18.7 (145 unit + 192 integration tests, one database per test).
- Existing installations: a 17 volume makes the 18 container refuse to start (checked: no empty database is created next to the old data).
  Upgrade by dump and restore, procedure in `Documentation/06-operations.md` ("Upgrading PostgreSQL"), played end to end: migrated
  database on 17 → `pg_dump -Fc` → fresh 18 → `pg_restore --no-owner` → data present, no pending migration.
- Policy (`docs/DEPLOY.md`, "Pinning"): one major tag shared by Compose and CI; a major change is a deliberate decision.

## Album photo URLs (27/11/2026)
A photo seen in an album moves from `/photos/{photo}?album={album}` to **`/albums/{album}/photos/{photo}`** (user request: clean URLs).
- `urls::album_photo`; `url_for("photo", slug, album)` and the `context.prev_url` / `next_url` of the photo page give that form, so the
  bundled theme needed no template change (data contract unchanged: same variables, `theme::API_VERSION` kept).
- Canonical unchanged (`/photos/{photo}`); sitemap unchanged.
- Old form: 301 to the new one (other parameters kept); with an album that does not hold the photo it is ignored, as before.
- Renamed album and/or photo: one hop to the final address through the `redirects` table (`site::moved_slug`). An album that does not hold the
  photo, unknown, private or hidden: the same 302 to `/photos/{photo}` (nothing revealed about private albums). Not public: 404.
- Tests: `site::a_photo_in_an_album_has_its_own_path_…`, `site::a_private_album_reveals_nothing_…`, `site::renamed_albums_and_photos_…`,
  `cache::` (the path form is its own cache entry; the old form only redirects). Checked in Chrome (Playwright) on a seeded server: album grid →
  photo in the album → back to the album, and an old link landing on the new address.

## Review fixes (27/11/2026)
Full review, step 1 (each with a test that fails without the fix):
- **`/media` and dead session cookies**: `Viewer` answers 401 to invalid credentials, so a browser whose session was revoked (password
  changed elsewhere) got broken images on the public site until its cookie expired. `/media` now uses `visibility::EmbedViewer`:
  invalid credentials count as anonymous (public photos only); the API keeps its 401 (`media::a_dead_session_cookie_sees_media_…`).
- **Password change**: the current password was checked outside the login throttle (unlimited guesses with a stolen session). It now
  goes through `auth::service::authenticate` and `state.throttle` (account counter shared with the login; 429 + `Retry-After`).
- **Backoffice**: a wrong current password (401 `invalid_credentials`) sent the user to the login page; `api()` now only redirects when
  the session is really gone (`isSessionLost`).
- **`seed` in production**: a release build (the Docker image) refuses `seed` without `--dev-account` (it creates an administrator with
  a public password). `cargo run -- seed` (debug build) and the E2E are unchanged.

Step 2 (same day):
- **Image jobs and visitors**: every public photo has 56 variants, and each one not cached decodes the original again; visitor requests
  waited for the `MEDIA_CONCURRENCY` semaphore without limit (and `/media` has no request deadline), so a crawler could pile up requests
  and connections. `media::service::Queue`: a visitor waits at most `MEDIA_QUEUE_TIMEOUT_SECS` (30), and at most `MEDIA_QUEUE_MAX` (64)
  visitors wait; beyond, **503 `busy`** + `Retry-After: 5` (`AppError::Busy`). Cached derivatives are always served; logged-in users
  and uploads keep waiting (`media::a_saturated_image_queue_…`, `media::a_visitor_waits_…`).
- **Memory-aware `MEDIA_CONCURRENCY`**: default = cores, at most one job per GB of the memory limit (cgroup v2/v1, else `/proc/meminfo`;
  `config::default_media_concurrency`); logged at startup (`limits`). A 4-core, 1 GB board now processes one image at a time.
- **Database connections** (`api::database`): pool size `DB_MAX_CONNECTIONS` (10), `DB_ACQUIRE_TIMEOUT_SECS` (10), PostgreSQL
  `statement_timeout` `DB_STATEMENT_TIMEOUT_SECS` (30; checked by `database::postgres_statements_are_cut_…`, PostgreSQL job only);
  migrations on their own connection without the timeout (in-memory SQLite: on the pool's single connection). SeaORM logged **every SQL
  statement at `info`**: now `debug`, and statements over 1 s at `warn`. New dependency: `log` (levels of those logs only).

Step 4 (same day): CI, Docker and instructions for Claude Code.
- `.dockerignore` excludes `server/storage` (a development server's uploads were sent into the build context); `Dockerfile` comments in English.
- CI job **`msrv`**: `cargo +<rust-version> check --workspace --all-targets --locked`, the version read from `server/Cargo.toml` (1.94 checked
  locally); the arm64 image job waits for it. `audit.yml` pins `cvss==3.6`.
- **CLAUDE.md split per folder**: the root keeps the working method, commands and cross-cutting rules (326 → 75 lines, loaded in every session);
  `server/CLAUDE.md` and `backoffice/CLAUDE.md` hold the domain rules and are loaded when working in those folders. The duplicated Solid 2
  block was merged; status and history stay here only.

Not done, decided on 27/11/2026: the administration stays under `/admin` on the site's origin (simple for non-technical users); the user will
secure the API and the health check exposure (environment variable) later.

Page cache and 404s (same day): any visitor can ask for endless random paths; their 404 pages shared the page cache and evicted the real
pages (checked: the cached home page was gone after one flood of 400 random paths, despite moka's TinyLFU admission). 404 responses now
go to a separate cache of `PAGE_CACHE_MAX_MB / 8` (`site::cache::MISSING_SHARE`): they only evict each other, and a probed path is still
answered from memory (`cache::a_flood_of_404_pages_does_not_evict_real_pages`).

Supply chain (same day): GitHub Actions pinned by commit SHA (version in a comment, kept up to date by Dependabot; `dtolnay/rust-toolchain`
by hand, it has no tags) and `Dockerfile` base images by multi-arch digest (Dependabot `docker`). Policy: `docs/DEPLOY.md`, "Pinning".

## Accent color out of the default theme settings (25/11/2026)
- The `default` theme no longer has an `accent_color` setting: `--accent` is set in `themes/default/theme.css` (derived from
  `--primary`). `base.html` only injects `<style>:root { --accent: … }</style>` when the active theme declares an `accent_color`
  field (opt-in for child themes, `docs/THEMES.md`, "Settings"). A value stored by an older version is ignored (`resolve`).
- Tests: the settings/cache tests use the remaining fields; `site::theme_accent_setting_is_opt_in_and_cannot_inject_css`
  (fixture child theme declaring the color: injection, `#rrggbb` validation, hostile stored value, canvas CSP hash); e2e
  `scenario_site.py` checks the color field on the `couleur` fixture theme (`themes_fixture.sh`).
- Accent lightness swapped for contrast (light `0.45 0.14`, dark `0.78 0.12`; were `0.70` / `0.40`): links 6.97:1 (light) and
  8.76:1 (dark), was 2.55:1 and 1.94:1 (WCAG AA: 4.5:1). Text on an accent background (solid button block, current page of
  the pagination) uses the new `--accent-foreground` token (white in light mode, the page background in dark mode) instead of
  `text-white`, which fell to 1.98:1 in dark mode: now 7.27:1 and 8.76:1.

## Default theme CSS with `@apply` (25/11/2026)
- `themes/default/theme.css` rewritten with Tailwind `@apply` (rules and pitfalls in `docs/THEMES.md`, "CSS of the bundled themes");
  plain CSS only where no utility exists. Checked against the previous stylesheet on two throwaway servers (same seed): computed styles
  of every element and full-page pixel diff, light/dark, 1280 px and 390 px, 16 pages plus injected `kura-*` blocks and pagination:
  identical, except equivalent values (`rounded-full`, `scale`/`translate` properties) and one fix: on a phone, text blocks with an image
  (`kura-media-text`, galleries) no longer overflow the screen (`grid-cols-*` = `minmax(0, 1fr)`).
- `themes/common/theme.css` (colors and base shared by the backoffice and the admin pages) converted the same way: backoffice (13 screens,
  1500 and 900 px, focus ring, drag state) and login page compared before/after: no computed-style difference.

## CTO review fixes (25/11/2026)
Fixed (each with a test that fails without the fix):
- **Login throttle race**: the limit was checked before argon2 and the failure recorded after, so a burst of N parallel
  attempts all passed the check (N guesses per window instead of 5). `Throttle::begin` now checks and counts in one locked
  step and returns an `Attempt` (`failed()` keeps it, `succeeded()` resets the account and returns the IP's unit, drop
  releases it). Used by `POST /api/sessions` and `/admin/login`.
- **Throttle flood**: a full table was cleared entirely, unlocking the attacked account; IPv6 was counted per address.
  Now per `/64`, and eviction drops finished windows, then non-locking counters, then IP counters before anything else.
- **Page cache race**: a page rendered from data read before a write but finished after the invalidation was stored
  again (e.g. a photo just made private shown for up to the TTL). Generation counter in `PageCache` (`insert_if_current`).
- **Forwarded headers**: `X-Forwarded-Proto` / `X-Forwarded-Host` were read even without `TRUST_PROXY` (canonical links,
  sitemap and feeds chosen by any client when `PUBLIC_URL` is unset). Now only with `TRUST_PROXY=true`; startup warning
  without `PUBLIC_URL`. `docker-compose.prod.yml` publishes on `127.0.0.1:8080` by default.

Then (same day):
- **Tests on PostgreSQL in CI**: `api/tests/db.rs` gives every test its database (in-memory SQLite, or a fresh PostgreSQL database per
  test with `TEST_DATABASE_URL`); `server-postgres` CI job (PostgreSQL 17 service). `release.yml` calls `ci.yml` first: no image is
  published unless every job passes; the unpublished arm64 build only runs on pull requests.
- Found by the first PostgreSQL run: **capture dates lost the camera's time zone** (`timestamptz` keeps the instant only), so a photo
  taken just after midnight showed the previous day on the site and in the archive. Migration `000011` (`photos.captured_offset`),
  `photos::Model::captured_local()` everywhere `captured_at` is read; the archive groups capture dates by camera month. Photos
  uploaded before it have no offset (shown in UTC, as before) until their date is edited or re-imported.

Default theme components (26/11/2026): the SEO head moved to `partials/head.html` (include), the tag and category pages share
`partials/listing.html`, and `partials/ui.html` gained `nav_links`, `language_switcher`, `featured_photo` and `taxonomy`; a custom theme
reuses them instead of copying them (`docs/THEMES.md`, "Reusable components"). Rendered pages unchanged. Then fixed: `essay_list`
formatted its dates in French on every language (`|date(…, lang="fr")`, now `|format_date`; tested in `site::multilingual_urls_and_content`),
and `album_cards` built the photo count plural in code (now the `photo-count` Fluent key, with the language's plural rules).

Featured page (26/11/2026): `/featured` lists the featured albums (any depth,
hidden ancestors respected) and the featured photos (paginated); 404 when nothing is featured, in the sitemap only otherwise; the home
"Featured" heading links to it. Template `featured.html`, `url_for("featured")`; helpers `site::featured_photos` / `featured_albums`
(the home uses the first). Album `featured` is now visible on the site. Then `featured_at` is written by the server
(`routes::shared::featured_since`: set when a photo or an album becomes featured, kept while it stays featured, cleared otherwise;
exposed read-only in `PhotoDto`/`AlbumDto`, shown as "Featured since …" in both inspectors) and the public order is `featured_order`,
then most recently featured first. Rows featured before that have no date and come after the dated ones until featured again.
Then the manual order: `POST /api/{photos,albums}/featured/move` (`featured.rs`: the whole featured list renumbered in one transaction,
from the order shown, like the album photo move; 400 for an item that is not featured), `?sort=featured` on both lists, one ordering
rule for the site and the administration (`queries::featured_order`: `featured_order` unset first, by `featured_at`, then the manual order;
(un)featuring clears `featured_order`, so a new item shows on top). Administration: the "Featured" photo view uses that order and is
reorderable by drag and drop; "Featured albums" by drag and drop or "Move earlier / later" arrows (keyboard). Checked in Edge.
Known, not caused by this: a `[STRICT_READ_UNTRACKED]` warning on every library load comes from Kobalte's `Slider` (thumbnail size).
Sitemap: the visible album ids are loaded once instead of once per album (`tests/album_queries.rs` now also counts the queries of
`/sitemap.xml` and `/featured`).

Remaining from that review (in order; backups are left to the administrator and documented): separate admin origin
(`ADMIN_ORIGIN`: public-site scripts share the admin's origin); one decode per photo for derivatives, DB pool settings,
backoffice code splitting.

## Solid diagnostics check (24/11/2026)
- Check of the administration with Solid's dev diagnostics (`@solidjs/diagnostics`, now a dev dependency): Chrome sweep of every screen
  (Vite dev server on a seeded throwaway server) and attribution captures through `/__solid/diagnostics`. Before: 41 reports, 11 codes;
  after: none in our code (left: Kobalte's slider, Solid Query rc / router internals, lucide, a Chrome hint; listed in `docs/BACKOFFICE.md`).
- Fixed: effects relaying derived state (`EFFECT_RELAY_TEAR`) replaced by derivations: `useSelection` (writable derived selection, pruned
  by a memo, reset per view, follows the photo shown: the effect of `usePhotoView` is gone), Administrator form, theme settings form,
  `TrashScreen` selection and confirmation, the Library's chosen card; inspectors created anew per item (keyed `Show`) instead of reset
  effects; `selection.only` no longer reads the order (`STRICT_READ_UNTRACKED`); `useSelection.selected` keeps equivalent arrays
  (`UNSTABLE_MEMO_OUTPUT`).
- Tests: `useSelection.test.ts` (5) and `AdminPage.test.tsx` (2) with `captureArtifact` / `expectNoDiagnostics` (fail on the old code),
  an inspector behaviour test. `scenario_smoke.py` now prints every code (it filtered on `/src/`, which hid them all in a build).
- Open: the smoke scenario's reorder check lacks a 3-photo album in the Rust `seed`; optional: delay the inspector's loads while arrow keys
  are held, `<form>` around the password fields.

## Photo credit and image protection (24/11/2026)
- `site.author` (`{name, email}`): public name of the site owner (first account, `public_display`), otherwise the site title; public e-mail.
  `PATCH /api/me` now empties the page cache (only `/api/me/password` is still excluded).
- Photos: `copyright_year`, `creative_commons` (`{name, url}` from the `x,y` license code, `defaults::creative_commons`, CC 4.0).
  Default theme: "© 2024 Name · CC BY-NC-SA 4.0" (`rel="license"` link) or "· All rights reserved" under the photo; JSON-LD `creator`,
  `copyrightHolder`, `creditText`, `copyrightYear`, `copyrightNotice`, `license`.
- Themes may ship scripts (`assets/*.js`, documented in `docs/THEMES.md`, "Scripts"). Default theme: option **Protect images**
  (`protect_images`, on by default): `assets/protect.js` blocks the context menu and dragging on the photos, CSS blocks the iOS long press.
- Tests: `site.rs::photo_credit_license_and_image_protection`, `site::tests::public_name_follows_public_display`, cache rule.

## Download button on the public site (24/11/2026)
- The photo's **Download** setting (`max_download`) was enforced by `/media` but never offered by the theme. `Media::public_download`
  (`media/service.rs`) gives the link: the original, or the largest plain JPEG the limit allows (`download_variant`, checked against
  `download_allowed` for every value by `offered_downloads_are_allowed`). Exposed as `photo.download` (data contract: added field, api_version unchanged).
- Default theme: "Download (1024 × 683 px)" / "Download the original" button under the title of the photo page (`download*` keys, en/fr).
- Tests: `media.rs::photo_page_offers_the_allowed_download` (none → no button; large → link followed anonymously, 1024 px attachment;
  original), `site.rs` (French label).
- Fixed: `download_allowed` gave `huge` the same limit as `original` (4096 px, so `huge@2x` too), unlike its "Huge (2048 px)" label;
  `huge` now stops at 2048 px (`downloads_respect_max_download`), `original` still allows every derivative.

## License (23/11/2026)
- kura-cms is **AGPL-3.0-or-later**: `LICENSE` (official text, gnu.org), `license` in the Cargo workspace (inherited by every crate, exposed in
  the OpenAPI `info`) and the `package.json` files, notice in `README.md`.
- Third-party licenses generated by `scripts/third-party-licenses.mjs` (Node only): license and notice files of the crates
  linked into `kura-cms-server` (Linux arm64 + amd64, normal dependencies) and of the npm packages bundled into the administration (+ Tailwind,
  whose base styles are in every stylesheet), each distinct text stored once (`texts/<hash>-<name>`: 728 files → 282, ~1 MB); `README.md` index
  with the declared license and, for the 14 packages without a license file, their declared authors. **Not versioned** (decision of 23/11/2026:
  no extra step on dependency updates): the `licenses` stage of the `Dockerfile` generates it into `/app/licenses/third-party`; `yarn licenses`
  writes it locally to `THIRD_PARTY_LICENSES/` (ignored by git). Compatibility checked by `cargo deny check licenses`.
- `SOURCE_URL` (config, `SystemInfo.source_url`, with `license`): Settings → System shows the license and the source link (AGPL section 13).

## Review of 23/11/2026: queries, translated titles
- **Album lists in a fixed number of queries**: `queries::album_covers` (the cover rule for a list: chosen covers, first photo per album with
  `ROW_NUMBER()` per distinct sort, then the children level by level), `queries::photo_counts`, `queries::child_counts`. Used by the backoffice
  cards (`/api/albums/cards`: 18 → 98 queries when 20 albums were added, now constant), the public album lists (home, `/albums`, an album's
  children, the albums of a photo) and the album page (one cover computation for the card and the sharing image). The photo page reads the
  visible albums once (it read the whole album table once per album). Checked on SQLite (tests) and PostgreSQL.
- **One order of an album's photos** (`queries::album_photo_order`): album page, covers and reordering share it.
- **Titles written by the server are translated** (theme catalogs, `site/mod.rs::theme_text`): list titles and "— page N" (`title-page`),
  404, photo without a title, feeds (`feed-essays`, untitled essay), site without a title (`default-site-title`: "Photographs" / "Photographies";
  it was always "Photographies"), and the `alt` of a photo without title nor caption.
- Public album cards count only the photos with a page (what the album page lists).
- `visibility::photo_is_public` (was a copy of the rule in `routes/media.rs`), tested against `photo_condition(Anonymous)`.
- WebP `medium` and `medium_large` made at upload: the public grids no longer decode the original again on a first visit.
- Not done: the default theme's album card writes "N photo(s)" in English (`partials/ui.html`).
- Tests: `album_queries.rs` (cover rule on a mixed batch, query counts), `visibility.rs`, `site.rs::titles_written_by_the_server_follow_the_page_language`,
  `media.rs` (WebP at upload); browser: `scenario_smoke.py` 36/36, `scenario_cover.py` 9/9.

## Timeouts, dependency audit, theme budget (22/11/2026)
- **Accept loop** (`api/src/server.rs`) instead of `axum::serve`: `axum::serve` sets no timer, so hyper's header timeout never applied
  (a client could hold connections by sending headers byte by byte). hyper's HTTP/1 builder with `TokioTimer`: `HEADER_READ_TIMEOUT_SECS`,
  `MAX_CONNECTIONS`, graceful shutdown bounded by `SHUTDOWN_GRACE_SECS`. `hyper_util`'s auto builder was tried first: it **ignores**
  `header_read_timeout` (hyper-util 0.1.21, reproduced in isolation), hence HTTP/1.1 only (no h2c; a proxy terminates HTTP/2).
- `REQUEST_TIMEOUT_SECS` (408 `request_timeout`) except uploads and `/media`; uploads: `UPLOAD_IDLE_TIMEOUT_SECS` around every read of the
  form, `UPLOAD_MAX_SECS` in total; the temporary file is deleted in both cases.
- **Dependency audit** (`audit.yml`, `server/deny.toml`, `.github/scripts/advisory_gate.py`): warnings, failure only at CVSS >= 9.0.
  First run fixed `ctutils` 0.4.2 → 0.4.8 and `libsqlite3-sys` 0.37 → 0.40 (with `sqlx` 0.9.1), by upgrades. `rust-version` 1.85 → **1.94**
  (the real minimum: sea-orm 2.0.4 and sqlx 0.9 need it; the old value made the resolver hold back the fix). Consequence: clippy
  now suggests let-chains (`collapsible_if`, applied with `cargo clippy --fix`, 9 files).
- **Theme rendering budget**: MiniJinja `fuel` (`THEME_FUEL`, 1,000,000 by default; default theme ~1,600 on its heaviest page) and 8 MB
  page output cap (`MAX_PAGE_BYTES`). Tests: runaway loop stopped quickly, giant page refused, default theme within a tenth of the budget.
- Not done: HSTS (decided later; without native TLS it is meaningless).

## Server security review and build times (21/11/2026)
Fixed (each with a test):
- `TRUST_PROXY`: the client address is the **last** `X-Forwarded-For` entry (the one the proxy appends); the first
  one is written by the client, so the per-IP login limit could be escaped by sending a new fake address per attempt.
- argon2 (login, password change, account creation): at most `available_parallelism` computations at a time
  (2 to 16, `auth::password::HASHING`). Each takes ~19 MiB: a burst of parallel logins filled the blocking pool and the memory.
- `PATCH /api/me`: changing `email` requires a session (403 with an API token): a stolen write token cannot take the account.
- `?page=` capped at 1,000,000 (`pagination::MAX_PAGE`, API and site): `u64::MAX` overflowed SeaORM's offset (panic in debug).
- Panics answer a JSON 500 (`CatchPanicLayer`) instead of cutting the connection.
- Baseline headers on **every** response, page cache hits included (`routes::BASELINE_HEADERS`, only if the response
  does not set its own): `nosniff`, `X-Frame-Options: SAMEORIGIN`, `Referrer-Policy: strict-origin-when-cross-origin`,
  CSP `frame-ancestors 'self'; base-uri 'self'; object-src 'none'` (does not restrict themes' scripts or styles).
- Block links: `\` refused (`/\evil.example` is read as `//evil.example` by browsers).
- Upload form: at most 16 fields, unknown fields capped like text fields (the body limit is disabled on this route).
Checked without change: sessions and tokens (SHA-256, 256 bits), CSRF (`Origin` + SameSite, CSRF token on admin forms),
`safe_next`, path confinement of media, theme and admin assets, ammonia/Markdown sanitization, visibility (404),
decoder limits (`MAX_IMAGE_MEGAPIXELS`, `max_alloc`), cache key (host, language, `page`/`album` only), no raw SQL,
every write handler checks its scope. Done since (22/11/2026, see above): request timeouts, dependency audit, MiniJinja fuel limit.
Still to do: HSTS (at the proxy for now).

Build times: the twelve integration test files are **one binary** (`api/tests/integration.rs`, `autotests = false`):
`cargo test -p api --test integration <filter>` (module = old file name, e.g. `site::`). After a change in `api`,
`cargo test --workspace --no-run` went from 27 s to 11 s (Windows, warm cache); no empty doc-test pass (`doctest = false`).
Optional on Windows: `rust-lld` (`CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_LINKER=rust-lld`, ~1 s less now; not imposed).

## Everything in English (20/11/2026)
To reduce the tokens spent by Claude Code, the whole project switched from French to English:
- Code comments, test names and messages, server error messages (JSON `message`, CLI output, logs), OpenAPI descriptions
  (`docs/openapi.json` and `schema.d.ts` regenerated), `CLAUDE.md`, every document in `docs/`, READMEs, CI and configuration comments.
- Interfaces: backoffice (labels, notifications, dates `en-GB`: "11 May 2024", sizes "1.5 KB"), administration pages (`lang="en"`), default theme
  (labels, 404, `#content` anchor). The default theme still formats dates with `lang=site.language` (the seed's `site.language` is `fr`).
- **Kept in French on purpose**: sample data (`seed.rs`, `backoffice/e2e/seed.py` and the PostgreSQL snapshot: titles, slugs) and test fixtures
  checking accents and typography (`slugify`, IPTC Latin-1, `pässwörd-é`); French month names of the `date` filter (`lang="fr"`).
- E2E scenarios translated to the new labels **without being replayed** (they need the `/tmp` environment and the snapshot).
- Not touched: `Dockerfile` (set aside until the project is more stable).
- Checked: `cargo fmt`, `clippy -D warnings`, 254 Rust tests, 136 Vitest tests, typecheck and build.

## Internationalisation, SEO and lot 3 (20/11/2026)
`site.seo` (title, description, keywords per language, fallback to the default language then `site.title`/`site.description`), Site → SEO (originally under Settings, moved 22/11/2026) and
enabled languages in the backoffice, `og:locale` through ICU likely subtags. Themes: Fluent catalogs (`locales/*.ftl`), `t()`, `format_date` (ICU4X),
native language names; default theme translated (`en`, `fr`). New dependencies: `icu_locale`, `icu_datetime`, `fluent-bundle`, `unic-langid`.
Checked: fmt, clippy, every Rust test, Vitest, admin build. Not checked: real browser (backoffice SEO page), E2E `scenario_settings.py` (updated, not replayed).

## Internationalisation, lot 2 (20/11/2026)
Public URLs per language (`/en/…`, default language without prefix): `site/locale.rs` removes the prefix before routing and scopes the
request (`i18n::scope`); `urls.rs` builders add it back by themselves. Texts in the page language, photo and album translations, `locale` /
`languages` / `seo.alternates` for templates, `hreflang` + switcher in the default theme, sitemap with alternates, per-language feeds,
redirects with prefixes, page cache keyed by language. Checked: fmt, clippy, every Rust test (3 new ones). Not checked: real browser, PostgreSQL.

## Internationalisation, lot 1 (20/11/2026)
Decisions in `docs/I18N.md`: essays and pages have one row per language (`texts.locale`, `texts.source_id`), photos and albums keep their base
columns in the default language with `*_translations` overrides, slugs of texts are unique per language. The public site keeps showing
only the default language until lot 2. Checked: fmt, clippy, every Rust test (2 new ones), Vitest, build. Not checked: migration on PostgreSQL.

## Image loading in the default theme (20/11/2026)
- `picture` macro: `.img-frame` frame + three animated dots (pure CSS, under the image); photo page: space reserved (`width: 100%`, `object-fit: contain`,
  `max-height: 88vh`) instead of `width: auto`, which dropped the height to 0 while loading (layout shift).
- `yarn css:watch` minifies too (same output as `css:build`, checked in CI): a commit made during `watch` no longer fails in CI.

## Set covers (19/11/2026)
Defect found: impossible to choose a set's cover (the button only existed in an album, and a set only shows cards); the set
inspector only showed *chosen* covers ("the first photo is used", wrong for a set); and a private photo (default value at upload)
was used as the cover in the administration but not on the site, without a warning. The server also accepted photos in a set (invisible in the interface).
- **Single** cover rule: `queries::album_cover` (replaces `find_cover` and `public_cover`, which could diverge); `AlbumDetail.cover` + `public_cover_photo_id`.
- A set holds no photos (addition, replacement, upload, type change rejected); its chosen cover must come from its collections (3 levels).
- Backoffice: "Set as cover of the set" in the photo inspector; effective cover, origin and visibility warning in the collection inspector.
- Tests: `api.rs` (`album_detail_exposes_the_effective_and_public_cover`, `sets_hold_collections_and_their_cover_comes_from_them`), `media.rs` (upload to a set), Vitest (`cover.test.ts`),
  browser scenario (Chrome driven through CDP).

## Bundled themes in Tailwind and administration pages as templates (19/11/2026)
- **yarn workspace at the root** (`package.json`, `yarn.lock`, `.yarnrc.yml`): `backoffice` + CSS tools. CI and `Dockerfile` with `yarn install --immutable`;
  Dependabot npm on `/`.
- **Tailwind 4 CSS of the bundled themes**: sources `themes/{default,admin,common}/theme.css`, compiled by `yarn css:build|css:watch` (`themes/index.mjs`)
  to `server/themes/*/assets/style.css`, versioned and checked in CI. The theme stays on disk (`THEME_RELOAD=true`: no restart).
- **Default theme**: Tailwind header, mobile menu without JavaScript (`<details>`), dark mode through `prefers-color-scheme`; components
  (grids, cards, photo, `kura-*` blocks, pagination) in `@layer components`. The partial's `grid` class renamed `photo-grid` (collision with
  the Tailwind utility). Visual redesign: to come (fonts to ship in `assets/`).
- **Administration pages** (login, console, rejection): MiniJinja templates in `{THEMES_DIR}/admin/templates` (`admin/pages.rs`), no more HTML
  in the Rust code; `admin` is a reserved theme name; startup refused if a template is missing or does not compile. Stylesheet served
  under `/admin/assets/style.css?v=…`. "Forgotten password" templates ready, routes to do (e-mail sending).
- `.gitattributes` (LF), `.prettierignore` (MiniJinja templates).

## Maintenance of 16/11/2026: dependencies and tooling
Version upgrades (utoipa 6, minijinja 3, argon2 0.6, Vite 8, Vitest 5, `@solidjs/router` 1.0, jsdom 31, lucide-solid 1.x) and CI repair:
- **yarn 4** for the backoffice (`packageManager`). Since 19/11/2026: yarn workspace at the root, yarn also in CI and in the image
  (`package-lock.json` removed).
- **Rust format**: `rustfmt.toml` with 2 spaces, edition 2024; all code reformatted (the file existed but the code used 4 spaces: `fmt --check` failed).
- **utoipa 6**: empty response descriptions are no longer emitted and the `oneOf` order changes (`null` last). Contract and types regenerated;
  no API change.
- **`docs/openapi.json` in UTF-16** (written by a PowerShell redirect): contract test failing; regenerated as UTF-8. Rule added to `CLAUDE.md`.
- **Optional `.env`**: a `dotenvy::dotenv()?` made the file mandatory, so the Docker image (which has none) could not start.
- **Command line** with `clap` (`api/src/command.rs`): `serve`, `seed`, `create-admin --email [--password]`,
  `set-password --email [--password]`. **Breaking change**: the e-mail is no longer positional (`create-admin me@example.com` → `create-admin --email me@example.com`).
- **Separate contract generator** (17/11/2026): development crate `server/openapi` (`cargo run -p openapi -- --format json|yaml --output …`),
  removed from the server binary. It produces exactly the content expected by the `committed_openapi_file_is_up_to_date` test.
- `vite.config.ts`: `resolve.conditions` without `development` (Solid's development build went to production); `vinxi` removed.
- Default theme: `site.copyright` variable in the footer; `data-title` on text titles (live update in the editor).
