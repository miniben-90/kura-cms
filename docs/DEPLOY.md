# Continuous integration, Docker image and deployment

## Continuous integration (`.github/workflows/ci.yml`)
On every pull request; on pushes to `main` and `v*` tags, it runs as the first job of `release.yml` (`workflow_call`):
nothing is published unless it passes.

| Job | Content |
|---|---|
| `server` | `cargo fmt --check`, `cargo clippy -D warnings`, `cargo test --workspace --locked`. Tests use **in-memory SQLite**. They also check that `docs/openapi.json` and `docs/openapi.yaml` are up to date. |
| `server-postgres` | the same `cargo test --workspace` on a **PostgreSQL 18** service (`TEST_DATABASE_URL`): every test gets its own `kura_test_*` database (`api/tests/db.rs`). |
| `msrv` | `cargo +<rust-version> check --workspace --all-targets --locked`, with the `rust-version` read from `server/Cargo.toml`: the declared minimum really builds. |
| `backoffice` | `yarn install --immutable` (yarn 4 through corepack, root workspace), regeneration of `schema.d.ts` + `git diff --exit-code` (API types up to date), `yarn css:build` + `git diff --exit-code -- server/themes` (CSS of the bundled themes up to date), Vitest tests, build. |
| `e2e` | the administration in a real browser: administration built with `SOLID_DEV=1`, debug server, then `backoffice/e2e/run.py` runs the 12 scenarios, each against a throwaway server of its own (SQLite, seeded copy of its data set), with Playwright's Chromium and the runner's Firefox (Python packages pinned in `backoffice/e2e/requirements.txt`). Fails on any failed check; prints the output and server log of the failed scenarios. |
| `docker` | pull requests only, after the other jobs: builds the **linux/amd64** and **linux/arm64** images, each on a native runner (matrix), without publishing them (validates the `Dockerfile`, including the generation of the third-party licenses). |

Before pushing: `cd server && cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace`, then `cd backoffice && yarn test && yarn build`.
If the API changes: `UPDATE_OPENAPI=1 cargo test -p api --test integration committed_openapi` then `yarn gen:api`.

**yarn everywhere**: a single `yarn.lock` at the root (workspace: `backoffice` + theme CSS tools), `yarn install --immutable` in CI and in the image.
If a dependency changes, commit `yarn.lock` (otherwise `--immutable` fails). If a template or a `themes/*/theme.css` changes: `yarn css:build` and commit
`server/themes/*/assets/style.css`.

`docs/openapi.json` and `docs/openapi.yaml` must stay **UTF-8**: under PowerShell, do not write it with `>` (UTF-16); use `UPDATE_OPENAPI=1 cargo test …` or
`cargo run -p openapi -- --output ../docs/openapi.json` (from `server/`; development crate, see `server/openapi/README.md`).
The image only contains `kura-cms-server` (`cargo build -p kura-cms-server`): the contract generator is not in it.

## Dependency audit (`.github/workflows/audit.yml`)
On every pull request, every push to `main`, **every Monday** (a new advisory can appear without any change here) and on demand.
**Policy: advisories are warnings; the job fails only for a vulnerability scored CVSS >= 9.0 (critical).**

| Job | Content |
|---|---|
| `rust` | `cargo deny check -W vulnerability -W unmaintained -W unsound -W yanked` (policy: `server/deny.toml`): **licenses** (permissive allow list), **sources** (crates.io only) and **bans** (wildcards) are errors; RustSec advisories and duplicate versions are warnings. Then `cargo deny --format json check advisories` → `.github/scripts/advisory_gate.py` scores each CVSS vector (3.x and 4.0, `cvss` package, pinned): error (job fails) at 9.0 or more, GitHub warning otherwise or without a score. |
| `npm` | `yarn npm audit --all --recursive` (every advisory, warning only), then `--severity critical` (fails: npm "critical" = CVSS 9.0 or more). |

Locally (from `server/`): `cargo binstall cargo-deny` (or `cargo install --locked cargo-deny`), then
`cargo deny check -W vulnerability -W unmaintained -W unsound -W yanked`; at the root: `yarn npm audit --all --recursive`.
Fix an advisory by **upgrading** (`cargo update -p <crate>`), never by downgrading. An advisory accepted on purpose goes into
`[advisories] ignore` of `deny.toml` with its reason and a review date. A new license: add it to the allow list only if it is permissive.
`rust-version` (workspace) must stay the real minimum of the locked dependencies (1.94 on 22/11/2026, checked again on 27/11/2026): a lower value makes the
resolver hold back fixed versions (`ctutils` was blocked that way) or even downgrade crates. The `msrv` CI job fails if the declared version no longer
builds the workspace (raise it then, with the reason).
State on 22/11/2026: `ctutils` (RUSTSEC-2026-0385) and bundled SQLite (`libsqlite3-sys` 0.40, RUSTSEC-2026-0459) fixed; `chrono` is
flagged unmaintained (RUSTSEC-2026-0543, no replacement release; warning only, used through SeaORM).

