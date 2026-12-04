# CLAUDE.md: instructions for Claude Code

Project: **kura-cms**, a rewrite of Koken (PHP CMS for photographers) in Rust + SolidJS.
First read `docs/ROADMAP.md` (status and decisions), then `docs/DATA_MODEL.md`, and the doc of the domain you touch
(`BACKOFFICE.md`, `TEXTS.md`, `THEMES.md`, `URLS.md`, `SETTINGS.md`, `ADMIN.md`, `DEPLOY.md`, `I18N.md`).

**Rules by folder** (loaded when you work there; read them before touching that code):
- [`server/CLAUDE.md`](server/CLAUDE.md): Rust server: API, visibility, auth, media, public site and themes, database.
- [`backoffice/CLAUDE.md`](backoffice/CLAUDE.md): SolidJS 2 administration: Solid 2 rules, queries, drag and drop, browser checks.

## Working method
- **Check before saying it is done**: compile, run the tests, and for the interface play a scenario in a real browser. Do not deliver unexecuted code without saying so.
- After a fix, rerun the relevant suite **and** `cargo fmt --all --check` / `clippy -D warnings` (CI requires them).
- Update the domain doc at the end of each piece of work, the status block of `docs/ROADMAP.md` if it changes, and add a dated
  section at the top of `docs/HISTORY.md` (what, why, how it was checked).
- A security or visibility defect (private content leaking, unsanitized HTML) is blocking: write a test that catches it.
- The user develops on **Windows / VS Code**: prefer portable commands (`cargo`, `yarn`), no mandatory bash scripts outside `e2e/` and CI.
  **Never use a PowerShell `>` redirect to write a versioned file** (it writes UTF-16: `docs/openapi.json` was broken that way): use the command's output option.

## Language
**Everything is in English**: code, identifiers, comments, docs, commit messages, interfaces (backoffice, admin pages, default theme), server messages.
Reply to the user in **English** too. Sample data (`seed.rs`, `backoffice/e2e/seed.py`) and accent/typography test fixtures stay in French on purpose.

## Structure
- `server/`: Cargo workspace (edition 2024). Crates: `api` (axum, routes, state, config, errors), `entity`, `migration`,
  `openapi` (**development** binary that writes the contract; not in the image). Root binary `kura-cms-server` → `api::start()`.
- `backoffice/`: SolidJS + Vite + TypeScript. The Vite proxy sends `/api` to `127.0.0.1:8080`.
- `themes/`: Tailwind sources of the bundled themes; their templates live in `server/themes/`.
- `docs/`: design docs (for developers); `Documentation/`: installation and operation guide (for administrators).

## Commands
```sh
docker compose up -d db && cp server/.env.example server/.env   # .env optional: environment variables otherwise
cd server && cargo run                       # API :8080 (= cargo run -- serve; help: cargo run -- --help)
cd server && cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
yarn install && yarn css:watch                # at the root: dependencies + theme CSS continuously
cd backoffice && yarn dev                     # admin :5173
cd backoffice && yarn lint && yarn format:check && yarn test && yarn build   # ESLint, Prettier, Vitest; typecheck + build
```

- **Pre-commit hook** (husky + lint-staged, `lint-staged.config.mjs`, installed by `yarn install` at the root): ESLint `--fix` + Prettier on staged
  `backoffice/` files, `rustfmt` on staged `.rs` files; fixes are re-staged. Clippy and the tests stay in CI. `--no-verify` only in an emergency.
- **yarn 4 everywhere** (`packageManager`, through corepack; the global yarn 1 does not work): **workspace at the root** (`package.json`, single `yarn.lock`,
  `.yarnrc.yml`) with `backoffice` and the CSS tools. CI and `Dockerfile`: `yarn install --immutable` (no `package-lock.json`).
- **CSS of the bundled themes**: Tailwind sources in `themes/{default,admin,common}/theme.css` → `server/themes/*/assets/style.css` (**versioned**) by
  `yarn css:build` (at the root; `yarn css:watch` in dev). After any change to a template or a `theme.css`: `yarn css:build` (CI checks the diff).
  Never run Prettier on MiniJinja templates (`.prettierignore`).
- **Rust format**: `server/rustfmt.toml` (**2-space** indentation, edition 2024). Do not reformat by hand with 4 spaces.
- **API contract**: after any route or DTO change, regenerate `docs/openapi.json` and `docs/openapi.yaml` then the TypeScript types (commands in `server/CLAUDE.md`, "API").
- `.env` is **optional** (`dotenvy`, loaded if present): in production (Docker), everything goes through environment variables.
- Dev: `cargo run` (:8080) then `yarn dev` (:5173/admin/), log in first on :8080.

## Cross-cutting rules (server and administration)
- **Visibility**: a single place, `server/api/src/visibility.rs`; invisible content answers **404**, never 403. A public page never uses
  `Viewer::Authenticated`.
- **Published HTML is produced by the server only** (`api/src/blocks/`, ammonia allow list); never accept nor store client HTML as published content.
- **No inline script or style** in the administration (CSP `default-src 'none'; script-src 'self'; style-src 'self'`) nor in the admin pages.
- **Every public URL** is built by `server/api/src/urls.rs`; templates use `url_for`, `image_url`, `srcset`, `asset`.

## License
kura-cms is **AGPL-3.0-or-later** (`LICENSE`; `license` field of the Cargo workspace and the `package.json` files). Third-party licenses:
generated by `scripts/third-party-licenses.mjs` in the `licenses` stage of the `Dockerfile` (→ `/app/licenses/third-party`), **not versioned**
(`yarn licenses` writes it locally to `THIRD_PARTY_LICENSES/`, ignored by git). A new dependency must have an AGPL-compatible license (`server/deny.toml` allow list).
`SOURCE_URL` (optional) is shown on Settings → System (AGPL section 13).

## CI and deployment
Reference: `docs/DEPLOY.md`. `.github/workflows/ci.yml` (fmt, clippy `-D warnings`, tests on SQLite **and PostgreSQL**, minimum Rust version
(`rust-version`) check, API types up to date, admin build, amd64 and arm64 images on PRs; called first by `release.yml`, so nothing is published if it fails), `audit.yml`
(cargo-deny + `yarn npm audit`; advisories **warn**, only CVSS >= 9.0 fails; weekly; policy `server/deny.toml`) and `release.yml` (tag `v*` → GHCR + Docker Hub, **amd64 + arm64**: one native runner each, then a multi-arch manifest).
Fix an advisory by upgrading, never by downgrading; keep the workspace `rust-version` equal to the real minimum of the locked dependencies
(the `msrv` CI job checks the workspace builds with it). `Dockerfile` at the root, `docker-compose.prod.yml`. CI also runs every end-to-end scenario (`e2e`: `backoffice/e2e/run.py`, Chromium and Firefox).

## Status
Phases 0 to 6 done (6f, theme installation by zip: MVP done 03/12/2026). Phase 7 (backoffice): Library, drag and drop, settings, Site (themes, redirects),
trash, Texts (block editor) and covers done. Clean installation only: no migration from Koken (decided on 26/11/2026).
Status: the "Status" block of `docs/ROADMAP.md` (the source of truth); history: `docs/HISTORY.md` (newest first). Before coding a phase,
reread the matching roadmap section and update it at the end.
