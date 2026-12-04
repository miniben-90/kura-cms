# 7. Development setup

This page is for working on kura-cms itself (server, administration, themes). The project conventions are in `CLAUDE.md`
and the design documents in `docs/`.

## Tools

| Tool | Version | Notes |
| --- | --- | --- |
| Rust | 1.94+ (`rustup`) | with `rustfmt` and `clippy` |
| Node.js | 22 | `corepack enable` once: the repository uses **yarn 4** (the global yarn 1 does not work) |
| Docker | any recent | for the development PostgreSQL |
| Python 3 + Playwright | optional | browser scenarios in `backoffice/e2e/` |

Everything works on Windows (VS Code, Git Bash or PowerShell), Linux and macOS.

On Windows, never write a versioned file with a PowerShell `>` redirect (it writes UTF-16): use the command's own output option.

## First start

```sh
docker compose up -d db                           # PostgreSQL 18 on 127.0.0.1:5432 (kura / kura / kura_cms)
cp server/.env.example server/.env                # optional: environment variables work too
yarn install                                      # at the root: backoffice + CSS tools + pre-commit hook

cd server
cargo run -- seed                                 # sample data, account admin@example.com / dev-password-123
cargo run                                         # API and public site on http://localhost:8080
```

A development volume created before December 2026 holds PostgreSQL 17 data, which `postgres:18` refuses to start on. Development data
is disposable: `docker compose down -v` deletes the volume, then start again and reseed (`cargo run -- seed`). To keep it instead, follow
[Upgrading PostgreSQL](06-operations.md#upgrading-postgresql-docker) with `docker-compose.yml`.

In a second terminal:

```sh
cd backoffice
yarn dev                                          # administration on http://localhost:5173/admin/
```

Log in once on <http://localhost:8080/admin/login>, then use <http://localhost:5173/admin/>: the Vite server forwards `/api`
to port 8080. Set `CORS_ORIGIN=http://localhost:5173` in `server/.env` if the browser reports a cross-origin error.

To work on a theme, in a third terminal at the root: `yarn css:watch`, and start the server with `THEME_RELOAD=true`.

The first `cargo run` compiles for several minutes; dependencies are optimized even in debug builds (image resizing would be
far too slow otherwise). `server/target/` grows to several GB: `cargo clean -p api` frees most of it.

## Checks (as in CI)

```sh
cd server
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

cd ../backoffice
yarn lint && yarn format:check && yarn test && yarn build

cd ..
yarn css:build                                    # must not change server/themes/*/assets/style.css
```

Tests use in-memory SQLite by default. CI also runs them on PostgreSQL; to do the same locally (each test creates
its own `kura_test_*` database, so use a throwaway server such as the development container):

```sh
docker compose up -d db
cd server
TEST_DATABASE_URL=postgres://kura:kura@127.0.0.1:5432/kura_cms cargo test --workspace
docker compose exec db psql -U kura -d kura_cms -Atc \
  "select 'drop database ' || datname || ';' from pg_database where datname like 'kura_test_%'" \
  | docker compose exec -T db psql -U kura -d kura_cms   # remove the test databases
```

The pre-commit hook (husky + lint-staged) fixes ESLint and Prettier issues and runs `rustfmt` on the staged files.

## After changing the API

```sh
cd server
UPDATE_OPENAPI=1 cargo test -p api --test integration committed_openapi   # rewrites docs/openapi.json and .yaml
cd ../backoffice
yarn gen:api                                                             # rewrites src/api/schema.d.ts
```

## Testing the production setup locally

Build and run the production image as described in [Install with Docker, "Local trial"](02-install-docker.md#local-trial-without-https)
and [Building the image yourself](02-install-docker.md#building-the-image-yourself-amd64-servers).

## Where to read next

| Topic | Document |
| --- | --- |
| Status and decisions | `docs/ROADMAP.md` |
| Dated log of the work | `docs/HISTORY.md` |
| Data model | `docs/DATA_MODEL.md` |
| Administration (SolidJS) | `docs/BACKOFFICE.md` |
| Themes | `docs/THEMES.md` |
| Texts (block editor) | `docs/TEXTS.md` |
| URLs and redirects | `docs/URLS.md` |
| Languages | `docs/I18N.md` |
| CI, image, release | `docs/DEPLOY.md` |
