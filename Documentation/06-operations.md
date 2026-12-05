# 6. Operations

In the commands below, `kura-cms-server …` means:

| Installation | Prefix |
| --- | --- |
| Docker | `docker compose -f docker-compose.prod.yml exec app kura-cms-server …` |
| From source (systemd) | `kura-cms …` (the wrapper of [Install from source, step 7](03-install-from-source.md#7-first-administrator)) |

## Accounts

| Task | Command |
| --- | --- |
| Create an administrator | `kura-cms-server create-admin --email me@example.com` |
| Reset a forgotten password | `kura-cms-server set-password --email me@example.com` |
| Help | `kura-cms-server --help`, `kura-cms-server <command> --help` |

The password is taken, in this order, from `--password`, from the `ADMIN_PASSWORD` variable, or from the first line typed on the
terminal. Prefer the last two: `--password` stays in the shell history and is visible to other users in the process list.

```sh
# Docker, non-interactive:
docker compose -f docker-compose.prod.yml exec -e ADMIN_PASSWORD='a-long-password' app kura-cms-server set-password --email me@example.com
```

There is no password reset by e-mail. API tokens (for scripts) are created from the administration (**Settings → API tokens**); they cannot
manage accounts nor tokens, nor change the site icon or logo.

**Locked out after failed attempts?** After 5 failures for one e-mail address, or 20 from one visitor address, within 15 minutes,
logins are refused for the rest of the window. Wait, or restart kura-cms (the counters are in memory).

## Backups

kura-cms does not back itself up: use the tool you already have (cron with `rsync`, `restic`, `borg`, your host's snapshots…).
Two things must be saved: the **database** and the **storage folder**.

### What to save

**The database** (`kura_cms`): photos' metadata, albums, texts, settings, accounts. Save it with `pg_dump` (below), never by
copying PostgreSQL's data folder while it runs.

**The storage folder** (`STORAGE_DIR`): `/data` in the Docker image (the `storage` volume), `/var/lib/kura-cms` in an installation
from source.

| Folder | Contents | Save it |
| --- | --- | --- |
| `originals/aa/bb/<internal_id>/<file>` | The uploaded originals. Never modified after upload, so incremental tools copy them once. | **Yes** |
| `site/icon/<version>/` | The site icon, in every size. | **Yes** |
| `site/logo/{light,dark}/<version>/` | The site logo and its dark-mode variant, in every size. | **Yes** |
| `cache/images/` | Resized images (derivatives), and a 2048 px working copy of each large photo (`master.jpg`, 1.5 to 3 MB) they are made from. Rebuilt on demand. | No |
| `tmp/` | Uploads in progress. | No |
| `tls/` | With `TLS_DOMAINS` only: the Let's Encrypt account and certificates. Ordered again if lost, but Let's Encrypt limits new certificates (5 a week for the same domains). | Yes |

**The themes folder** (`THEMES_DIR`): `/themes` in the Docker image (the `themes` volume), `/var/lib/kura-cms-themes` in an
installation from source. Save it (small), or keep the zip archives: installing them again restores the themes (not their settings,
which are in the database anyway). `default` and `admin` need no saving: they are copied there again at every start. Its `.staging/` subfolder holds uploads being checked (no need to save it), `.previous/` the version each update replaced (for "Restore").

Also keep a copy of your `.env` (it holds `POSTGRES_PASSWORD`).

With Docker, the volume is named `<project>_storage`, where `<project>` is the folder name of the Compose file by default
(`docker volume ls` lists them). To point a backup tool at it, get its path on the host:

```sh
docker volume inspect kura-cms_storage --format '{{ .Mountpoint }}'    # e.g. /var/lib/docker/volumes/kura-cms_storage/_data
```

If you mounted a host folder instead ([Docker](02-install-docker.md#storing-the-photos-in-a-host-folder)), save that folder.

Take the database **first**, then the files: a photo uploaded between the two is only in the files, which is harmless.

### Dumping the database

Example, writing a compressed dump named after the day (`-Fc`: PostgreSQL's custom format, read by `pg_restore`):

```sh
# Docker
docker compose -f docker-compose.prod.yml exec -T db pg_dump -U kura -d kura_cms -Fc > kura-db-$(date +%F).dump

# From source
sudo -u postgres pg_dump -d kura_cms -Fc > kura-db-$(date +%F).dump
```

On a Windows host, do not use a PowerShell `>` redirect (it rewrites the binary dump as text): run the command from Git Bash or WSL,
or write the file inside the container (`pg_dump … -f /tmp/kura.dump`) and copy it out with `docker compose cp db:/tmp/kura.dump .`.

### Restoring

Restore with the **same or a newer** version of kura-cms than the one that made the backup.

Docker:

```sh
docker compose -f docker-compose.prod.yml stop app
docker compose -f docker-compose.prod.yml exec -T db dropdb -U kura kura_cms
docker compose -f docker-compose.prod.yml exec -T db createdb -U kura -O kura kura_cms
docker compose -f docker-compose.prod.yml exec -T db pg_restore -U kura -d kura_cms --no-owner < kura-db-2026-11-23.dump
# then put the saved originals/ and site/ folders back into the storage volume, owned by user 10001
docker compose -f docker-compose.prod.yml start app
```

From source: stop the service, `dropdb`/`createdb`/`pg_restore` as the `postgres` user, put the saved folders back into
`/var/lib/kura-cms`, `chown -R kura:kura /var/lib/kura-cms`, start the service.

## Upgrading

1. Read the release notes.
2. [Back up](#backups).
3. Install the new version:

   **Docker** (pin the new version in `KURA_IMAGE` first, e.g. `ghcr.io/OWNER/kura-cms:0.2.0`):

   ```sh
   docker compose -f docker-compose.prod.yml pull app
   docker compose -f docker-compose.prod.yml up -d
   docker image prune -f
   ```

   If you build the image yourself: `git pull`, then `docker compose -f docker-compose.prod.yml build app` and `up -d`.

   **From source**: see [Install from source, "Upgrading"](03-install-from-source.md#upgrading).
4. Check the site, the [health check](#health-and-monitoring) and the logs.

Database migrations run automatically when the new version starts. **Going back to an older version after an upgrade is not
supported** (the older program does not know the newer schema): to roll back, restore the backup made in step 2 with the old version.

The new `default` theme replaces the old one in the themes folder when the new version starts: nothing to copy.

### Upgrading PostgreSQL (Docker)

The Compose file uses **PostgreSQL 18** (installations made before December 2026 used 17). PostgreSQL does not convert its data from
one major version to the next by itself: a `postgres:18` container **refuses to start** on a volume created by 17
(`Error: in 18+, these Docker images are configured to store database data in a format…`). Nothing is lost, but the database
has to be moved with a dump and a restore. The volume is also mounted differently since 18: `db-data:/var/lib/postgresql`
(no longer `…/postgresql/data`).

1. With the **old** Compose file still in place (PostgreSQL 17 running), dump the database and check that the file is readable:

   ```sh
   docker compose -f docker-compose.prod.yml exec -T db pg_dump -U kura -d kura_cms -Fc > kura-db-before-pg18.dump
   docker compose -f docker-compose.prod.yml exec -T db pg_restore --list < kura-db-before-pg18.dump | head
   ```

   Keep a copy of this file somewhere else until the upgrade is over: the next step deletes the old database.
2. Stop everything and delete the old database volume (`docker volume ls` shows its exact name: the Compose project name, by
   default the folder name, followed by `_db-data`). The photos are in the `storage` volume, which you keep:

   ```sh
   docker compose -f docker-compose.prod.yml down
   docker volume rm kura_db-data
   ```

3. Take the new `docker-compose.prod.yml` (`image: postgres:18` and `volumes: ["db-data:/var/lib/postgresql"]`), then start
   **only the database** (the application would otherwise create empty tables before the restore) and restore:

   ```sh
   docker compose -f docker-compose.prod.yml up -d db
   docker compose -f docker-compose.prod.yml exec -T db pg_restore -U kura -d kura_cms --no-owner < kura-db-before-pg18.dump
   docker compose -f docker-compose.prod.yml up -d
   ```

4. Check the site, the [health check](#health-and-monitoring) and the logs.

On Windows, run these commands from Git Bash or WSL (a PowerShell `>` or `<` would damage the dump, see [Dumping the database](#dumping-the-database)).
From source, the PostgreSQL version is the one of your system: follow your distribution's upgrade procedure (`pg_upgradecluster` on
Debian / Ubuntu); kura-cms supports PostgreSQL 15 and later.

## Health and monitoring

`GET /api/health` answers `200` with `{"status": "ok", "version": …, "database": true}` when the server is up (`degraded` and
`database: false` when the database is unreachable). The Docker image uses it for its own health check (`docker compose ps` shows
`healthy`).

By default it answers **only a local caller**: a connection from the container or the machine itself (`127.0.0.1`, `::1`)
that did not come through a reverse proxy (no `X-Forwarded-For`, `Forwarded` nor `X-Real-IP` header). Anyone else gets a
`404`, as if the address did not exist: the version you run is not shown to the world.

- **Docker**: nothing to do, the health check runs inside the container. `docker compose -f docker-compose.prod.yml ps`.
- **From source**: on the server, `curl -fsS http://127.0.0.1:8080/api/health`.
- **External monitor** (Uptime Kuma, a cron job with `curl -fsS` on another machine): set `HEALTH_PUBLIC=true`, then point it at
  `https://photos.example.com/api/health`. Without it, monitor the home page instead.

## Logs

| Installation | Command |
| --- | --- |
| Docker | `docker compose -f docker-compose.prod.yml logs -f --tail=200 app` |
| systemd | `journalctl -u kura-cms -f` |

Verbosity: `RUST_LOG` ([Configuration](04-configuration.md#logs-and-development)). Error details are written to the logs only;
visitors and the administration see a short message.

With Docker, limit the size of the logs (in `/etc/docker/daemon.json`, then restart Docker):

```json
{ "log-driver": "local", "log-opts": { "max-size": "20m", "max-file": "5" } }
```

## Disk space

- `cache/` in the storage folder grows with the image sizes visitors ask for. It can be emptied at any time (`rm -rf <storage>/cache/*`);
  images are made again on the next visit, which is slower for a while.
- The trash of the administration keeps deleted photos and their originals until it is emptied.
- A Docker build leaves layers behind: `docker builder prune` and `docker image prune`.

## Troubleshooting

| Symptom | Likely cause | Fix |
| --- | --- | --- |
| The server stops at startup: `DATABASE_URL is not set` | Missing variable | Set `DATABASE_URL` ([Configuration](04-configuration.md)) |
| The server stops at startup: `<VARIABLE> must be a positive integer` | Invalid value | Fix that variable |
| The server stops at startup: the `default` theme is missing | `THEMES_DIR` points to the wrong folder, or a mounted folder lacks `default` | Point `THEMES_DIR` to a folder that contains `default` |
| The server stops at startup: database connection error | PostgreSQL not reachable, wrong password, special characters not encoded in the URL | Check `DATABASE_URL`; percent-encode the password |
| Login form accepted but you stay on the login page | `COOKIE_SECURE=true` over plain HTTP | Use HTTPS, or `COOKIE_SECURE=false` for a local trial |
| Every change in the administration fails with **403** | The proxy does not pass the original `Host` header | nginx `proxy_set_header Host $host;`, Apache `ProxyPreserveHost On` ([Reverse proxy](05-reverse-proxy.md)) |
| Nobody can log in, "too many attempts", although you typed your password once | `TRUST_PROXY` not set behind a proxy: every visitor shares the proxy's address | `TRUST_PROXY=true`, then restart |
| Uploads fail with **413** | The proxy limit is lower than `MAX_UPLOAD_MB` | Raise `client_max_body_size` / `LimitRequestBody` / `request_body max_size` |
| Large uploads fail with **408**, or **504** from the proxy | Slow connection | Raise `UPLOAD_IDLE_TIMEOUT_SECS` and the proxy timeouts ([Timeouts](05-reverse-proxy.md#timeouts-and-sizes)) |
| An upload is refused as too large in pixels | Beyond `MAX_IMAGE_MEGAPIXELS` | Raise it (200 by default) |
| `docker stats` shows a few hundred MB on an idle server | Before 05/12/2026: memory of image processing kept by the allocator. Since then it is returned when processing ends. `docker stats` also counts recently read files (the system's disk cache, freed when needed): compare `anon` in `docker exec <container> cat /sys/fs/cgroup/memory.stat` | Upgrade kura-cms |
| The server is killed while processing photos (`OOMKilled`, exit code 137) | Not enough memory for several large images at once (the default allows one image per GB of the limit the server sees) | `MEDIA_CONCURRENCY=1`, or more memory |
| Some images of the public site fail with **503**, "image queue full" in the logs | Many visitors (or a crawler) ask for image sizes not produced yet, faster than the server makes them | Usually temporary (browsers retry on the next visit). Raise `MEDIA_QUEUE_MAX` / `MEDIA_QUEUE_TIMEOUT_SECS`, or `MEDIA_CONCURRENCY` if memory allows |
| "slow statement" warnings in the logs | A database query took more than 1 s | Check the database server's load and disk; `RUST_LOG=info,sqlx=debug` shows every query |
| Links in the sitemap or the feed use `http://` or an internal address | `PUBLIC_URL` not set, and the proxy does not send `X-Forwarded-Proto` | Set `PUBLIC_URL` |
| Permission denied on `/data` (Docker, host folder) | The folder does not belong to uid 10001 | `sudo chown -R 10001:10001 <folder>` |
| `/admin` shows a bare console instead of the interface | `ADMIN_DIR` does not contain the built interface | Source install: build `backoffice` and copy `dist` ([Install from source](03-install-from-source.md#4-install-the-files)) |
| The text editor stays blank, or the browser console shows CSP errors | The proxy adds its own `Content-Security-Policy` or `X-Frame-Options` | Remove those headers from the proxy configuration |
| `exec format error` when the container starts | Image built for another architecture (a local build copied to another machine, or a platform forced with `--platform`) | Pull the published image (amd64 and arm64), or [build the image yourself](02-install-docker.md#building-the-image-yourself) on the server |
