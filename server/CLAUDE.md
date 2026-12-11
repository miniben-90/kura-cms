# server/CLAUDE.md: Rust server rules

Complements the root `CLAUDE.md` (working method, commands, cross-cutting rules). Paths below are relative to `server/`.

## Command line
- `clap` (`api/src/command.rs`); subcommands `serve` (default), `seed`, `create-admin --email E [--password P]`,
  `set-password --email E [--password P]` (`-e`/`-p`; e-mail as an **option**, no longer positional).
  Any new command: a `Commands` variant + its handling in `lib.rs::start`, and the doc updated (`cargo run -- <cmd> --help`).
- **OpenAPI contract**: `openapi` crate (`cargo run -p openapi -- [--format json|yaml] [--output PATH]`, standard output by default).
  It is no longer a server subcommand. Paths are relative to the folder `cargo` is run from (from `server/`: `../docs/openapi.json`). The versioned contract is in two
  formats, `docs/openapi.json` and `docs/openapi.yaml` (the input of `yarn gen:api`), both written and checked by the test below.

## Server conventions
- Handlers: `AppResult<T>` (see `api/src/error.rs`); never `unwrap` outside tests. Error details go to the logs, not to responses.
- One resource = one module in `api/src/routes/`, exposing `routes() -> OpenApiRouter<AppState>` (utoipa-axum), mounted in `routes/mod.rs`.
- Business logic and SeaORM queries in a `service` module of the `api` crate (like the SeaORM example), not in handlers.
- JSON error format: `{ "error": { "code", "message" } }`. The whole API is under `/api`.
- Migrations: one file per change in `migration/src/`, registered in `lib.rs`. Target: PostgreSQL; prefer the SeaORM builder over raw SQL.
- Dependency versions: only in `[workspace.dependencies]` of `Cargo.toml`.
- Tests get their database from `api/tests/db.rs` (`db::migrated()` / `db::empty()`), never `Database::connect` directly: in-memory SQLite
  by default, a fresh PostgreSQL database per test when `TEST_DATABASE_URL` is set (`postgres://kura:kura@127.0.0.1:5432/kura_cms`; CI runs both).
- Integration tests: **one binary** (`api/tests/integration.rs` declares one module per file): a new `tests/<x>.rs` must be added
  there as `mod x;`. Run a part: `cargo test -p api --test integration site::`.
- Baseline security headers are added to every response by `routes::BASELINE_HEADERS` (only when absent): a page with
  stricter needs sets its own. Page numbers are capped by `pagination::MAX_PAGE`.
- **Accept loop**: `api/src/server.rs` (hyper HTTP/1 builder with a timer: header timeout, connection limit, shutdown deadline).
  Do not go back to `axum::serve` (no timer: no header timeout) nor to `hyper_util`'s auto builder (ignores `header_read_timeout`).
- **Timeouts**: `REQUEST_TIMEOUT_SECS` (`routes::request_deadline`, 408) for everything except uploads and `/media`
  (`has_own_deadline`); uploads: idle and total limits in `routes/photos.rs` (`idle()` around every read of the form).
  A visitor's on-demand derivative waits for an image job within `MEDIA_QUEUE_MAX` / `MEDIA_QUEUE_TIMEOUT_SECS` (`media::service::Queue`,
  503 `busy` + `Retry-After`); logged-in users and uploads wait. `MEDIA_CONCURRENCY` defaults to one job per GB of memory (`config::default_media_concurrency`).
- **Database connections**: `api::database` only (`connect`, `pool_options`): bounded pool, acquire timeout, PostgreSQL `statement_timeout`
  (migrations run on their own connection without it), SQL logged at `debug` and slow statements at `warn`. Never `Database::connect(url)` elsewhere
  (tests: `tests/db.rs`).
- **Theme rendering**: `Theme::render` runs within a fuel budget (`THEME_FUEL`) and `MAX_PAGE_BYTES`; never render a theme
  template another way.
