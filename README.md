# kura-cms

Modern rewrite of [Koken](https://github.com/korbendallas01/Koken) (PHP CMS for photographers):
**Rust** API (axum + SeaORM) and **SolidJS** administration interface.

```
kura-cms/
├── server/      Cargo workspace: api (axum), entity + migration (SeaORM)
├── backoffice/  SolidJS administration (Vite, TypeScript)
├── themes/      Tailwind sources of the bundled themes (→ server/themes/*/assets/style.css)
├── docs/        audit, roadmap, data model
└── scripts/     tools (fetching the reference PHP code)
```

## Getting started

```sh
docker compose up -d db                 # development PostgreSQL
cp server/.env.example server/.env     # optional: otherwise set DATABASE_URL in the environment
cd server && ADMIN_PASSWORD='a-long-password' cargo run -- create-admin --email me@example.com   # first account
cd server && cargo run -- seed          # (optional) sample data; account admin@example.com / dev-password-123
cd server && cargo run                  # API on :8080  (GET /api/health); help: cargo run -- --help

yarn install                                  # at the root: workspace (backoffice + theme CSS tools) + pre-commit hook
cd backoffice && yarn dev                     # http://localhost:5173/admin/ (log in first on :8080/admin/login)
yarn css:watch                                # Tailwind CSS of the themes (with THEME_RELOAD=true on the server side)
```

**yarn 4** (through corepack: `corepack enable`). Bundled themes: templates in `server/themes/`, CSS sources in `themes/` (see `docs/THEMES.md`).

Images: `POST /api/photos` (multipart), then `/media/{id}/medium.jpg` (also `.webp`, `-crop`, `@2x`). Details in `docs/ROADMAP.md`.

URLs and SEO: `docs/URLS.md`; administration login: `docs/ADMIN.md`; backoffice (SolidJS): `docs/BACKOFFICE.md`; settings: `docs/SETTINGS.md`; themes: `docs/THEMES.md` (public site on `http://localhost:8080/`).

API contract: `GET /api/openapi.json` (versioned copies: `docs/openapi.json` and `docs/openapi.yaml`, regenerated from `server/` with
`UPDATE_OPENAPI=1 cargo test -p api --test integration committed_openapi`; TypeScript types: `backoffice/src/api/schema.d.ts`, with `yarn gen:api`).

Checks: `cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace` (in `server/`), `yarn test && yarn build` (in `backoffice/`) and `yarn css:build` without a diff (at the root).

## Documentation

**Installing and running kura-cms** (Docker, from source, configuration, nginx / Apache / Caddy, backups):
[`Documentation/`](Documentation/README.md).

- [`docs/ROADMAP.md`](docs/ROADMAP.md): status, scope, decisions, phases
- [`docs/HISTORY.md`](docs/HISTORY.md): dated log of the work, newest first
- [`docs/DATA_MODEL.md`](docs/DATA_MODEL.md): old schema to new schema
- [`CLAUDE.md`](CLAUDE.md): instructions for Claude Code

## License

Copyright (C) 2026 hocine BENKHADRA

kura-cms is free software: you can redistribute it and/or modify it under the terms of the **GNU Affero General Public License**
as published by the Free Software Foundation, either version 3 of the License, or (at your option) any later version.
It is distributed in the hope that it will be useful, but WITHOUT ANY WARRANTY; without even the implied warranty of
MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See [`LICENSE`](LICENSE) for the full text.

If you run a modified version on a server, the AGPL asks that its users can get its source code: set `SOURCE_URL`
(shown on **Settings → System**).

Third-party software shipped with kura-cms keeps its own license. The Docker image contains their license texts and an index in
`/app/licenses/third-party` (generated at build time by `scripts/third-party-licenses.mjs`); `yarn licenses` writes the same folder locally
to `THIRD_PARTY_LICENSES/` (not versioned).