> Every end-to-end scenario runs in CI (`e2e`); locally: `python backoffice/e2e/run.py` (`backoffice/e2e/README.md`).

## Image (`Dockerfile`, at the root)
Four stages: administration (Node 26, yarn through corepack, installed from npm since Node 25 no longer ships it; also copies `themes/common`, imported by the backoffice) → server (`cargo build --release --locked`)
→ licenses (`scripts/third-party-licenses.mjs --out /licenses`, with the Node binary and `node_modules` of the first stage and the cargo registry cache)
→ `debian:bookworm-slim` image with the binary, the bundled themes (`/app/themes`, `BUNDLED_THEMES_DIR`, copied into `/themes` at
startup) and the administration (`/app/admin`).
Non-root user (uid 10001), `/data` volume (originals and cache), `/themes` volume (`THEMES_DIR`: `default` and the themes installed from the administration), `HEALTHCHECK` on `/api/health` (from inside the container: local, so allowed without `HEALTH_PUBLIC`), port 8080.
Licenses in `/app/licenses` (`LICENSE` = AGPL-3.0-or-later; `third-party/` = `README.md` index + `texts/`, each distinct license text once), OCI label `org.opencontainers.image.licenses`.
The third-party list is **not versioned**: it is rebuilt with the image, so a dependency update (Dependabot included) needs no extra step.
License compatibility itself is enforced by `cargo deny check licenses` (`audit.yml`, `server/deny.toml`).

**Pinning** (since 27/11/2026): every GitHub Action is pinned by commit SHA with its version in a comment (`@<sha> # v7.0.1`), and the
`Dockerfile` base images by digest (`node:22-bookworm-slim@sha256:…`): a moved tag cannot change what CI runs or what the image contains.
Dependabot (`.github/dependabot.yml`, `github-actions` and `docker`) proposes the updates every week; review them like code.
`dtolnay/rust-toolchain` has no version tags: it is pinned to a `master` commit and updated by hand (resolve with
`git ls-remote https://github.com/dtolnay/rust-toolchain refs/heads/master`). The `cvss` package of `audit.yml` is pinned too.

**PostgreSQL**: a major tag (`postgres:18`, since 01/12/2026), the same in `docker-compose.yml`, `docker-compose.prod.yml` and the
`server-postgres` CI job, so the tests run on the deployed version; minor releases arrive with `docker compose pull`. Changing the major
version is a decision, never a Dependabot update: an existing volume needs a dump and restore (`Documentation/06-operations.md`,
"Upgrading PostgreSQL"). Since 18 the image mounts its volume on `/var/lib/postgresql` (data in `18/docker`), no longer `…/data`.

The server reads a `.env` file if it exists (development); it is **not** copied into the image (`.dockerignore`, which also excludes `server/storage`: the uploads of a development server): in production, everything goes through
environment variables. Useful variables (all read by the server, see `server/api/src/config.rs`): `DATABASE_URL` (required), `PUBLIC_URL`, `COOKIE_SECURE`, `TRUST_PROXY`, `HEALTH_PUBLIC`,
`MAX_UPLOAD_MB`, `SESSION_TTL_DAYS`, `PAGE_CACHE_TTL_SECS`, `PAGE_CACHE_MAX_MB`, `THEME_RELOAD`, `RUST_LOG`; image jobs and database pool:
`MEDIA_CONCURRENCY`, `MEDIA_QUEUE_*`, `DB_*` (full list: `Documentation/04-configuration.md`).

Limits and timeouts (defaults fit a single instance; `server/api/src/server.rs`, `routes/mod.rs::request_deadline`, `routes/photos.rs`):

| Variable | Default | Effect |
|---|---|---|
| `HEADER_READ_TIMEOUT_SECS` | 30 | a client must send its request headers in time, otherwise the connection is closed ("slowloris") |
| `MAX_CONNECTIONS` | 1024 | simultaneous connections; extra ones wait in the system backlog |
| `REQUEST_TIMEOUT_SECS` | 30 | time to answer a request (408 `request_timeout`); `0` = none. **Uploads and `/media` are exempt** |
| `UPLOAD_IDLE_TIMEOUT_SECS` | 60 | an upload that sends nothing for this long is aborted (408), its temporary file deleted |
| `UPLOAD_MAX_SECS` | 1800 | longest upload, even if data keeps arriving (408) |
| `SHUTDOWN_GRACE_SECS` | 30 | on stop (SIGTERM, Ctrl+C), time left to open connections before closing them |
| `THEME_FUEL` | 1000000 | rendering budget of a theme page (`docs/THEMES.md`, "Security") |