- Public site: **MiniJinja** templates (not Tera). API contract: **utoipa** (axum feature) → `openapi-typescript`.
- **Site icon** (`site/icon.rs`, `routes/site_icon.rs`): uploaded via `/api/site/icon` only (`site.icon` refused by the settings API), sizes made at upload,
  SVG refused; default = the theme's `assets/icons/`; `<link>` tags injected into public pages by `site::render`.
- **Site code** (`site.code`, `site/code.rs`): injected by `site::render` into public pages only (never the canvas/preview, which use
  `render_html`, nor the admin pages); writing it needs a session (`routes/settings.rs::guard_code`).
- **Settings**: `docs/SETTINGS.md`; any new known key is declared in `routes/settings.rs::validate_known`.

## API (phase 4)
- **One module per resource** in `api/src/routes/` (`albums`, `photos`, `texts`, `taxonomy`, `settings`, `auth`, `tokens`,
  `health`…), exposing `routes() -> OpenApiRouter<AppState>` mounted in `routes/mod.rs`. Every handler carries a
  `#[utoipa::path(...)]` (tag, params, responses, `security`). Every route is under `/api`.
- **DTOs** in `api/src/dto.rs`: the API never returns a raw entity. Internal fields (`internal_id`, `filename`,
  drafts, `deleted_at`) are reserved to authenticated users (`Viewer`).
- **Visibility: a single place**, `api/src/visibility.rs` (`photo_condition`, `album_condition`, `text_condition`,
  `visible_album_ids`). Every new read handler must use it; never rewrite a visibility filter elsewhere.
  Invisible content answers **404**, never 403 (do not reveal its existence).
- **Extractors**: `Viewer` (read: anonymous, or 401 if credentials are invalid), `EmbedViewer` (resources embedded in public pages, `/media`:
  invalid credentials count as anonymous), `Auth` (write: `auth.require_write()?`), `AppJson<T>` (JSON body, errors in the API format).
- **Lists**: `PageParams` (`page`, `per_page` ≤ 200) → `{ data, meta }` envelope; sort `?sort=field` / `?sort=-field` from an
  allow list (`parse_sort`); case-insensitive search `?q=` (`contains_ci`, `%` and `_` escaped).
- **PATCH**: missing field = unchanged, `null` = cleared (`serde_helpers::double_option`).
- **Slugs**: generated from the title (`slug::resolve`, `-2`, `-3`… suffix), 409 if an explicit slug is already taken.
- **After any route or DTO change**: regenerate the contract and the types.
  ```sh
  cd server && UPDATE_OPENAPI=1 cargo test -p api --test integration committed_openapi   # rewrites ../docs/openapi.json and .yaml
  cd ../backoffice && yarn gen:api           # writes src/api/schema.d.ts
  ```
  The `committed_openapi_file_is_up_to_date` test fails if `docs/openapi.json` is stale (or not UTF-8).
  Equivalent: `cargo run -p openapi -- --output ../docs/openapi.json` from `server/` (never `cargo run -p openapi > file` under PowerShell).
- File uploads (`POST /photos`, multipart) are described in the "Media" section.

## Authentication (phase 3)
- A protected handler takes `auth: Auth` as an argument (`crate::auth::Auth`). Write: `auth.require_write()?`.
  Account and token management: `auth.require_session()?` (an API token cannot manage tokens).
- Sessions: `kura_cms_session` cookie (HttpOnly, SameSite=Lax, `Secure` if `COOKIE_SECURE=true`), 14 days by default
  (`SESSION_TTL_DAYS`). API tokens: `Authorization: Bearer pct_…`. Only the **SHA-256 hash** is stored.
- CSRF: on POST/PUT/PATCH/DELETE with a cookie, the `Origin` header (if present) must match `Host` or `CORS_ORIGIN`.
- Passwords: argon2id only (any other stored format is refused: `set-password`). The argon2 computation always
  goes through the `*_async` variants (`spawn_blocking`).
