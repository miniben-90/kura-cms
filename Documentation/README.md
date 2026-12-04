# kura-cms: installation and configuration

kura-cms is a self-hosted CMS for photographers: a public site built from themes, and an administration interface at `/admin`.
It ships as a single server program (`kura-cms-server`) that needs a **PostgreSQL** database and a folder for the photos.

## Contents

| Page | What it covers |
| --- | --- |
| [1. Requirements](01-requirements.md) | Hardware, operating system, database, disk space, network |
| [2. Install with Docker](02-install-docker.md) | The recommended installation: Docker Compose with PostgreSQL |
| [3. Install from source](03-install-from-source.md) | Building the program yourself and running it with systemd |
| [4. Configuration](04-configuration.md) | Every environment variable, its default and when to change it |
| [5. Reverse proxy and HTTPS](05-reverse-proxy.md) | Complete examples for **nginx**, **Apache 2** and **Caddy** |
| [6. Operations](06-operations.md) | Accounts, backups, upgrades, logs, troubleshooting |
| [7. Development setup](07-development.md) | Running kura-cms from the source to work on it |
| [8. Using the administration](08-administration.md) | Day-to-day use: photos, albums, texts, the site, themes, settings |

## Which page do I need?

| My situation | Read |
| --- | --- |
| I want to try kura-cms on my computer | [Docker, "Local trial"](02-install-docker.md#local-trial-without-https) |
| I have a Raspberry Pi or another **arm64** server with Docker | [Docker](02-install-docker.md), then [reverse proxy](05-reverse-proxy.md) |
| I have an **amd64 (x86-64)** server with Docker | [Docker, "Building the image yourself"](02-install-docker.md#building-the-image-yourself-amd64-servers), then [reverse proxy](05-reverse-proxy.md) |
| I already run nginx or Apache on the server | [Reverse proxy](05-reverse-proxy.md#nginx) ([Apache](05-reverse-proxy.md#apache-2)) |
| I want HTTPS with no certificate work | [Caddy](05-reverse-proxy.md#caddy), on the host or [inside Docker Compose](05-reverse-proxy.md#caddy-inside-docker-compose) |
| The server runs kura-cms only, no proxy | [Native HTTPS](05-reverse-proxy.md#without-a-reverse-proxy-native-https) (Let's Encrypt or certificate files) |
| I don't want Docker | [Install from source](03-install-from-source.md) |
| My site is behind Cloudflare or another CDN | [Reverse proxy, "Behind a CDN"](05-reverse-proxy.md#behind-a-cdn-or-a-second-proxy) |
| kura-cms is installed: how do I use it? | [Using the administration](08-administration.md) |
| I forgot my password | [Operations, "Accounts"](06-operations.md#accounts) |
| Something does not work | [Operations, "Troubleshooting"](06-operations.md#troubleshooting) |

## Quick start (Docker, arm64 server, HTTPS through a reverse proxy)

```sh
git clone <repository-url> kura-cms && cd kura-cms
cp .env.prod.example .env          # then edit POSTGRES_PASSWORD, PUBLIC_URL, KURA_IMAGE
docker compose -f docker-compose.prod.yml up -d
docker compose -f docker-compose.prod.yml exec app kura-cms-server create-admin --email me@example.com
```

Then put a [reverse proxy](05-reverse-proxy.md) with HTTPS in front of port 8080 and open `https://your-domain/admin`.

## Further reading

The `docs/` folder describes how kura-cms works inside: themes (`docs/THEMES.md`), URLs and redirects (`docs/URLS.md`),
site settings (`docs/SETTINGS.md`), the administration login (`docs/ADMIN.md`) and the build pipeline (`docs/DEPLOY.md`).

## License

kura-cms is under the GNU AGPL v3 or later (`LICENSE`). The Docker image contains that license and the licenses of every third-party
component it ships in `/app/licenses` (from a source checkout, `yarn licenses` writes the same list to `THIRD_PARTY_LICENSES/`). If you modify kura-cms and run it for
others, set [`SOURCE_URL`](04-configuration.md#essential) to where your modified source can be obtained.
