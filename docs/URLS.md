# Public URLs and SEO

Decision: **simple** URLs; a 301 redirect after every slug change, and manual redirects, to keep the search ranking.
The code is in `server/api/src/urls.rs` (scheme) and `server/api/src/redirects.rs` (redirects).

## Scheme

| Content | Canonical URL |
|---|---|
| Home | `/` |
| All photos | `/photos` (pagination: `?page=2`) |
| Photo | `/photos/{slug}` |
| Photo in an album | `/albums/{album-slug}/photos/{slug}`: previous / next in the album's order; the canonical tag stays `/photos/{slug}` (a photo in several albums is one page to index). Old form `/photos/{slug}?album={album-slug}`: 301 to it |
| Albums | `/albums`, `/albums/{slug}` |
| Featured albums and photos | `/featured` (pagination: `?page=2`; 404 when nothing is featured; in the sitemap only when something is) |
| Essays | `/essays`, `/essays/{slug}` |
| Page | `/{slug}` (e.g. `/about`) |
| Tag / category | `/tags/{name}` (encoded), `/categories/{slug}` |
| Feed, sitemap, robots | `/feed.xml`, `/feed/essays.xml`, `/sitemap.xml`, `/robots.txt` |
| Site icon | `/favicon.ico`, `/apple-touch-icon.png`, `/site-icon/icon-{size}.png?v=…` (never prefixed by a language; `docs/THEMES.md`, "Site icon") |
| Site logo | `/site-logo/{light,dark}-{height}.png?v=…` (never prefixed by a language; `docs/THEMES.md`, "Site logo") |
| Images | `/media/{id}/{preset}.jpg` (outside page SEO) |
| API | `/api/...` |
| Other language | same URL prefixed with the language segment: `/en`, `/en/photos/{slug}`, `/pt-br/{page-slug}` (default language: no prefix; see `docs/I18N.md`) |

## SEO rules
1. **A single canonical URL per content item**, without a trailing slash. Any other form redirects with 301 (in **a single hop**).
2. Redirects keep the query string (`?utm=…`, `?page=2`).
3. **Never a chain nor a loop**: when a slug changes, old redirects point directly to the final
   destination; going back to an old slug deletes the matching redirect.
4. Non-public content (unlisted, private, deleted, scheduled) is **never** redirected: 404, as for an unknown URL.
   A real 404 code is returned (no "soft 404").
5. Pages live at the root: the first segments `api`, `media`, `albums`, `photos`, `essays`, `tags`, `categories`,
   `feed`, `admin`… are **reserved** (see `urls::is_reserved`); a page cannot take them as a slug (409;
   derived from the title, "Albums" becomes `albums-page`).
6. Slugs are lowercase ASCII (`nebuleuse-d-orion`); only tags are percent-encoded.

## Redirects

### Automatic (slug change)
`PATCH` of a photo, an album or a text whose slug changes → `redirects` row (`source = slug_change`). An essay
turned into a page (or the reverse) also changes URL: the old one is redirected.

### Photo in an album
`/albums/{album}/photos/{photo}` follows renames in **a single hop**: a renamed album or photo (or both) redirects straight to the
final address, from the path form and from the old `?album=` form. An album that does not (or no longer) hold the photo answers
**302** to `/photos/{photo}` (the photo may be added back); an unknown, private or hidden album answers exactly the same, so the
address reveals nothing about it. A photo that is not public: 404, whatever the album.

### Trailing slash
`/albums/{slug}/`, `/essays/{slug}/`, `/tags/…/`, `/categories/…/`: redirected to the same URL without the trailing "/".

### Manual redirects
`redirects` table (`from_path`, `to_path`, `status` 301/302/307/308, `source`, `hits`, `last_hit_at`), managed through
`GET/POST /api/redirects` and `DELETE /api/redirects/{id}`. The `hits` counter tells which old URLs are still
followed.

## Still to do
Done (phase 6): public pages (MiniJinja theme), `<link rel="canonical">`, `rel="prev/next"`, `sitemap.xml`, `robots.txt`,
Atom feeds, theme 404 page (real 404 code), structured data (JSON-LD).
Done (i18n lot 2): language prefixes, `hreflang` alternates, multilingual sitemap.
Remaining: search page, sitemap index beyond 50,000 URLs.

## Caveat
A redirect created on a slug change exposes the new slug to whoever knows the old one, even if the content is
private: harmless for public content, to keep in mind for private content.