- An unknown e-mail and a wrong password give the same answer (`invalid_credentials`) and the same computation time.
- **Login**: `auth::service::authenticate` is the **only** password check (API, administration page, current password of
  `PUT /api/me/password`); every attempt goes through `state.throttle` (`auth/throttle.rs`). Do not write a second one.
  Not done yet: reset by e-mail (replaced by `set-password`).
- First account: `ADMIN_PASSWORD='…' cargo run -- create-admin --email me@example.com`. Password, by priority: `--password`,
  `ADMIN_PASSWORD`, first line of standard input. Prefer the last two (`--password` stays in the shell history and the process list).
  Same rule for `set-password --email …`.
  `cargo run -- seed` creates `admin@example.com` / `dev-password-123`: **development only** (a release build refuses `seed`
  without `--dev-account`, `seed::check_allowed`).

## Streaming, page cache, administration pages (phase 6, continued)
- **Large files**: `routes/media.rs::serve_file` always sends as a **stream** (`ReaderStream`, 64 KiB blocks) with `Range`, `If-Range`,
  `ETag`. Never read an original or a derivative in memory to serve it. `parse_range` is tested separately. The theme files
  (`site/assets.rs`) go through it too.
- **Compression** (`compression.rs`): the page cache keeps pages of 1 KB or more **compressed only** (brotli 6 + gzip 6, made on a
  blocking thread before the miss is answered, so the next request is a hit) and replays the encoding the client prefers
  (`Vary: Accept-Encoding`; identity = the gzip copy decompressed). Everything else: tower-http `CompressionLayer` (level 4), never
  images, fonts, zip/gzip, `application/octet-stream`, ranges, or a response that already has a `Content-Encoding`. A compressed
  response gets a weak ETag (`W/`); every `If-None-Match` comparison ignores `W/`. A new binary content type that must not be
  compressed goes into `compression::layer`.
- **Uploads**: `routes/photos.rs::read_upload` writes to disk as data arrives; the temporary file is a `TmpFile` (deleted on
  drop, **including when the request is aborted**); every text field goes through `read_text` (capped). Do not reintroduce `field.text()`.
- **Page cache** (`site/cache.rs`): middleware on the whole router. **Every new API write under `/api` already invalidates the cache**
  (successful POST/PUT/PATCH/DELETE, except `/api/sessions`, `/api/tokens`, `/api/me/password`; `PATCH /api/me` does, the public name being the photo credit). A new write **outside `/api`** that changes what the
  public sees must call `state.page_cache.invalidate_all()`. Tests that modify the database **directly** must leave the cache disabled
  (`Config::for_tests`: TTL 0). 404 responses go to a separate, smaller cache (`PageCache::missing`): they must never evict real pages.
  Every minute (`api::start`), `PageCache::sweep` drops expired entries, then `media::memory::release_free_memory` returns the
  freed memory (moka only cleans on use, and glibc kept it: a crawled then idle server never came back down).
- **Administration pages** (`admin/`): rendered server-side from **MiniJinja templates on disk** (`{THEMES_DIR}/admin/templates`, `admin/pages.rs`;
  never HTML in Rust code), **without JavaScript nor inline style** (CSP `default-src 'none'`), CSRF token on every `POST`, automatic escaping
  (never `|safe` on user input), validated `next` (`safe_next`). `admin` is a **reserved** theme name (`theme::ADMIN_PAGES_DIR`). Reference: `docs/ADMIN.md`.
  Texts through `t()` (`admin/locales/*.ftl`), also the server messages (`Lang::t`); language: `?lng=` → `kura_lang` cookie → `Accept-Language` → `en`.
- Variables: `PAGE_CACHE_TTL_SECS`, `PAGE_CACHE_MAX_MB`, `TRUST_PROXY`.

