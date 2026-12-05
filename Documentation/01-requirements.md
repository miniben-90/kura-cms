# 1. Requirements

## Server

| | Minimum | Recommended |
| --- | --- | --- |
| CPU | 1 core | 2 cores or more (image resizing uses every core, see `MEDIA_CONCURRENCY`) |
| Memory | 1 GB | 2 GB or more for photos above 24 megapixels |
| System | Linux (any distribution with Docker, or with systemd for a source install) | Debian 12 / Ubuntu 24.04 |
| Architecture | amd64 or arm64 for the published image; any architecture when [building it yourself](02-install-docker.md#building-the-image-yourself) | |

Decoding a large photo takes memory. By default the server processes at most one image per GB of memory (the container's limit
if it has one): a 1 GB machine (Raspberry Pi 3) processes one image at a time. Set `MEDIA_CONCURRENCY` to override it
([Configuration](04-configuration.md#uploads-and-media)).

Memory use goes up while photos are processed (a few hundred MB during an import) and comes back down to a few tens of MB
once the processing ends.

## Software

| Installation | You need |
| --- | --- |
| [Docker](02-install-docker.md) | Docker Engine 24+ with the Compose plugin (`docker compose`, version 2.24+ for the Caddy example) |
| [From source](03-install-from-source.md) | Rust 1.94 or later, Node.js 22 with corepack (yarn 4), PostgreSQL 15+ (18 recommended), systemd |
| Both | A domain name pointing to the server and a reverse proxy for HTTPS: [nginx, Apache 2 or Caddy](05-reverse-proxy.md) |

### Database

**PostgreSQL** is the supported database (the Docker Compose file uses PostgreSQL 18). The tables are created and updated
automatically when the server starts: you only create an empty database and a user.

The server also accepts a **SQLite** file (`DATABASE_URL=sqlite://kura.db?mode=rwc`, created if missing). It is used by the automated tests
and is fine for a quick local trial, but it is not the production target: use PostgreSQL for a real site.

## Disk space

Everything the server writes goes to one folder (`STORAGE_DIR`, the `/data` volume in Docker):

| Subfolder | Content | Size |
| --- | --- | --- |
| `originals/` | The uploaded files, untouched | The sum of your uploads (RAW files included) |
| `cache/` | Resized images (JPEG and WebP at several sizes), made on demand | Grows with use; can be deleted at any time, it is rebuilt |
| `tmp/` | Uploads in progress | Up to `MAX_UPLOAD_MB` per upload in progress |
| `site/` | The uploaded site icon and logo | Negligible |

The themes have a folder of their own (`THEMES_DIR`, the `/themes` volume in Docker): the bundled `default` theme and those
installed from the administration, a few MB each.

Plan for the originals plus a good margin for the cache. The database itself stays small (a few hundred MB for a large library).

## Network

| Port | Used by | Exposed to the Internet? |
| --- | --- | --- |
| 8080 | kura-cms (HTTP) | **No**: only the reverse proxy should reach it |
| 80, 443 | The reverse proxy | Yes |
| 5432 | PostgreSQL | No (internal to Docker, or `localhost`) |

kura-cms must be served **at the root of a domain or subdomain** (`https://photos.example.com/`): installing it under a path
(`https://example.com/photos/`) is not supported.

## Browsers (administration)

The administration works in current versions of Firefox, Chrome, Edge and Safari. The public site works in any browser.

It also works on tablets and phones, adapted to the screen:

- **Tablet** (from 768 px wide): everything, with the side panels opening as sheets.
- **Phone**: the library (a tap opens a photo, a swipe goes to the next one, a long press starts a selection), importing from the
  phone, the settings and the site pages. In the text editor, a phone only edits the text of existing blocks and publishes.
  Adding, moving or setting blocks needs a tablet or a computer.
- Photos are not dragged with a finger: every drag has a menu equivalent.

Importing from a phone over a mobile connection can be slow for large files: see
[Slow upload connection](04-configuration.md#slow-upload-connection-large-files-over-adsl-or-4g).
