# 3. Install from source (without Docker)

This page builds kura-cms on the server and runs it as a **systemd** service. The commands are for Debian/Ubuntu; adapt the
package names for another distribution. It works on any architecture Rust supports (amd64, arm64…).

## What gets installed where

| Path | Content | Owner |
| --- | --- | --- |
| `/opt/kura-cms/bin/kura-cms-server` | The server program | root |
| `/opt/kura-cms/themes/` | The themes shipped with this version (`BUNDLED_THEMES_DIR`), copied into `THEMES_DIR` at startup | root |
| `/opt/kura-cms/admin/` | The built administration interface | root |
| `/etc/kura-cms/kura.env` | The configuration (contains the database password) | root, readable by `kura` |
| `/var/lib/kura-cms/` | Photos, caches, uploads in progress (`STORAGE_DIR`) | `kura` |
| `/var/lib/kura-cms-themes/` | The themes in use (`THEMES_DIR`): `default`, refreshed at each start, and those installed from the administration | `kura` |

## 1. System packages

```sh
sudo apt update
sudo apt install -y build-essential pkg-config curl git ca-certificates postgresql
```

Rust (1.94 or later), for the user that builds:

```sh
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
. "$HOME/.cargo/env"
```

Node.js 22 (from your distribution, [NodeSource](https://github.com/nodesource/distributions) or `nvm`), then enable yarn 4:

```sh
corepack enable
```

## 2. Database

```sh
sudo -u postgres psql <<'SQL'
CREATE USER kura WITH PASSWORD 'a-long-password';
CREATE DATABASE kura_cms OWNER kura ENCODING 'UTF8';
SQL
```

The tables are created by kura-cms itself at its first start.

## 3. Build

As a normal user (not root):

```sh
git clone <repository-url> kura-cms && cd kura-cms

# Administration interface → backoffice/dist
yarn install --immutable
yarn workspace kura-cms-backoffice build

# Server → server/target/release/kura-cms-server (10–20 minutes the first time, ~4 GB in server/target)
cd server
cargo build --release --locked -p kura-cms-server
cd ..
```

The theme stylesheets (`server/themes/*/assets/style.css`) are already built in the repository: no extra step.

## 4. Install the files

```sh
sudo useradd --system --home /var/lib/kura-cms --shell /usr/sbin/nologin kura
sudo install -d -o root -g root /opt/kura-cms/bin
sudo install -m 755 server/target/release/kura-cms-server /opt/kura-cms/bin/
sudo rm -rf /opt/kura-cms/themes /opt/kura-cms/admin
sudo cp -r server/themes /opt/kura-cms/themes
sudo cp -r backoffice/dist /opt/kura-cms/admin
sudo install -d -o kura -g kura -m 750 /var/lib/kura-cms
sudo install -d -o kura -g kura -m 750 /var/lib/kura-cms-themes
```

## 5. Configuration

`/etc/kura-cms/kura.env` (see [Configuration](04-configuration.md) for every variable):

```ini
DATABASE_URL=postgres://kura:a-long-password@127.0.0.1:5432/kura_cms
HOST=127.0.0.1
PORT=8080
PUBLIC_URL=https://photos.example.com
STORAGE_DIR=/var/lib/kura-cms
THEMES_DIR=/var/lib/kura-cms-themes
BUNDLED_THEMES_DIR=/opt/kura-cms/themes
ADMIN_DIR=/opt/kura-cms/admin
COOKIE_SECURE=true
TRUST_PROXY=true
RUST_LOG=info
```

```sh
sudo install -d -m 755 /etc/kura-cms
sudo nano /etc/kura-cms/kura.env
sudo chown root:kura /etc/kura-cms/kura.env
sudo chmod 640 /etc/kura-cms/kura.env
```

`HOST=127.0.0.1` keeps kura-cms reachable only from the server itself: the reverse proxy is the only way in. This matters with
`TRUST_PROXY=true` (see [Reverse proxy](05-reverse-proxy.md#why-these-headers-matter)).

## 6. systemd service

`/etc/systemd/system/kura-cms.service`:

```ini
[Unit]
Description=kura-cms
After=network-online.target postgresql.service
Wants=network-online.target
Requires=postgresql.service

[Service]
Type=simple
User=kura
Group=kura
EnvironmentFile=/etc/kura-cms/kura.env
WorkingDirectory=/var/lib/kura-cms
ExecStart=/opt/kura-cms/bin/kura-cms-server serve
Restart=on-failure
RestartSec=5
# The server finishes open requests for SHUTDOWN_GRACE_SECS (30 s) when stopped.
TimeoutStopSec=45

# Hardening
NoNewPrivileges=true
ProtectSystem=strict
ProtectHome=true
PrivateTmp=true
PrivateDevices=true
ProtectKernelTunables=true
ProtectKernelModules=true
ProtectControlGroups=true
RestrictSUIDSGID=true
LockPersonality=true
ReadWritePaths=/var/lib/kura-cms /var/lib/kura-cms-themes
# Native HTTPS on ports 443 / 80, without a reverse proxy (05-reverse-proxy.md): uncomment.
#AmbientCapabilities=CAP_NET_BIND_SERVICE
LimitNOFILE=65536

[Install]
WantedBy=multi-user.target
```

If PostgreSQL runs on another machine, remove `postgresql.service` from `After=` and `Requires=`.

```sh
sudo systemctl daemon-reload
sudo systemctl enable --now kura-cms
sudo systemctl status kura-cms
curl -fsS http://127.0.0.1:8080/api/health
```

## 7. First administrator

The command needs the same configuration as the service. Run it as the `kura` user with the environment file loaded:

```sh
sudo -u kura sh -c 'set -a; . /etc/kura-cms/kura.env; exec /opt/kura-cms/bin/kura-cms-server create-admin --email me@example.com'
```

Type the password and press Enter. Then configure the [reverse proxy](05-reverse-proxy.md) and open `https://photos.example.com/admin`.

A small wrapper saves typing for the other commands (`set-password`, `--help`). `/usr/local/bin/kura-cms`:

```sh
#!/bin/sh
exec sudo -u kura sh -c 'set -a; . /etc/kura-cms/kura.env; exec /opt/kura-cms/bin/kura-cms-server "$@"' kura-cms "$@"
```

```sh
sudo chmod 755 /usr/local/bin/kura-cms
kura-cms set-password --email me@example.com
```

## Upgrading

```sh
cd kura-cms && git pull
yarn install --immutable && yarn workspace kura-cms-backoffice build
(cd server && cargo build --release --locked -p kura-cms-server)
```

Back up first ([Operations](06-operations.md#backups)), then install as in step 4 and restart:

```sh
sudo install -m 755 server/target/release/kura-cms-server /opt/kura-cms/bin/
sudo rm -rf /opt/kura-cms/themes /opt/kura-cms/admin
sudo cp -r server/themes /opt/kura-cms/themes
sudo cp -r backoffice/dist /opt/kura-cms/admin
sudo systemctl restart kura-cms
```

Database migrations run automatically at startup.

## Notes

- If `ADMIN_DIR` does not contain a built interface, `/admin` shows a minimal fallback console instead.
- The server refuses to start if `THEMES_DIR/default` is missing (with `BUNDLED_THEMES_DIR` set, it is copied there at startup:
  `THEMES_DIR` must be writable by `kura`).
- Build on a bigger machine and copy the binary if the server is small: build on the **same architecture and distribution
  version** (or in a container of it), because the binary depends on the system C library.
