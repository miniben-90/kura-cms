# 5. Reverse proxy and HTTPS

kura-cms speaks plain HTTP on port 8080. In production, a **reverse proxy** usually sits in front of it and handles:

- HTTPS (certificates, HTTP → HTTPS redirect, HSTS);
- compression of pages, stylesheets and scripts (kura-cms does not compress its responses itself);
- passing the visitor's real address to kura-cms.

This page gives complete configurations for [nginx](#nginx), [Apache 2](#apache-2) and [Caddy](#caddy). A server with nothing else on it
can also do without a proxy: see [Without a reverse proxy](#without-a-reverse-proxy-native-https). In every example,
replace `photos.example.com` by your domain and `127.0.0.1:8080` by the address kura-cms listens on.

## Checklist (all proxies)

| Requirement | Why | kura-cms setting |
| --- | --- | --- |
| Serve at the **root** of a domain or subdomain | URLs such as `/admin`, `/api`, `/media` are absolute; a sub-path is not supported | – |
| Keep the original **`Host`** header | Every change made from the administration checks that the browser's `Origin` matches `Host`; otherwise it answers **403** | – |
| Append the visitor address to **`X-Forwarded-For`** | Login attempt limits are per visitor address | `TRUST_PROXY=true` |
| Send **`X-Forwarded-Proto: https`** | Correct links when `PUBLIC_URL` is not set (read only with `TRUST_PROXY=true`, like `X-Forwarded-Host`) | `PUBLIC_URL` (recommended anyway) |
| HTTPS only | The session cookie is marked `Secure` | `COOKIE_SECURE=true` |
| Accept bodies as large as the largest upload | Otherwise uploads fail with **413** | `MAX_UPLOAD_MB` (256 by default) |
| Timeouts at least as long as kura-cms's | Otherwise large uploads are cut by the proxy | `UPLOAD_*` (see below) |
| Do **not** add `Content-Security-Policy` or `X-Frame-Options` | kura-cms sets its own per page (the text editor needs specific ones); a second header would break it | – |
| kura-cms reachable **only** through the proxy | See below | `HOST=127.0.0.1`, or Docker port bound to `127.0.0.1` |

### Why these headers matter

With `TRUST_PROXY=true`, kura-cms takes the visitor address from the **last** entry of `X-Forwarded-For`: the one your proxy
appends (earlier entries come from the visitor and can be forged). Two consequences:

- **Without** `TRUST_PROXY=true` behind a proxy, every visitor seems to come from the proxy's address: after 20 failed logins
  from anyone, nobody can log in for 15 minutes.
- **With** `TRUST_PROXY=true` but kura-cms also reachable directly (port 8080 open to the Internet), anyone can send their own
  `X-Forwarded-For` and escape the limit. Keep port 8080 private.

### Timeouts and sizes

| kura-cms (default) | nginx | Apache 2 | Caddy |
| --- | --- | --- | --- |
| `MAX_UPLOAD_MB` (256) | `client_max_body_size 260m` | `LimitRequestBody 272629760` | `request_body { max_size 260MB }` |
| `UPLOAD_IDLE_TIMEOUT_SECS` (60) | `client_body_timeout`, `proxy_send_timeout` ≥ 60 s | `RequestReadTimeout body=…` ≥ 60 s | no limit by default |
| Processing after an upload, large originals | `proxy_read_timeout 300s` | `ProxyTimeout 300` | no limit by default |

Leave a few MB above `MAX_UPLOAD_MB` for the form overhead. If you change `MAX_UPLOAD_MB` or the upload timeouts, change the
proxy too.

### Certificates

The nginx and Apache examples use [Let's Encrypt](https://letsencrypt.org/) certificates obtained with **certbot**
(`/etc/letsencrypt/live/<domain>/`). Caddy obtains and renews its certificates by itself.

---

## nginx

Tested layout: Debian/Ubuntu package (`/etc/nginx/sites-available/`), nginx 1.25.1 or later (for `http2 on;`; with an older
version, remove that line and write `listen 443 ssl http2;`).

### 1. Get a certificate

```sh
sudo apt install -y nginx certbot
sudo mkdir -p /var/www/certbot
```

Start with the port 80 block only (below), reload nginx, then:

```sh
sudo certbot certonly --webroot -w /var/www/certbot -d photos.example.com
```

certbot renews the certificate automatically; add `--deploy-hook "systemctl reload nginx"` so that nginx picks up the new one.

### 2. Site configuration

`/etc/nginx/sites-available/kura-cms`:

```nginx
upstream kura_cms {
    server 127.0.0.1:8080;
    keepalive 16;
}

# HTTP: certificate challenges, then redirect everything to HTTPS.
server {
    listen 80;
    listen [::]:80;
    server_name photos.example.com;

    location /.well-known/acme-challenge/ {
        root /var/www/certbot;
    }

    location / {
        return 301 https://$host$request_uri;
    }
}

server {
    listen 443 ssl;
    listen [::]:443 ssl;
    http2 on;
    server_name photos.example.com;

    ssl_certificate     /etc/letsencrypt/live/photos.example.com/fullchain.pem;
    ssl_certificate_key /etc/letsencrypt/live/photos.example.com/privkey.pem;
    ssl_protocols       TLSv1.2 TLSv1.3;
    ssl_session_cache   shared:SSL:10m;
    ssl_session_timeout 1d;

    # HSTS: browsers will only use HTTPS for this domain (remove while testing).
    add_header Strict-Transport-Security "max-age=31536000" always;

    # Uploads: MAX_UPLOAD_MB (256) plus the form overhead, streamed to kura-cms as they arrive.
    client_max_body_size    260m;
    client_body_timeout     120s;
    proxy_request_buffering off;

    # Compression of text responses (images are already compressed).
    gzip on;
    gzip_vary on;
    gzip_proxied any;
    gzip_min_length 1024;
    gzip_types text/css application/javascript application/json application/xml
               application/atom+xml image/svg+xml text/plain;

    location / {
        proxy_pass http://kura_cms;
        proxy_http_version 1.1;
        proxy_set_header Connection "";

        proxy_set_header Host              $host;
        proxy_set_header X-Forwarded-For   $proxy_add_x_forwarded_for;
        proxy_set_header X-Forwarded-Proto $scheme;
        proxy_set_header X-Forwarded-Host  $host;

        proxy_connect_timeout 5s;
        proxy_send_timeout    120s;
        proxy_read_timeout    300s;
    }
}
```

```sh
sudo ln -s /etc/nginx/sites-available/kura-cms /etc/nginx/sites-enabled/
sudo nginx -t && sudo systemctl reload nginx
```

Notes:

- `$proxy_add_x_forwarded_for` appends the visitor address (`$remote_addr`) as the **last** entry: what `TRUST_PROXY=true` expects.
- If the site is served on a port other than 443 (`https://photos.example.com:8443`), use `$http_host` instead of `$host`
  in `proxy_set_header Host`: the port is part of the browser's `Origin` and must be in `Host` too.
- `proxy_request_buffering off` sends uploads to kura-cms as they arrive, so its own upload limits apply. With buffering
  on (nginx's default), nginx first writes the whole upload to `/var/lib/nginx/body`: it works too, but needs that disk space.
- Do not add `add_header Content-Security-Policy …` nor `X-Frame-Options`: kura-cms sends its own.

---

## Apache 2

Tested layout: Debian/Ubuntu package (`/etc/apache2/sites-available/`), Apache 2.4.

### 1. Modules and certificate

```sh
sudo apt install -y apache2 certbot
sudo a2enmod proxy proxy_http headers ssl rewrite http2
sudo mkdir -p /var/www/certbot
```

Start with the port 80 block only (below), reload Apache, then:

```sh
sudo certbot certonly --webroot -w /var/www/certbot -d photos.example.com --deploy-hook "systemctl reload apache2"
```

### 2. Site configuration

`/etc/apache2/sites-available/kura-cms.conf`:

```apache
# HTTP: certificate challenges, then redirect everything to HTTPS.
<VirtualHost *:80>
    ServerName photos.example.com

    Alias /.well-known/acme-challenge/ /var/www/certbot/.well-known/acme-challenge/
    <Directory /var/www/certbot>
        Require all granted
    </Directory>

    RewriteEngine On
    RewriteCond %{REQUEST_URI} !^/\.well-known/acme-challenge/
    RewriteRule ^ https://%{HTTP_HOST}%{REQUEST_URI} [R=301,L]
</VirtualHost>

<VirtualHost *:443>
    ServerName photos.example.com
    Protocols h2 http/1.1

    SSLEngine on
    SSLCertificateFile    /etc/letsencrypt/live/photos.example.com/fullchain.pem
    SSLCertificateKeyFile /etc/letsencrypt/live/photos.example.com/privkey.pem
    SSLProtocol           -all +TLSv1.2 +TLSv1.3

    # HSTS: browsers will only use HTTPS for this domain (remove while testing).
    Header always set Strict-Transport-Security "max-age=31536000"

    # Keep the browser's Host header (checked against Origin by kura-cms).
    ProxyPreserveHost On
    ProxyRequests Off
    # Adds X-Forwarded-For (visitor address appended last), X-Forwarded-Host and X-Forwarded-Server.
    ProxyAddHeaders On
    RequestHeader set X-Forwarded-Proto "https"

    # Uploads: MAX_UPLOAD_MB (256) plus the form overhead, in bytes (260 MB).
    LimitRequestBody 272629760
    # Slow uploads: allow 120 s without data (kura-cms aborts after UPLOAD_IDLE_TIMEOUT_SECS).
    RequestReadTimeout header=20-40,MinRate=500 body=120,MinRate=1
    ProxyTimeout 300

    # Pass URLs untouched (slugs and tags may contain encoded characters).
    AllowEncodedSlashes NoDecode
    ProxyPass        / http://127.0.0.1:8080/ nocanon connectiontimeout=5 timeout=300 keepalive=On
    ProxyPassReverse / http://127.0.0.1:8080/

    # Compression of text responses.
    <IfModule mod_deflate.c>
        AddOutputFilterByType DEFLATE text/html text/css text/plain application/javascript \
            application/json application/xml application/atom+xml image/svg+xml
    </IfModule>

    ErrorLog  ${APACHE_LOG_DIR}/kura-cms-error.log
    CustomLog ${APACHE_LOG_DIR}/kura-cms-access.log combined
</VirtualHost>
```

```sh
sudo a2ensite kura-cms
sudo apache2ctl configtest && sudo systemctl reload apache2
```

Notes:

- `ProxyPreserveHost On` is essential: without it, kura-cms receives `Host: 127.0.0.1:8080` and refuses every change made from
  the administration (403).
- `RequestReadTimeout` needs `mod_reqtimeout` (enabled by default on Debian). Its default (`body=20,MinRate=500`) cuts uploads
  that pause for 20 s.
- The `/.well-known/acme-challenge/` alias of the port 80 block is served by Apache itself, not proxied.
- Do not add `Header set Content-Security-Policy …` nor `X-Frame-Options`: kura-cms sends its own.

---

## Caddy

Caddy obtains and renews HTTPS certificates automatically, redirects HTTP to HTTPS, keeps the `Host` header and sets
`X-Forwarded-For` / `X-Forwarded-Proto` by default. The configuration is short.

### Caddy on the host

```sh
sudo apt install -y caddy     # or see https://caddyserver.com/docs/install
```

`/etc/caddy/Caddyfile`:

```caddy
photos.example.com {
	# Compression of text responses.
	encode zstd gzip

	# Uploads: MAX_UPLOAD_MB (256) plus the form overhead.
	request_body {
		max_size 260MB
	}

	header Strict-Transport-Security "max-age=31536000"

	reverse_proxy 127.0.0.1:8080 {
		transport http {
			dial_timeout 5s
		}
	}
}
```

```sh
sudo caddy validate --config /etc/caddy/Caddyfile && sudo systemctl reload caddy
```

Ports 80 and 443 must be open and the domain must already point to the server: Caddy requests the certificate at the first start.

`X-Forwarded-For` set by Caddy holds the visitor address as its last entry: `TRUST_PROXY=true` works as is. (Caddy ignores
the `X-Forwarded-For` sent by the visitor unless you declare `trusted_proxies`, see [Behind a CDN](#behind-a-cdn-or-a-second-proxy).)

### Caddy inside Docker Compose

Everything in containers, no proxy to install on the host. Next to `docker-compose.prod.yml`, create:

`Caddyfile`:

```caddy
photos.example.com {
	encode zstd gzip
	request_body {
		max_size 260MB
	}
	header Strict-Transport-Security "max-age=31536000"
	reverse_proxy app:8080
}
```

`docker-compose.caddy.yml`:

```yaml
# Adds Caddy in front of kura-cms; kura-cms is no longer published on the host.
services:
  app:
    ports: !reset []

  caddy:
    image: caddy:2
    restart: unless-stopped
    depends_on: [app]
    ports:
      - "80:80"
      - "443:443"
      - "443:443/udp"   # HTTP/3
    volumes:
      - ./Caddyfile:/etc/caddy/Caddyfile:ro
      - caddy-data:/data        # certificates: keep this volume
      - caddy-config:/config

volumes:
  caddy-data:
  caddy-config:
```

```sh
docker compose -f docker-compose.prod.yml -f docker-compose.caddy.yml up -d
```

`ports: !reset []` (Docker Compose 2.24+) removes the port that `docker-compose.prod.yml` publishes: kura-cms is then only
reachable through Caddy, over the Compose network. Keep `COOKIE_SECURE=true` and `TRUST_PROXY=true` in `.env`.

---

## kura-cms in Docker, proxy on the host

This is the [Docker installation](02-install-docker.md) with nginx, Apache or Caddy installed on the host. Publish kura-cms on the
loopback interface only, in `.env`:

```ini
PORT=127.0.0.1:8080
```

and use `127.0.0.1:8080` as the upstream in the proxy configuration, exactly as in the examples above.

## Behind a CDN or a second proxy

When the visitor reaches a CDN (Cloudflare, …) which then reaches your proxy, the last `X-Forwarded-For` entry added by your
proxy is the **CDN's** address, not the visitor's. Make your proxy replace its idea of the client address by the one the CDN
reports, **only for requests coming from the CDN's address ranges**:

nginx (`ngx_http_realip_module`, included in the Debian package):

```nginx
# In the server block. One line per CDN range (Cloudflare publishes them at https://www.cloudflare.com/ips/).
set_real_ip_from 173.245.48.0/20;
set_real_ip_from 103.21.244.0/22;
# …
real_ip_header CF-Connecting-IP;    # or X-Forwarded-For with "real_ip_recursive on;"
```

`$proxy_add_x_forwarded_for` then appends the real visitor address.

Apache (`a2enmod remoteip`):

```apache
RemoteIPHeader CF-Connecting-IP
RemoteIPTrustedProxy 173.245.48.0/20 103.21.244.0/22
```

Caddy (global options block, at the top of the Caddyfile):

```caddy
{
	servers {
		trusted_proxies static 173.245.48.0/20 103.21.244.0/22
		client_ip_headers CF-Connecting-IP X-Forwarded-For
	}
}
```

With Cloudflare, also set the SSL mode to **Full (strict)**, so that the connection between Cloudflare and your proxy is encrypted.

## Without a reverse proxy (native HTTPS)

kura-cms can serve HTTPS itself, for a server with nothing else on it (all variables: [Configuration](04-configuration.md#https-without-a-reverse-proxy)).
Without a proxy, nothing compresses the responses: pages and stylesheets are sent uncompressed.

**With Let's Encrypt, automatically.** The domain must point to the server, and port 443 must reach kura-cms (Let's Encrypt
checks the domain through it):

```ini
HOST=0.0.0.0
PORT=443
TLS_DOMAINS=photos.example.com
TLS_ACME_EMAIL=me@example.com
HTTP_REDIRECT_PORT=80
PUBLIC_URL=https://photos.example.com
HSTS_MAX_AGE=86400        # raise to 31536000 once everything works
```

The first certificate arrives a few seconds after the first start (log line `Let's Encrypt: …`); until then, HTTPS connections
fail. Try first with `TLS_ACME_STAGING=true` if you are unsure of the DNS: the production service limits repeated failures.

**With certificate files** (certbot, a certificate of your organisation…): `TLS_CERT=/etc/letsencrypt/live/photos.example.com/fullchain.pem`
and `TLS_KEY=/etc/letsencrypt/live/photos.example.com/privkey.pem` instead of `TLS_DOMAINS`. The user running kura-cms must be
able to read them; renewed files are picked up within 5 minutes.

**Ports below 1024.** Outside Docker, a non-root user cannot listen on 443 or 80 without a capability: add
`AmbientCapabilities=CAP_NET_BIND_SERVICE` to the systemd unit ([Install from source](03-install-from-source.md#6-systemd-service)).
With Docker, keep `PORT=8080` in the container and publish it: `ports: ["443:8080", "80:8081"]` with `HTTP_REDIRECT_PORT=8081`;
`TRUST_PROXY` must then stay `false` (nobody in front sets the forwarded headers).

Leave `TRUST_PROXY` off without a proxy: otherwise any visitor could choose the address used for login throttling.

## Checking the setup

```sh
# HTTPS answers through the proxy.
curl -fsSI https://photos.example.com/ | head -n 1

# The health check is local only (unless HEALTH_PUBLIC=true): through the proxy it answers 404.
curl -s -o /dev/null -w '%{http_code}
' https://photos.example.com/api/health

# HTTP redirects to HTTPS.
curl -sI http://photos.example.com/ | head -n 3

# kura-cms itself is not reachable from outside (run from another machine): must fail.
curl -m 5 http://photos.example.com:8080/api/health

# Canonical links use the public address.
curl -s https://photos.example.com/ | grep -o '<link rel="canonical"[^>]*>'
```

Then log in at `https://photos.example.com/admin` and change a setting: a **403** at that point means the `Host` header is
not passed through ([Troubleshooting](06-operations.md#troubleshooting)).