## Public site and themes (phase 6)
Reference: `docs/THEMES.md` (data contract, functions, security) and `docs/URLS.md`.
- Code: `api/src/theme/` (engine: manifest, inheritance, settings, MiniJinja functions) and `api/src/site/`: `mod.rs` (routes only),
  `context.rs` (`Common`: site, language, theme and settings of a page; `Seo`, language versions; `theme_text`), `render.rs` (theme
  rendering, HTML response and CSP hashes, editor canvas, 404, redirects), `content.rs` (visible content, pagination, translations in
  the page language, featured), pages by type (`photo_pages.rs`, `album_pages.rs`, `text_pages.rs`, `taxonomy_pages.rs`),
  `assets.rs` (theme files), `views.rs` (template objects + pagination), `seo.rs` (sitemap, robots, Atom feeds), `cache.rs`,
  `locale.rs`, `code.rs`, `icon.rs`. Bundled theme: `themes/default/`.
- **The data contract is versioned** (`theme::API_VERSION`). Renaming/removing a template variable is a
  breaking change: bump the version and document it in `docs/THEMES.md`. Adding a variable is compatible.
- A public page **never uses `Viewer::Authenticated`** (`Viewer::Anonymous` everywhere): same pages for everyone.
- Any new page: query with `photo_condition/album_condition/text_condition(Anonymous)`, `missing()` for missing
  content (possible redirect then real 404), `Seo { canonical, … }` with an absolute URL, test in `api/tests/site.rs`.
- Templates never write URLs by hand (`url_for`, `image_url`, `srcset`, `asset`).
- Do **not** embed the theme in the binary; `THEMES_DIR` (default `./themes`, hence `server/themes` when run from `server/`).
- Environment variables: `THEMES_DIR`, `THEME_RELOAD=true` (developing a theme), `PUBLIC_URL` (canonical links, sitemap, feed).
- Inspecting the rendering: `DUMP_DIR=/tmp/pages cargo test -p api --test integration dump_pages`.

### Front-office themes (principle)
See "Theme principles" in `docs/ROADMAP.md`. Rules to follow whenever the public site is touched:
- A theme is a `themes/<name>/` folder (`theme.toml` manifest, `settings.schema.json`, `templates/`, `assets/`).
- The core contains no presentation HTML: everything lives in themes on disk (`themes/default` included). **Nothing is embedded in the binary** (no `include_dir`/`rust-embed` for themes).
- Themes folder: `THEMES_DIR` (default `./themes`), one folder for `default`, `admin` and the installed themes, never inside
  `STORAGE_DIR`. `BUNDLED_THEMES_DIR` (Docker image, source installs) is copied into it at startup. The server must refuse to start if
  `themes/default` is missing. Tests that install a theme use a temporary `THEMES_DIR` (never the repository).
- Zip installation: validate the manifest, guard against *zip slip*, refuse symbolic links, limit size and file count, extract into a temporary folder then move atomically. Never overwrite `default`. Marketplace: later, do not anticipate it in the code.
- Rendering context = versioned contract (`api_version`): any breaking change bumps the version.
- File resolution: active theme → parent theme → default theme. Validate every path (no `..`).
- Templates never write an image URL by hand: they go through `image_url` / `srcset`.

## URLs and redirects (phase 6, start)
Reference: `docs/URLS.md`. **Every public URL is built with `api/src/urls.rs`** (`urls::photo(slug)`, `urls::album`, …): never
`format!("/photos/{}")` elsewhere.
- Canonical = without a trailing slash; other forms redirect with 301, in a single hop, query kept.
- The router has a **public fallback** (`routes/mod.rs::public_fallback`): `redirects` table →
  trailing slash normalization → 404. Themes, for their `/photos/{slug}` etc. routes, must call
  `redirects::resolve` before answering 404 (a renamed slug must not break).
- Changing the slug of a photo, an album or a text calls `redirects::record_move` (already done in the `PATCH`es):
  any new route that changes a slug must do the same.
- A page (`TextKind::Page`) is at the root: reject the slugs of `urls::is_reserved`.
- Never redirect non-public content (`photo_condition(Anonymous)`): 404.