Behind a slow link, raise `UPLOAD_IDLE_TIMEOUT_SECS` rather than `REQUEST_TIMEOUT_SECS`. A reverse proxy has its own timeouts
(e.g. nginx `client_body_timeout`, `proxy_read_timeout`): keep them at least as long as these.

Local build: `docker build -t kura-cms .` (for the machine's architecture; another one: `--platform linux/arm64`, through QEMU, slow).

## Release (`.github/workflows/release.yml`)
- Tag `vX.Y.Z`: image published on **GHCR** (`ghcr.io/<owner>/kura-cms`) and **Docker Hub** (`<user>/kura-cms`) with the tags `X.Y.Z`, `X.Y`, `latest`, then GitHub release (generated notes).
- Push to `main`: `edge` image on both registries.
- The `ci` job (the whole `ci.yml`) runs first; the image job `needs` it, so a failing test never publishes an image.
- **linux/amd64 and linux/arm64** (since 04/12/2026), without emulation: the `image` job is a matrix, one native runner per
  architecture (`ubuntu-24.04`, `ubuntu-24.04-arm`); each pushes its image **by digest only** (no tag) to both registries and
  uploads the digest as an artifact. The `manifest` job then creates, per registry, one manifest list per tag
  (`docker buildx imagetools create`), so `docker pull` picks the right architecture. The GitHub release `needs` it.
  Build cache: `type=gha`, one scope per architecture (`image-linux-amd64`, `image-linux-arm64`), shared with the `docker` job of `ci.yml`.
  The untagged per-architecture images are visible in the GHCR package (normal for multi-arch images).
- Secrets to create in the repository: `DOCKERHUB_USERNAME`, `DOCKERHUB_TOKEN` (Docker Hub access token with write access). GHCR uses `GITHUB_TOKEN` (no setup); the package is private at its first publication: make it public in the package settings if needed.

Publishing a version: `git tag v0.1.0 && git push origin v0.1.0`.

## Deployment (`docker-compose.prod.yml`)
```sh
cp .env.prod.example .env      # POSTGRES_PASSWORD, PUBLIC_URL, KURA_IMAGE…
docker compose -f docker-compose.prod.yml up -d
docker compose -f docker-compose.prod.yml exec app kura-cms-server create-admin --email me@example.com   # password asked on standard input
```
Forgotten password: `… exec app kura-cms-server set-password --email me@example.com`. Avoid `--password` (visible in the history and the process list);
`exec -e ADMIN_PASSWORD=… app …` is the non-interactive alternative. Help: `kura-cms-server --help`, `kura-cms-server <command> --help`.
Migrations are applied at startup. Put an HTTPS reverse proxy in front of port 8080 (`COOKIE_SECURE=true`, `TRUST_PROXY=true` by default in this compose file).
Backup: the database (`pg_dump`), the `storage` volume and the `themes` volume.

## HTTPS without a reverse proxy (`api/src/tls.rs`, 03/12/2026)
For a server exposed directly. `TLS_CERT` + `TLS_KEY` (PEM, reloaded within 5 minutes of a change, a broken new pair is ignored)
or `TLS_DOMAINS` (Let's Encrypt through `rustls-acme`, TLS-ALPN-01 challenge on the HTTPS port itself, which must be port 443
publicly; cache `TLS_ACME_CACHE`, default `STORAGE_DIR/tls`). rustls on `ring` (no `aws-lc`, so no C toolchain beyond ring's).
ALPN offers only `http/1.1` (the accept loop is HTTP/1); the handshake must end within `HEADER_READ_TIMEOUT_SECS`.
`HTTP_REDIRECT_PORT`: a second plain listener answering 308 to `PUBLIC_URL` (or the requested host on the HTTPS port).
`HSTS_MAX_AGE` / `HSTS_INCLUDE_SUBDOMAINS`: header added by `routes::hsts` on HTTPS responses only (native, or
`X-Forwarded-Proto: https` with `TRUST_PROXY`), so it also works behind a proxy that does not add it. `COOKIE_SECURE` defaults to
true with native HTTPS; public URLs derived from the request use `https`. Misconfigurations stop the startup with a message
(`config::tls_source`). The image's `HEALTHCHECK` tries plain HTTP, then HTTPS with `-k`. Tests: `tests/tls.rs` (real handshake
with a self-signed certificate, ALPN, HSTS only over HTTPS, stalled handshake cut, redirect, broken pair) and `tls.rs` (reload).
Let's Encrypt itself is not exercised by the tests (it needs a public domain).

## Dependabot
`.github/dependabot.yml`: cargo, npm, GitHub actions and Docker, every week, minor updates grouped.
