# 4. Configuration

kura-cms is configured with **environment variables**. There is no configuration file in production:

- with Docker, put them in the `environment:` section of the `app` service (or in `.env`, for the ones `docker-compose.prod.yml` already reads);
- with systemd, put them in `/etc/kura-cms/kura.env` (`EnvironmentFile=`);
- in development, a `.env` file in the folder the server is started from is read too (optional; real environment variables win).

Only `DATABASE_URL` is required. A wrong value (a negative number, text instead of a number) stops the server at startup with
a message naming the variable.

What visitors see (site title, languages, theme and its options, icon, SEO texts, custom code…) is **not** configured here:
it is stored in the database and edited from the administration (**Site** menu). See `docs/SETTINGS.md`.

## Essential

| Variable | Default | Description |
| --- | --- | --- |
| `DATABASE_URL` | *(required)* | `postgres://user:password@host:5432/database`. Special characters in the password must be percent-encoded (`@` → `%40`, `/` → `%2F`, `:` → `%3A`). |
| `PUBLIC_URL` | derived from the request | The address of the site, without a trailing slash (`https://photos.example.com`). Used for canonical links, the sitemap and the feeds. **Set it in production**: otherwise these links depend on the request headers (`Host`; `X-Forwarded-Proto` and `X-Forwarded-Host` only with `TRUST_PROXY=true`), and the server logs a warning at startup. |
| `COOKIE_SECURE` | `false` | `true` adds the `Secure` attribute to the session cookie. **`true` behind HTTPS**, `false` over plain HTTP (otherwise you cannot log in). |
| `TRUST_PROXY` | `false` | `true` reads the visitor address from the **last** `X-Forwarded-For` entry. **Required behind a reverse proxy**, **forbidden without one** ([why](05-reverse-proxy.md#why-these-headers-matter)). |
| `HEALTH_PUBLIC` | `false` | `true` lets anyone read `/api/health` (an external monitor). By default only a **local** caller gets it: a connection from the machine or the container itself (`127.0.0.1`, `::1`) that did not come through a reverse proxy; anyone else gets a `404`. The Docker health check is local, so it works either way. See [Health and monitoring](06-operations.md#health-and-monitoring). |
| `SOURCE_URL` | *(none)* | Address where the source code of the version you run can be obtained (a Git repository or a tag), `http(s)` only. Shown on **Settings → System**. kura-cms is under the AGPL: if you **modify** it, section 13 asks that people using it over the network can get that source. |

`docker-compose.prod.yml` sets `COOKIE_SECURE=true` and `TRUST_PROXY=true` by default (from `.env`).

## Network

| Variable | Default | Description |
| --- | --- | --- |
| `HOST` | `127.0.0.1` (`0.0.0.0` in the Docker image) | Address the server listens on. Keep `127.0.0.1` outside Docker, so that only the proxy reaches it. |
| `PORT` | `8080` | Port the server listens on. (In `.env` for Docker Compose, `PORT` is the *published* port instead, see [Docker](02-install-docker.md#3-exposing-the-port).) |
| `CORS_ORIGIN` | *(none)* | One origin allowed to call the API from another domain, e.g. `http://localhost:5173` for the development server. Leave empty in production. |

## HTTPS without a reverse proxy

For a server exposed directly, with no proxy in front (see [Reverse proxy, "Without a reverse proxy"](05-reverse-proxy.md#without-a-reverse-proxy-native-https)).
Leave these unset behind a reverse proxy: HTTPS is its job.

| Variable | Default | Description |
| --- | --- | --- |
| `TLS_CERT`, `TLS_KEY` | *(none)* | Certificate chain and private key, PEM files (from certbot, for instance). Set both. Checked every 5 minutes and reloaded when they change: a renewal needs no restart. |
| `TLS_DOMAINS` | *(none)* | Instead of files: the server gets and renews a **Let's Encrypt** certificate itself, for these domains (comma-separated, e.g. `photos.example.com,www.photos.example.com`). The server must be reachable on port **443** from the internet. |
| `TLS_ACME_EMAIL` | *(none)* | Contact address given to Let's Encrypt (optional). |
| `TLS_ACME_STAGING` | `false` | `true`: Let's Encrypt's test service (certificates browsers do not trust, no rate limits): to try the setup first. |
| `TLS_ACME_CACHE` | `STORAGE_DIR/tls` | Where the Let's Encrypt account and certificates are kept, so a restart does not order a new one. |
| `HTTP_REDIRECT_PORT` | *(none)* | Also listen on this port in plain HTTP (usually `80`), only to redirect to HTTPS. Needs `TLS_CERT` or `TLS_DOMAINS`. |
| `HSTS_MAX_AGE` | `0` (off) | Sends `Strict-Transport-Security` with this duration in seconds (e.g. `31536000`, one year): browsers then refuse plain HTTP for the domain. Only sent on HTTPS responses (native HTTPS, or a trusted proxy's `X-Forwarded-Proto: https`). Start small: a browser remembers it for that long. |
| `HSTS_INCLUDE_SUBDOMAINS` | `false` | Adds `includeSubDomains`: **every** subdomain must then be served in HTTPS. |

With native HTTPS, `COOKIE_SECURE` defaults to `true`.

## Files and folders

| Variable | Default | Description |
| --- | --- | --- |
| `STORAGE_DIR` | `./storage` (`/data` in the Docker image) | Originals, image caches, uploads in progress, site icon. Must be writable. |
| `THEMES_DIR` | `./themes` (`/themes` in the Docker image, a volume of its own) | Themes folder: `default` and the themes installed from the administration (Site → Themes → Install a theme…). Must be writable to install themes. The server refuses to start without `THEMES_DIR/default`. |
| `BUNDLED_THEMES_DIR` | unset (`/app/themes` in the Docker image) | Themes shipped with this version: copied into `THEMES_DIR` at every start, replacing the copies there (so an upgrade updates `default`). Leave unset when `THEMES_DIR` is the repository's `server/themes`. |
| `THEME_INSTALL` | `true` | `false`: themes cannot be installed, updated nor removed from the administration. |
| `ADMIN_DIR` | `../backoffice/dist` (`/app/admin` in the Docker image) | Built administration interface. Missing: `/admin` shows a minimal fallback console. |

### Adding or editing a theme with Docker

The simplest way: **Site → Themes → Install a theme…** in the administration, with the theme's zip archive. It goes to the
`themes` volume (`/themes`), kept across upgrades; uploading a newer version updates it.

To develop a theme, or to manage the themes by hand, mount a folder of yours as `/themes` (writable by uid 10001) and put your
themes in it; the server copies `default` there at every start:

```yaml
    volumes:
      - storage:/data
      - ./themes:/themes    # your themes; default is added (and kept up to date) by the server
```

Do not edit `default` there (it is replaced at the next start): make a theme that inherits from it. Theme development is
described in `docs/THEMES.md`.

## Uploads and media

| Variable | Default | Description |
| --- | --- | --- |
| `MAX_UPLOAD_MB` | `256` | Largest file accepted by an upload. The reverse proxy must accept at least as much ([nginx](05-reverse-proxy.md#nginx) `client_max_body_size`, [Apache](05-reverse-proxy.md#apache-2) `LimitRequestBody`, [Caddy](05-reverse-proxy.md#caddy) `request_body`). |
| `MEDIA_CONCURRENCY` | CPU cores, at most one per 1 GB of memory | Images decoded or resized at the same time. The default reads the memory limit of the container (or of the machine): 1 with 1 GB, 2 with 2 GB, 4 with 4 GB. The chosen value is logged at startup (`limits`). |
| `MEDIA_QUEUE_TIMEOUT_SECS` | `30` | A **visitor's** request for an image size not produced yet waits at most this long for a free image job, then gets **503** with `Retry-After`. Logged-in users and uploads always wait. |
| `MEDIA_QUEUE_MAX` | `64` | Visitor requests allowed to wait for an image job; more are answered **503** at once (protects the server when a crawler asks for every size of every photo). |
| `MAX_IMAGE_MEGAPIXELS` | `200` | Larger images are refused (protects memory against a crafted file). Raise it for panoramas. |
| `MALLOC_ARENA_MAX` | `2` (set by the server) | Memory pools of the system allocator (glibc). The server limits them to 2 and returns the memory of image processing to the system when it ends, so an idle server goes back to a few tens of MB after an import. Leave it unset; a higher value only keeps more memory for no measurable speed gain. |

## Sessions

| Variable | Default | Description |
| --- | --- | --- |
| `SESSION_TTL_DAYS` | `14` | Lifetime of an administration session, in days. |

Login attempts are limited (5 failures per e-mail address and 20 per visitor address within 15 minutes). The counters are in
memory: restarting the server clears them.

## Page cache

Public pages are kept in memory for a short time. Any change made from the administration clears the cache immediately, so the
delay only matters for changes made outside the administration (directly in the database, for instance).

| Variable | Default | Description |
| --- | --- | --- |
| `PAGE_CACHE_TTL_SECS` | `300` | Lifetime of a cached page, in seconds. `0` disables the cache. |
| `PAGE_CACHE_MAX_MB` | `16` | Memory used by the cache of pages at most. Pages are kept compressed (5 to 10 times smaller than their HTML), so 16 MB holds thousands of them. "Page not found" answers have their own cache of an eighth of that size on top (2 MB by default), so that requests for random addresses cannot push the real pages out. Expired pages are dropped every minute and their memory returned, so an idle server goes back down after bots have crawled it. |

## Limits and timeouts

The defaults suit a single server. Behind a slow connection, raise the **upload** timeouts rather than `REQUEST_TIMEOUT_SECS`.
The reverse proxy has its own timeouts: keep them at least as long as these ([Reverse proxy](05-reverse-proxy.md#timeouts-and-sizes)).

| Variable | Default | Description |
| --- | --- | --- |
| `REQUEST_TIMEOUT_SECS` | `30` | Time to answer a request (then 408). `0` = no limit. Uploads and images (`/media`) are exempt. |
| `UPLOAD_IDLE_TIMEOUT_SECS` | `60` | An upload that sends nothing for this long is aborted. |
| `UPLOAD_MAX_SECS` | `1800` | Longest upload, even if data keeps arriving (30 minutes). |
| `HEADER_READ_TIMEOUT_SECS` | `30` | A client must send its request headers within this time (protection against "slowloris"). |
| `MAX_CONNECTIONS` | `1024` | Simultaneous connections; more wait in the system queue. |
| `SHUTDOWN_GRACE_SECS` | `30` | On stop, time given to open requests before they are closed. |
| `DB_MAX_CONNECTIONS` | `10` | Size of the database connection pool. |
| `DB_ACQUIRE_TIMEOUT_SECS` | `10` | Longest wait for a free database connection (then an error is logged and the request fails). |
| `DB_STATEMENT_TIMEOUT_SECS` | `30` | PostgreSQL cuts any query running longer (`statement_timeout`). `0` = no limit. Migrations at startup are exempt. |
| `THEME_FUEL` | `1000000` | Rendering budget of one page (stops a faulty theme template from looping). Raise it only if a large page of a heavy theme fails with a rendering error. |

## Logs and development

| Variable | Default | Description |
| --- | --- | --- |
| `RUST_LOG` | `info` in the Docker image | Log level. Examples: `warn` (quiet), `info,api=debug` (detailed), `info,media=debug` (duration of every image step), `info,tower_http=debug` (every request). |
| `THEME_RELOAD` | `false` | `true` reloads the templates at every request. For theme development only (slower). |

## Examples

### Production, Docker, reverse proxy on the host

`.env` next to `docker-compose.prod.yml`:

```ini
POSTGRES_PASSWORD=Xq9…long-random…
PUBLIC_URL=https://photos.example.com
COOKIE_SECURE=true
TRUST_PROXY=true
KURA_IMAGE=ghcr.io/OWNER/kura-cms:0.1.0
PORT=127.0.0.1:8080
```

Extra settings go to `docker-compose.prod.yml`:

```yaml
  app:
    environment:
      DATABASE_URL: postgres://kura:${POSTGRES_PASSWORD}@db:5432/kura_cms
      PUBLIC_URL: ${PUBLIC_URL:?set PUBLIC_URL in .env}
      COOKIE_SECURE: ${COOKIE_SECURE:-true}
      TRUST_PROXY: ${TRUST_PROXY:-true}
      MAX_UPLOAD_MB: "512"          # large RAW files
      MEDIA_CONCURRENCY: "2"
```

### Small machine (Raspberry Pi with 1–2 GB)

```ini
MEDIA_CONCURRENCY=1
MAX_IMAGE_MEGAPIXELS=100
PAGE_CACHE_MAX_MB=8
```

### Slow upload connection (large files over ADSL or 4G)

```ini
UPLOAD_IDLE_TIMEOUT_SECS=180
UPLOAD_MAX_SECS=7200
```

…and the matching proxy timeouts ([Reverse proxy](05-reverse-proxy.md#timeouts-and-sizes)).

### Local trial without HTTPS

```ini
DATABASE_URL=postgres://kura:kura@127.0.0.1:5432/kura_cms
PUBLIC_URL=http://localhost:8080
COOKIE_SECURE=false
TRUST_PROXY=false
```
