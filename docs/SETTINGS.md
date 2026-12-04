# Settings

**Settings** screen of the backoffice (`/admin/settings/…`): only the essentials, fitted to this project (Koken also offered Console, Applications, Plugins, time
zone, Twitter and Facebook: no equivalent here). Stored in the `settings` table; `GET/PUT/DELETE /api/settings/{key}`.
What the public sees is edited in the **Site** section (`/admin/site/…`, `docs/BACKOFFICE.md`): **Site publication** and **SEO** (moved there from
the Settings on 22/11/2026), next to Themes and Redirects. They use the same keys and the same validation (table below).

| Page | Content |
|---|---|
| **Administrator** | first name, last name, login e-mail, password (10 characters, closes the other sessions), public profile (name, display, e-mail): `PATCH /api/me`, `PUT /api/me/password` |
| **Import** | default values of new content (below) |
| **Images** | JPEG and WebP quality; flushing the image cache to apply a change to existing images |
| **API tokens** | create (name, rights, expiry), view, revoke; the secret is shown only once |
| **System** | version, database, content, image cache size, page cache flush, OpenAPI contract |

## Keys validated by the server
An invalid value is rejected (400, explicit message) and overwrites nothing. Other keys stay free (extensions).

| Key | Value | Default |
|---|---|---|
| `site.seo` | per language: `{"fr": {"title", "description", "keywords"}}` (120 / 300 / 300 chars, every field optional; see `docs/I18N.md`) | — |
| `site.code` | `{"head", "body", "resources": [{"kind", "url", "defer", "async", "attributes"}]}`: code and resources of every public page (`docs/THEMES.md`, "Site code"); **session only** (403 with an API token) | — |
| `site.title` | text, 120 chars (**fallback** of `site.seo`, no longer edited by the backoffice) | — |
| `site.description` | text, 300 chars (fallback of `site.seo`) | — |
| `site.copyright` | text, 200 chars | — |
| `site.icon` | `{"version"}` of the uploaded site icon: **written only by `POST|DELETE /api/site/icon`** (the settings API refuses it, 400; `docs/THEMES.md`, "Site icon") | — (theme icon) |
| `site.logo`, `site.logo_dark` | `{"version", "width", "height"}` of the uploaded logo and of its dark variant: **written only by `POST|DELETE /api/site/logo/{light|dark}`** (the settings API refuses them, 400; `docs/THEMES.md`, "Site logo") | — (no logo) |
| `site.language` | default language: BCP 47 code in canonical case (`fr`, `en-GB`, `pt-BR`, `zh-Hant`) | `en` |
| `site.languages` | enabled languages: array of 1 to 20 distinct codes; the default language is always enabled (`docs/I18N.md`) | `[site.language]` |
| `image.jpeg_quality`, `image.webp_quality` | integer 10–100 (the interface offers 50–100) | 85, 80 |
| `import.visibility` | `public` · `unlisted` · `private` | **`private`** |
| `import.collection_visibility` | same, for albums and sets created without a visibility | **`private`** |
| `import.license` | `all` or `y,y` `y,s` `y,n` `n,y` `n,s` `n,n` | `all` |
| `import.max_download` | `none` `original` `huge` `xlarge` `large` `medium_large` `medium` | `none` |
| `import.published_from_capture` | boolean: publication date = capture date (if any) | `false` |

Rules: **everything is private until decided otherwise**; an explicit visibility (`visibility` field of the upload, of the album creation) wins over the setting;
a setting that became invalid in the database falls back to the default (never an error on import). Dropping files on the grid forces no visibility: the server applies the setting.

## Maintenance
`GET /api/system` · `POST /api/maintenance/image-cache/purge` (deletes every derivative; originals stay; recreated on demand) · `POST /api/maintenance/page-cache/purge`.
