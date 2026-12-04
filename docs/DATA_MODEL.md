# Data model (phase 2)

Target database: **PostgreSQL**. Migrations (`server/migration/src/`) are written with the SeaORM builder, without raw SQL,
and also replayed on in-memory SQLite in the tests.

## Principles
- No table prefix; dates as `timestamptz` (UTC) named `*_at`.
- Real foreign keys; join tables with a composite primary key.
- `internal_id` (32 chars): name of the photo's storage folder, as in Koken.
- No denormalized counters (computed). Soft delete: `deleted_at`.
- Enumerations as `smallint` with Koken's values (one Rust enum per column in `entity`).

## Created tables

| Migration | Tables |
|---|---|
| `000001_create_users` | `users` |
| `000002_create_photos` | `photos` |
| `000003_create_albums` | `albums`, `album_photos`, `album_covers` |
| `000004_create_taxonomy` | `tags`, `categories`, `photo_tags`, `album_tags`, `photo_categories`, `album_categories` |
| `000005_create_texts` | `texts`, `text_tags`, `text_categories`, `album_texts` |
| `000006_create_settings` | `settings`, `theme_settings` |
| `000007_create_auth` | `sessions`, `api_tokens` |
| `000008_create_redirects` | `redirects` (slug changes, manual redirects; phase 6e, see `docs/URLS.md`) |
| `000009_texts_blocks` | `texts.content_html`, `texts.draft_saved_at`, `texts.html_published_at` (block editor) |
| `000010_i18n` | `texts.locale`, `texts.source_id` (translation group), unique `(locale, slug)` instead of `slug`; `photo_translations`, `album_translations` (see `docs/I18N.md`) |
| `000011_photo_captured_offset` | `photos.captured_offset` (camera time zone, minutes east of UTC; see below) |
| `000012_theme_settings_translations` | `theme_settings.translations` (texts of the `translatable` theme fields in the languages other than the default one; see `docs/I18N.md`, "Theme settings") |
| `000013_category_translations` | `category_translations` (title of a category per language; see `docs/I18N.md`, "Category titles") |

## Enumerations (same values as Koken)

- `visibility`: 0 public, 1 unlisted, 2 private.
- `file_type`: 0 image, 1 video/other, 2 audio.
- `max_download`: index into `none, original, huge, xlarge, large, medium_large, medium`.
- `album_type`: 0 standard, 1 *smart* (postponed), 2 *set*.
- `texts.kind`: 0 essay, 1 page.
- `license`: `all` or `x,y` with x ∈ {y, n} (commercial use) and y ∈ {y, s, n} (modifications: yes, share alike, no).
- `photos.focal_point`: JSON `{"x":50,"y":50}` (percentages), Koken's format, kept as is.
- `photos.captured_at` + `photos.captured_offset`: PostgreSQL's `timestamptz` keeps the **instant** but not the offset it was written
  with (SQLite kept it, which hid the problem until the tests ran on PostgreSQL). The camera's time zone is stored apart, in
  minutes (`+02:00` = 120; `NULL` = unknown, shown in UTC). **Always read it through `photos::Model::captured_local()`** (API, site,
  archive); every write of `captured_at` also writes `captured_offset` (`photos::offset_of`). Sorting and filters use the instant.
- Files: `originals/aa/bb/<internal_id>/<filename>`; `photos.filename` is the cleaned name.
- `visibility = 1` (unlisted): invisible to an anonymous visitor, like private (phase 4 decision, see `ROADMAP.md`).
- `api_tokens.scope`: 0 read only, 1 read and write.
- `users.public_display`: `both`, `first`, `last`.

