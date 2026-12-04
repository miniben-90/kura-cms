# 2. Install with Docker

This is the recommended installation. `docker-compose.prod.yml`, at the root of the repository, runs two containers:

- `db`: PostgreSQL 18, its data in the `db-data` volume;
- `app`: kura-cms, its photos and caches in the `storage` volume (`/data` in the container), its themes (`default`, updated at
  each start from the image, and those installed from the administration) in the `themes` volume (`/themes`).

The image contains the server, the administration interface and the bundled theme. It runs as a non-root user (uid 10001),
applies the database migrations at startup and has a health check on `/api/health`.

> **Architecture**: the published images cover **linux/amd64** (x86-64 servers and PCs) and **linux/arm64** (Raspberry Pi 4/5,
> Ampere, Graviton, Apple Silicon); Docker pulls the right one by itself. Other architectures:
> [build the image yourself](#building-the-image-yourself).

## Installation

### 1. Get the deployment files

You only need `docker-compose.prod.yml` and `.env.prod.example`. The simplest way is to clone the repository:

```sh
git clone <repository-url> kura-cms
cd kura-cms
```

### 2. Write the `.env` file

```sh
cp .env.prod.example .env
chmod 600 .env
```

Edit `.env`:

```ini
# A long random password for PostgreSQL (e.g. the output of: openssl rand -base64 32)
POSTGRES_PASSWORD=change-me
# The address visitors use, without a trailing slash
PUBLIC_URL=https://photos.example.com
# Behind an HTTPS reverse proxy: keep both at true
COOKIE_SECURE=true
TRUST_PROXY=true
# The image to run; pin a version in production (ghcr.io/<owner>/kura-cms:0.1.0)
KURA_IMAGE=ghcr.io/OWNER/kura-cms:latest
# Where the reverse proxy reaches kura-cms (see "Exposing the port" below)
PORT=127.0.0.1:8080
# Address of the source code you run (required by the AGPL if you modify kura-cms)
SOURCE_URL=
```

Replace `OWNER` by the account that publishes the image (GHCR `ghcr.io/<owner>/kura-cms` or Docker Hub `<user>/kura-cms`).
Every other setting has a sensible default; to change one, add it to the `environment:` section of the `app` service
(see [Configuration](04-configuration.md)).

### 3. Exposing the port

The compose file publishes the port as `"${PORT}:8080"`; without `PORT`, it defaults to `127.0.0.1:8080` (loopback only).
Choose `PORT` according to where the reverse proxy runs:

| Reverse proxy | `PORT` | Why |
| --- | --- | --- |
| On the host (nginx, Apache, Caddy installed with the system packages) | `127.0.0.1:8080` | Only the host can reach kura-cms |
| In another container on the same Compose project | Remove the `ports` line ([Caddy example](05-reverse-proxy.md#caddy-inside-docker-compose)) | Containers talk over the Compose network |
| No proxy (local trial only) | `8080` | See [Local trial](#local-trial-without-https) |

> **Never publish port 8080 to the Internet with `TRUST_PROXY=true`.** kura-cms would then believe the `X-Forwarded-For`
> header sent by anyone, and an attacker could bypass the login attempt limit. Docker publishes ports *before* the host firewall
> (ufw, firewalld), so a firewall rule does not protect a port published as `8080`: bind it to `127.0.0.1`.

### 4. Start

```sh
docker compose -f docker-compose.prod.yml up -d
docker compose -f docker-compose.prod.yml ps          # "healthy" after ~20 s
docker compose -f docker-compose.prod.yml logs -f app
```

### 5. Create the first administrator

```sh
docker compose -f docker-compose.prod.yml exec app kura-cms-server create-admin --email me@example.com
```

The password is read from the terminal (first line of standard input). Do not pass `--password` on the command line: it stays
in the shell history and is visible in the process list. Non-interactive alternative:

```sh
docker compose -f docker-compose.prod.yml exec -e ADMIN_PASSWORD='a-long-password' app kura-cms-server create-admin --email me@example.com
```

### 6. Configure the reverse proxy

Follow [Reverse proxy and HTTPS](05-reverse-proxy.md), then open `https://photos.example.com/admin`.
The site settings (title, languages, theme, icon…) are then changed from the administration, not from environment variables.

## Local trial (without HTTPS)

To look at kura-cms on your own computer, without a domain nor a proxy:

```ini
# .env
POSTGRES_PASSWORD=local-trial
PUBLIC_URL=http://localhost:8080
COOKIE_SECURE=false
TRUST_PROXY=false
KURA_IMAGE=ghcr.io/OWNER/kura-cms:latest
PORT=127.0.0.1:8080
```

`COOKIE_SECURE=false` is required over plain HTTP: otherwise the browser drops the session cookie and the login seems to do nothing.
Start the containers and create an account as above, then open <http://localhost:8080/admin>.

To fill a throwaway instance with sample data, run `kura-cms-server seed --dev-account` (it also creates the account
`admin@example.com` / `dev-password-123`, whose password is public: the image refuses `seed` without the flag). **Never run
`seed` on a real site.**

## Building the image yourself

Not needed on amd64 and arm64 (published images). Useful for another architecture or a modified source. The `Dockerfile`
builds for the machine that runs the build.

In `docker-compose.prod.yml`, uncomment `build: .` in the `app` service, then:

```sh
docker compose -f docker-compose.prod.yml build app       # 10–20 minutes the first time
docker compose -f docker-compose.prod.yml up -d
```

Or build and tag it separately, and point `KURA_IMAGE` to it:

```sh
docker build -t kura-cms:local .
# .env: KURA_IMAGE=kura-cms:local
```

The build needs about 4 GB of free disk space and 2 GB of memory (the Rust compilation).

## Storing the photos in a host folder

By default the photos are in a Docker volume (`storage`). To keep them in a folder of the host (on a large disk, for instance),
replace the volume of the `app` service:

```yaml
    volumes: ["/srv/kura/data:/data"]
```

The folder must belong to the container user:

```sh
sudo mkdir -p /srv/kura/data
sudo chown 10001:10001 /srv/kura/data
```

The same applies to the themes (`/srv/kura/themes:/themes`, owned by 10001 too) and to PostgreSQL
(`/srv/kura/db:/var/lib/postgresql`; the `postgres` image fixes the permissions itself).

## Using an existing PostgreSQL server

Remove the `db` service and the `depends_on` block, and set `DATABASE_URL` in the `app` service:

```yaml
    environment:
      DATABASE_URL: postgres://kura:password@db.example.lan:5432/kura_cms
```

Create the user and the database beforehand:

```sql
CREATE USER kura WITH PASSWORD 'a-long-password';
CREATE DATABASE kura_cms OWNER kura ENCODING 'UTF8';
```

If PostgreSQL runs on the Docker host itself, use `host.docker.internal` as the host name and add
`extra_hosts: ["host.docker.internal:host-gateway"]` to the `app` service; PostgreSQL must listen on the Docker bridge
(`listen_addresses` and `pg_hba.conf`).

## Daily commands

| Task | Command (from the folder that contains `docker-compose.prod.yml`) |
| --- | --- |
| Status | `docker compose -f docker-compose.prod.yml ps` |
| Logs | `docker compose -f docker-compose.prod.yml logs -f app` |
| Restart | `docker compose -f docker-compose.prod.yml restart app` |
| Stop | `docker compose -f docker-compose.prod.yml down` (the volumes are kept) |
| Upgrade | see [Operations, "Upgrading"](06-operations.md#upgrading) |
| Server help | `docker compose -f docker-compose.prod.yml exec app kura-cms-server --help` |

Tip: `export COMPOSE_FILE=docker-compose.prod.yml` saves the `-f` option for the rest of the shell session.