## Texts: block editor (server side)
Reference: `docs/TEXTS.md`. A text is a **JSON block document** (`texts.draft`) edited in the page of the active theme (canvas in an `<iframe>`).
- **The server produces all published HTML** (`api/src/blocks/`); never accept nor store client HTML as published content. Rich text cleaned by **ammonia** (allow list), plain fields without tags, URLs `http(s)`/`mailto:`/`/path`/`#anchor`.
- A single rendering (`render_body`, `Mode::Published` or `Mode::Edit`) for the canvas and the publication. Only `kura-*` classes: **no inline style**.
- `content_html` = published HTML (never from the client); `content` = fallback Markdown (`to_markdown(doc, photos)`: only includes a caption if the photo is visible, otherwise a private photo leaks). `PATCH content` empties `content_html`.
- Publication renders with `Viewer::Anonymous`; canvas/preview with `Viewer::Authenticated`. Theme templates use `{{ text.body|safe }}`.
- Canvas (`GET /api/texts/{id}/canvas`): CSP without `unsafe-inline`; the theme's inline `<style>` are allowed by **SHA-256 hash**; `frame-ancestors 'self'`.
  The scripts that run in it and the dialogue with the editor: `backoffice/CLAUDE.md`.

## Internationalisation
Reference: `docs/I18N.md`. Languages: `i18n::Languages::load` (`site.language` default, `site.languages` enabled; codes checked by `i18n::is_valid_locale`).
- Essays/pages: one row per language (`texts.locale`, `texts.source_id` = original); text slugs unique **per language** (`slug::resolve_in`).
- Photos/albums: base columns = default language; `photo_translations` / `album_translations` override per language (`routes/translations.rs`).
- New content only in an enabled language. Public URLs: default language without prefix, others `/en/…`; `site/locale.rs` removes the
  prefix **before routing** and scopes the request (`i18n::scope`): **always build page URLs with `urls.rs`** (they add the prefix themselves);
  for another language use `i18n::sync_scope`. A public page queries texts in the page language and calls `translate_photos` / `translate_albums`.
- Catalogs: **Fluent** (`themes/<name>/locales/<code>.ftl`, `t("key")` in templates; never hard-code an interface text in a bundled theme);
  dates: **ICU** (`|format_date`, ICU4X server side; `Intl` in the browser). SEO texts: `site.seo` per language (`i18n::SiteSeo`).

## Trash and covers
- Photos and albums: **soft** delete (`deleted_at`); the trash (`/api/trash`, `TrashScreen`) restores, deletes permanently or empties. Texts have no soft delete.
- **Album cover**: chosen (`album_covers`) if visible, otherwise the album's first photo (according to its sort), otherwise that of the first visible child (`COVER_DEPTH` = 3 levels).
  **A single rule**: `queries::album_covers(db, albums, viewer, depth)` (a list, a fixed number of queries) and `queries::album_cover` (one album: the same
  function with a list of one); administration: `Viewer::Authenticated`, site: `Viewer::Anonymous`; never write a second one. Lists never call it per album
  (nor count per album: `queries::photo_counts`, `queries::child_counts`); `tests/album_queries.rs` checks that the number of queries does not grow.
  `AlbumDetail` exposes `cover` (photo, `source` chosen|own|child, `album_id`) and `public_cover_photo_id` (what the site shows; the inspector warns if it differs).
- **A set never holds photos** (`routes/albums.rs::ensure_holds_photos`: addition, replacement, upload with `album_id`, and type change through `PATCH`).
  Its cover is chosen among the photos of its collections (3 levels, checked by `PUT /albums/{id}/covers`).

## Media (phase 5)
Code in `api/src/media/`; routes in `routes/media.rs` (`/media/...`) and `routes/photos.rs` (upload, EXIF).
- `mod.rs`: `Preset`, `Variant` (`medium.jpg`, `small-crop@2x.webp`), `SourceKind` (detection; **a RAW is identified by its
  extension before the magic bytes**, since most are TIFFs), `MediaUrls`.
