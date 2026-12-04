# Administration login

`/admin/login` is an **HTML form rendered by the server**, deliberately not a single-page application: no JavaScript, no
dependency, no link with the site's active theme. Code: `server/api/src/admin/`. The API (`/api`) accepts the same session (cookie).

## Templates and style (editable without recompiling)
- MiniJinja templates on disk: `{THEMES_DIR}/admin/templates/` (`base.html`, `login.html`, `console.html`, `message.html`, `_macros.html`;
  `password_lost.html` and `password_recovery.html` are ready but **no route serves them yet**). Code: `admin/pages.rs`.
- MiniJinja environment **separate** from the themes: no inheritance, no `url_for`, no `site`. Variables: `title`, `css` (common) + those of
  each page (header of each template). Automatic escaping (`& < > " '`); never use `|safe` on an entered value.
- `admin` is a **reserved name** in `THEMES_DIR`: never listed, activated or served as a theme (`/themes/admin/…` → 404). Its
  `assets/` files are served under `/admin/assets/…`.
- At startup, the server **refuses to start** if a required template is missing or if a `.html` of the folder does not compile.
- `THEME_RELOAD=true`: templates re-read on every request (like themes).
- **Languages**: texts in Fluent catalogs `{THEMES_DIR}/admin/locales/<code>.ftl` (`en`, `fr`; `t("key")` in templates, server error
  messages translated too). Language of a page: `?lng=xx` (explicit choice, stored in the `kura_lang` cookie: `Path=/admin`, `SameSite=Lax`,
  one year, not `HttpOnly` so that the backoffice can reuse it) → that cookie → `Accept-Language` (`i18n::negotiate`) → English. Only languages
  that have a catalog are offered. The login page shows a switcher (plain links, no script) that keeps `next`. Responses: `Vary: Accept-Language, Cookie`.
  A catalog that does not parse prevents the startup, like a broken template. Adding a language = adding `<code>.ftl`.
- CSS: Tailwind sources in `themes/admin/theme.css` (colors shared with the backoffice: `themes/common/theme.css`), compiled
  to `server/themes/admin/assets/style.css` (versioned) by `yarn css:build` / `yarn css:watch` at the root. See `docs/THEMES.md`.

## Pages
| Page | Role |
|---|---|
| `GET /admin/login` | form (sends back to `/admin` if already logged in) |
| `POST /admin/login` | handles the form; `303` to `next` (default `/admin`) |
| `GET /admin`, `GET /admin/*` | administration application (SolidJS, `docs/BACKOFFICE.md`) served from `ADMIN_DIR`; fallback console only if the application is not built; without a session: `303` to the login |
| `GET /admin/app-assets/*` | built files of the application (and `canvas.js` / `canvas.css` of the text editor) |
| `POST /admin/logout` | closes the session; CSRF-protected (there is no `GET` logout) |
| `GET /admin/assets/*` | files of `{THEMES_DIR}/admin/assets` (`style.css?v=…`: pages have no inline style) |

## Protections
- **CSRF**: random token in a `kura_cms_csrf` cookie (`HttpOnly`, `SameSite=Strict`, `Path=/admin`) **and** in a hidden field; both
  must be identical (constant-time comparison). The `Origin` header, if present, must designate the server.
- **Brute force**: 5 failures per account and 20 per IP over 15 minutes (`429` + `Retry-After`), counters shared with `POST /api/sessions`.
  Even with the right password, a locked account stays locked. A successful login resets the account counter.
  Each attempt is **counted before** the password check (`Throttle::begin`, atomic): a burst of parallel requests gets no
  more guesses than sequential ones. IPv6 is counted per `/64`. When the table is full (50,000 counters), finished windows,
  then counters that lock nothing, then IP counters are forgotten first: flooding it does not unlock an account.
- **Account enumeration**: same message ("Invalid credentials.") and same computation time whether the e-mail exists or not.
- **Open redirect**: `next` can only designate `/admin` or a page below it; everything else falls back to `/admin`.
- **Session fixation**: new session and new CSRF token on every login.
- **Injection**: every value shown again (entered e-mail) is escaped by MiniJinja; the password is never sent back.
- **Headers**: `Content-Security-Policy: default-src 'none'; style-src 'self'; img-src 'self'; font-src 'self'; form-action 'self'; frame-ancestors 'none'; base-uri 'none'`,
  `X-Frame-Options: DENY`, `Referrer-Policy: same-origin` (not `no-referrer`: Firefox would then send `Origin: null` on the form, which the CSRF check rejects), `Cache-Control: no-store`, `X-Content-Type-Options: nosniff`.
- Administration pages are never cached nor indexed (`noindex`, `Disallow: /admin`).
- The session cookie is the same as for the API: `HttpOnly`, `SameSite=Lax` (and not `Strict`, so that links to `/admin` from
  another site stay usable), `Secure` if `COOKIE_SECURE=true`.

## Deployment (read this)
| Variable | Why |
|---|---|
| `COOKIE_SECURE=true` | **required over HTTPS**: adds `Secure` to the cookies |
| `TRUST_PROXY=true` | **required behind a reverse proxy**: reads `X-Forwarded-For` for per-IP throttling. Without it, every visitor has the proxy's address and 20 failures lock everyone out. Enable it **only** behind a trusted proxy: the server reads the **last** entry, the one the proxy appends (the first ones come from the client) |
| `HEALTH_PUBLIC=true` | optional: `/api/health` for anyone (external monitor). By default only a local caller (loopback, no proxy header) gets it, others a 404: the running version is not public |
| `PUBLIC_URL=https://…` | canonical links, sitemap, feeds; avoids depending on the `Host` header (`X-Forwarded-Proto` / `X-Forwarded-Host` are only read with `TRUST_PROXY=true`; a warning is logged at startup without `PUBLIC_URL`) |

Accepted limits: attempt counters **in memory** (reset on restart, not shared across instances); no two-factor
authentication nor password reset by e-mail (`cargo run -- set-password --email <email>` on the command line).

## Phase 7
Done: the SolidJS application replaced the console on `/admin`; `/admin/login` stays rendered server-side, without JavaScript.