- `processor.rs`: `ImageProcessor` trait + `NativeProcessor`. A single decoding produces every requested variant.
  **Blocking** operation: always through `spawn_blocking` and under the `Media` semaphore (`MEDIA_CONCURRENCY`).
  A new image job outside `render` / `Media::blocking` holds a `media::memory::ImageJob` (the last one to end returns the freed
  memory to the system: glibc kept hundreds of MB otherwise; `docs/HISTORY.md`, "Memory after image jobs").
- **Master** (`MASTER_NAME` = `master.jpg` in the derivative cache, `MASTER_BOX` = 2048): an original larger than 2048 px gets a working
  copy (sRGB, upright, JPEG q95 4:4:4) at upload, or on the first miss for older photos. `Media::derivative` cuts every variant the
  master covers (`processor::master_covers`: every `srcset` preset) from it, planned on the original's size (`RenderOptions::source_size`)
  so the dimensions stay those of `fit_dims`; only the largest variants (`xlarge@2x`, `huge@2x`, large square crops) decode the original.
  An unreadable master falls back to the original, which writes a new one. Not a `Variant` name: never served.
- `storage.rs`: `Storage` trait + `LocalStorage` (`originals/aa/bb/<id>/<name>`, `cache/images/…`, `tmp/`). Derivative writes
  are **atomic**; ids and names validated against path traversal.
- `service.rs`: `Media::ingest` (upload), `Media::derivative` (get or produce), quality settings, `FocalPoint`.
- `metadata.rs`: EXIF (`kamadak-exif`) and IPTC (custom JPEG parser); `metadata::testing` builds test JPEGs.
- `raw.rs`: embedded JPEG preview of RAW files and JPEG completeness check.
Rules:
- Never write an image URL by hand: use `PhotoDto.urls` / `webp_urls` (or `Media::urls`).
- A new output format or size goes through `Variant`/`Preset`, never free parameters
  (otherwise anyone could fill the disk cache).
- Uploads are read **as a stream** to `tmp/` (never in memory) and `tmp/` is cleaned on failure.
- Changing the focal point or replacing the original → `purge_derivatives` + new `file_modified_at` value.
- **Compilation**: the `dev` profile optimizes dependencies (level 3) and the `api` crate (level 1); without it,
  resizing a 24 MP photo takes ~4 s instead of ~0.3 s. Do not remove these lines from `Cargo.toml`.
- The duration of each step is logged: `RUST_LOG=warn,media=debug`.

## Database and entities
- **Migrations** (`migration/src/`) are the source of truth of the schema; entities (`entity/src/`) derive from them.
- After a migration change, regenerate the entities into a temporary folder then port the differences by hand
  (current entities are edited: typed enums `entity::enums`, `password_hash` never serialized, `parent` relation of albums):
  `sea-orm-cli generate entity -u $DATABASE_URL -o /tmp/entities --entity-format dense --with-serde both --lib`
- Sample data: `cargo run -- seed` (idempotent). It lives in `api/src/seed.rs` and is also used by tests (`api/tests/data_model.rs`).
  `seed --photos N` (at most 10,000) adds N public photos in the album "Lot de test" (rows only, no image files): paging and the smoke scenario.
- To test on a real PostgreSQL: `docker compose up -d db`, `cd server && cargo run -p migration -- up`.

## Values kept from Koken
- Visibility 0/1/2 = public/unlisted/private; `album_type` 0/1/2 = standard/smart/set; text kind 0/1 = essay/page.
- `focal_point` is JSON `{"x":50,"y":50}` (percentages). Passwords: argon2id only (any other format is refused).

## Development environment: pitfalls
- Disk space fills up fast with the optimized profiles (`target/` > 5 GB). `cargo clean -p api` frees most of it.
- Useful logs: `RUST_LOG=info,api=debug,media=debug,tower_http=debug` (add `sqlx=debug` for every SQL statement).
- A full Rust test build takes several GB (`target/`). If `linking with cc failed` or `No space left on device`
  appears, free space (`cargo clean`) before looking for a bug in the code.
