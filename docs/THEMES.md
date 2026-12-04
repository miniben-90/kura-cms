# Public site themes

The public site is never hard-coded: it is rendered by a **theme** (MiniJinja), a folder **on disk**
(nothing is embedded in the binary). The core provides the data and the helper functions; the theme only decides
the presentation. Code: `server/api/src/theme/` (engine) and `server/api/src/site/` (pages). Bundled theme:
`server/themes/default/`.

## Structure of a theme

```
themes/<name>/
├── theme.toml              manifest
├── settings.schema.json    editable settings (optional)
├── templates/              templates: base.html, home.html, photo.html, partials/…
├── locales/                interface texts per language: en.ftl, fr.ftl… (Fluent, optional)
└── assets/                 CSS, JS, fonts, images (served under /themes/<name>/assets/…)
    └── icons/              optional default site icon: favicon.ico, icon-32.png, icon-180.png, icon-192.png, icon-512.png
```

`theme.toml`:
```toml
name        = "my-theme"        # must be the folder name (a-z, 0-9, - and _)
version     = "1.0.0"
author      = "…"
api_version = 1                 # version of the contract below; rejected if different
parent      = "default"         # optional: theme to inherit from
```

## Inheritance and fallback
A file is looked up in the active theme, then in its parent, then in `default`. A child theme only overrides what
it changes. A parent template doing `{% extends "base.html" %}` uses the child's `base.html` if it exists.
Assets are served per theme: `asset("style.css")` returns the URL of the theme that actually contains the file.
The `admin` folder of `THEMES_DIR` is **reserved** to the administration pages (see `docs/ADMIN.md`): it is not a theme.
The active theme is the `site.theme` setting; if it is missing, incompatible or broken, **the site falls back to `default`**
(error logged). The server **refuses to start** if `default` is missing or if one of its templates does not compile.

## Settings (`settings.schema.json`)
Example (the bundled `default` theme declares `header_brand`, `layout`, `photos_per_page`, `home_photos`, `essays_per_page`, `hero_eyebrow`,
`hero_title`, `tagline`, `show_exif`, `protect_images`; see its file and "Design of the default theme" below):
```json
{ "fields": [
  { "key": "accent_color", "type": "color",   "label": "Accent color", "default": "#2f4fd8" },
  { "key": "photos_per_page", "type": "number", "default": 24, "min": 6, "max": 100 },
  { "key": "show_exif", "type": "boolean", "default": true },
  { "key": "layout", "type": "select", "options": ["masonry", "grid"], "default": "masonry" },
  { "key": "tagline", "type": "text", "translatable": true, "default": "" }
] }
```
Types: `text` (500 chars max), `color` (`#rrggbb` only, so no CSS injection), `number`, `boolean`, `select`.

**Labels per language.** Site → Themes shows the labels in the **administration's** language (not the site's): the API takes
`?lang=` (`GET /api/themes/{name}`, also the PUT of the settings and the activation; missing or invalid: English) and answers with
the schema labelled by `SettingsSchema::labelled`. A field's label is the message `setting-<key>` of the theme catalogs
(`locales/<lang>.ftl`: the language, its base language, then `en`; the theme first, then its parents, so a child can rename a
parent's setting), otherwise the schema's own `label`, otherwise the key. The options of a `select` are the message's **attributes**,
returned as `option_labels` (the option itself when missing; the stored value is always the option):
```ftl
setting-layout = Grid layout
    .masonry = Masonry
    .grid = Grid
```
`option_labels` is never read from `settings.schema.json`. The `default` theme labels its nine settings in its 24 catalogs; the
catalog test checks that every catalog has the attributes of English.

**Translatable texts.** `"translatable": true` (on `text` fields only; on another type the schema is refused) gives the field one
value per site language: the value is the text of the **default** language, and the owner types the others in the language tabs of
Site → Themes. `theme.settings.<key>` is already in the page language: its own text, otherwise the default language's, otherwise
the schema default (templates need no change). Use it for any text shown to visitors (titles, taglines, labels); leave it off for
values that do not depend on the language (an identifier, a handle, a URL). The default theme declares `hero_eyebrow`, `hero_title`
and `tagline` translatable. Storage and rules: `docs/I18N.md`, "Theme settings".
Stored values (`theme_settings` table) are validated on every render: an invalid value is replaced by the
default. They are available in `theme.settings`. A child theme with its own `settings.schema.json` uses **only** its own
fields (no merge with the parent's); without one, it inherits the parent's schema.

**Accent color (opt-in).** The `default` theme sets `--accent` in its CSS (derived from `--primary`, light and dark
values): it is not one of its settings. Its `base.html` still has a hook: if the active theme declares a field
`accent_color` (type `color`), `<head>` gets `<style>:root { --accent: … }</style>` with the chosen value, which overrides
the CSS in both color schemes. So a child theme of `default` only has to declare the field to let the owner choose the color:
```json
{ "fields": [ { "key": "accent_color", "type": "color", "label": "Accent color", "default": "#2f4fd8" } ] }
```
(add the parent's other fields to its schema if they should stay editable). The canvas of the text editor allows that inline
`<style>` by its hash (`docs/TEXTS.md`). Text on an accent background (solid button block, current page of the pagination)
uses `--accent-foreground` (Tailwind `text-accent-foreground`): white in light mode, the dark page background in dark mode,
chosen for the CSS accent. A theme that lets the owner pick the accent should also set `--accent-foreground` in its CSS
(for instance `#fff` in both schemes for a mid-tone color) so that this text stays readable (WCAG AA: 4.5:1).

## Data given to templates (api_version 1)

In **every** template:

| Variable | Content |
|---|---|
| `site` | `title`, `description`, `keywords` (per page language: `site.seo`, see `docs/I18N.md`), `language` (**default** language of the site), `base_url`, `copyright` (`site.copyright` setting, empty string if missing), `author` (`{name, email}`: public name of the site owner, the first account, as its `public_display` asks, otherwise the site title; `email` = its public e-mail or `null`: the credit of the photos), `icon` (URL of the site icon at 512 px, `none` without one; the `<link>` tags are added by the server: see "Site icon"), `logo` (`src`, `srcset`, `width`, `height`, `dark` with the same fields or `none`; `none` without a logo: see "Site logo") |
| `locale` | language of the page (`fr`, `en-GB`): use it for `<html lang>` (`docs/I18N.md`) |
| `languages` | `[{code, name, url, current, available}]`: language switcher (`name` in the language itself; the page in each enabled language, otherwise that language's home; a photo seen in an album stays in the album: `/en/albums/{album}/photos/{photo}`, while `seo.alternates` keep the canonical URL) |
| `nav` | `[{title, url}]`: published pages of the page language |
| `theme` | `name`, `version`, `settings` |
| `seo` | `title` (without the site name), `description`, `canonical` (absolute), `robots`, `og_type`, `og_image`, `og_image_width`, `og_image_height`, `prev`, `next`, `json_ld` (JSON ready to be placed in `<script type="application/ld+json">`, with `\|safe`), `alternates` (`[{locale, url}]`, absolute: `hreflang` links) |

Per template:

| Template | Variables |
|---|---|
| `home.html` | `photos`, `featured` (bool), `essays`, `albums` |
| `photos.html` | `photos`, `pagination` |
| `photo.html` | `photo`, `tags`, `categories`, `albums`, `context`, `exif` |
| `albums.html` | `albums` |
| `featured.html` | `albums` (featured albums at any depth, first page only, at most 60), `photos` (featured photos), `pagination`. Order: the one chosen in the administration (`queries::featured_order`: items not placed by hand yet first, most recently featured first, then the manual order). The home's featured `photos` use the same order. Answers 404 when nothing is featured |
| `album.html` | `album`, `is_set`, `breadcrumbs`, `children`, `photos`, `pagination` |
| `essays.html` | `essays`, `pagination` |
| `essay.html`, `page.html` | `text`, `featured_photo`, `tags` |
| `tag.html` | `tag {name,url}`, `photos`, `essays`, `pagination` |
| `category.html` | `category {title,slug,url}` (title in the page language), `photos`, `essays`, `pagination` |
| `404.html` | (common variables). The default theme splits its title (`not-found-title`) on `|` into lines, like the home title |

**Body of a text**: use `{{ text.body|safe }}` (HTML already cleaned by the server). `text.content` stays the fallback Markdown. The blocks' HTML
only uses `kura-*` classes (see `docs/TEXTS.md`): a theme styles them in its stylesheet (model: `themes/default/theme.css`).
The title of a text carries the `data-title` attribute (`<h1 data-title>`): the editor updates it live in the canvas. A theme that omits it stays
functional, but the title only refreshes there on reload.

Objects:
- **photo**: fields of the public API (`title`, `slug`, `caption`, `captured_at`, `published_at`, `width`, `height`, `license`,
  `focal_point`, `has_exif`…) + `url`, `alt`, `media_id`, `media_version`. No `internal_id` nor `filename`.
  `download`: `null`, or what the photo's **Download** setting (`max_download`) offers visitors: `{url, width, height, original}`
  (the original file, or the largest JPEG allowed, e.g. `large.jpg` for "Large"; `width`/`height` may be `null`). Link to `download.url` as is
  (the default theme: a button on the photo page, keys `download`, `download-original`, `download-size`).
  `copyright_year` (capture year, otherwise publication, otherwise upload) and `creative_commons` (`{name, url}`, e.g. `CC BY-SA 4.0` and its
  official page; `null` = all rights reserved): with `site.author`, the credit line "© 2024 Name · license" of the default theme
  (key `all-rights-reserved`). The photo page's JSON-LD carries `creator`, `copyrightHolder`, `creditText`, `copyrightYear`, `copyrightNotice`
  and, for a Creative Commons photo, `license`.
- **album**: API fields + `url`, `cover` (photo), `photo_count`. `cover`: the chosen photo (public), otherwise the album's first photo; a set takes that of its first visible child album (3 levels). `null` only if nothing is visible. **text**: API fields + `url` (never a draft).
- **pagination**: `page`, `per_page`, `total`, `total_pages`, `prev_url`, `next_url`, `pages [{number,url,current}]`.
- **context** (photo page seen in an album, `/albums/{album}/photos/{photo}`): `null` or `{album {title,url}, prev_url, next_url, position, count}`;
  `prev_url` / `next_url` stay in the album (same form).
- **exif**: `null` or `{has_exif, has_iptc, orientation, captured_at, description, camera {make, model, lens_model,
  focal_length, f_number, exposure_time, iso, exposure_bias, software}, iptc {…}}`. Never GPS on the public site.

A visitor always sees the same thing: **never non-public content**, even for a logged-in administrator.

## Functions and filters

| | |
|---|---|
| `url_for("photo", slug=…, album=…)` | `home`, `photos`, `albums`, `essays`, `featured`, `feed`, `photo`, `album`, `essay`, `page`, `category`, `tag`; `page=n` adds `?page=n`; `url_for("photo", slug=…, album=…)` gives `/albums/{album}/photos/{slug}` (ignored for other types) |
| `image_url(photo, "medium", format="webp", crop=true, hires=true)` | presets: `tiny small medium medium_large large xlarge huge` |
| `srcset(photo, format="webp")` | sizes actually available, without duplicates or upscaling |
| `asset("style.css")` | versioned URL (`?v=`) of a theme file |
| `\|markdown` | Markdown → HTML; **raw HTML removed**, `javascript:` links neutralized |
| `\|plain`, `\|excerpt(160)` | plain text; excerpt cut at a word boundary |
| `t("key", count=n, name=…)` | text of the theme catalogs `locales/<code>.ftl` (Fluent) in the page language, with fallbacks (`docs/I18N.md`). The server uses the same catalogs for the texts it writes itself: `photos`, `albums`, `essays`, `featured`, `photo`, `essay`, `page-not-found`, `title-page` (`$title`, `$page`), `feed-essays` (`$site`), `default-site-title`; a theme may override them, `default` provides them |
| `\|format_date("long")` | date in the page language with ICU (`full`, `long`, `medium`, `short`; `locale="de"` to force) |
| `\|date("%-d %B %Y", lang="fr")` | `strftime`; `lang="fr"` translates months and days (kept for compatibility: prefer `format_date`) |

Templates **never** write URLs by hand: `url_for` and the `url` fields carry the language prefix of the page (`/en/photos`). HTML escaping is automatic (`& < > " '`, leaving `/` untouched).
The bundled templates (default theme, administration pages) are in English.

## Reusable components (`default` theme)

The `default` theme ships its building blocks in `templates/partials/`. Thanks to the fallback (active → parent → `default`),
**every theme can use them without copying them**: a custom theme writes only its layout and calls the components.
Their names, arguments and the HTML they produce are part of the theme contract: renaming or removing one is a breaking change.

### `partials/head.html` (include)

Everything a page needs in `<head>`: `charset` and `viewport`, `<title>`, description and keywords, canonical, `robots`,
`prev`/`next`, `hreflang` alternates (with `x-default`), Open Graph and Twitter card, JSON-LD, Atom feed link, `style.css`,
the `accent_color` setting and the `protect_images` script. It reads the page variables (`seo`, `site`, `theme`, `locale`),
so it is **included**, not imported. A theme with its own `base.html` keeps all of it, and its future fixes, with one line:

```jinja
<head>
  {% include "partials/head.html" %}
  <link rel="stylesheet" href="{{ asset('my-extra.css') }}">   {# the theme's own additions #}
</head>
```

### `partials/listing.html` (layout)

Layout of the tag and category pages: a title, the photo grid with its pagination, then the essays. It extends `base.html`
(the child's `base.html` if it has one). A page extends it and fills two blocks (and optionally `listing_eyebrow`, the small label
above the title):

```jinja
{% extends "partials/listing.html" %}
{% block body_class %}tag{% endblock %}
{% block listing_title %}#{{ tag.name }}{% endblock %}
```

### `partials/ui.html` (macros)

Imported with `{% import "partials/ui.html" as ui %}`. Macros **do not see the page variables**: pass everything as arguments
(the `t`, `url_for`, `image_url`, `srcset` and `asset` functions are available inside them).

| Macro | Produces |
|---|---|
| `ui.picture(photo, sizes="100vw", eager=false)` | Responsive `<picture>` (WebP + JPEG `srcset`, `width`/`height`, `alt`) in an `.img-frame` with loading dots. `eager=true` for the main image of the page (`fetchpriority="high"`), lazy loading otherwise |
| `ui.icon(name)` | Inline SVG icon (`arrow-up-right`, `arrow-left`, `arrow-right`, `download`, `close`), `class="icon"`: size and color of the text, `aria-hidden` |
| `ui.pad(n)` | The number on two digits (`01`, `12`): section numbers, positions, counts |
| `ui.section_head(number, label, title=none, more_url=none, more_label=none, note=none)` | `<div class="section-head">`: label `01 / Label` (`number=none`: the label alone, `.eyebrow`), optional `<h2>`, on the right a link with an arrow (`more_url`) or a short text (`note`) |
| `ui.page_head(title, eyebrow=none, lead=none)` | `<header class="page-head">`: optional label, the `<h1>` (plain, no attribute), optional text on the right |
| `ui.shot(photo, sizes="100vw", eager=false, main=false)` | `<figure class="shot">`: linked picture, title and the start of the caption below (home page; `main`: the large one) |
| `ui.grid(photos, layout="masonry", album=none)` | `<ul class="photo-grid photo-grid--{layout}">` of linked pictures; with `album=slug`, the links open the photo in that album's context (previous/next) |
| `ui.album_cards(albums, large=false)` | `<ul class="cards">` of `<li class="card">`: cover (or `.card__empty`), title with an arrow, summary and photo count; `large=true` (`cards--large`): two columns and serif titles |
| `ui.pagination(pagination)` | `<nav class="pagination">` with previous/next and page numbers; nothing when there is a single page |
| `ui.essay_list(essays)` | `<ul class="essays">`: date, title, excerpt (`excerpt` field, otherwise the first 200 characters) |
| `ui.nav_links(nav, link_class=none, here=none)` | Only the links of the main menu: photos, albums, essays, then the menu pages (`nav`). The same macro serves a desktop bar and a mobile menu. `here` = path of the page (`base.html` derives it from `seo.canonical`): the link of the current section, or of a page below it (`/photos/…` for Photos), gets `aria-current="page"` |
| `ui.language_switcher(languages, class=none, link_class=none, current_class="font-bold")` | `<nav>` of the site languages, the current one with `current_class` and `aria-current`; nothing on a single-language site |
| `ui.featured_photo(featured_photo)` | `<figure class="photo__figure">` with the featured photo of an essay or a page; nothing without one |
| `ui.taxonomy(categories=[], tags=[])` | `<p class="taxonomy">` of category and tag links (`.pill`, `.pill--tag`, `rel="tag"`); nothing when both are empty |

Example, a minimal custom `base.html`:

```jinja
<!doctype html>
<html lang="{{ locale }}">
{% import "partials/ui.html" as ui -%}
<head>{% include "partials/head.html" %}</head>
<body class="page-{% block body_class %}default{% endblock %}">
  <header>
    <a href="{{ url_for('home') }}">{{ site.title }}</a>
    <nav aria-label="{{ t('nav-main') }}">{{ ui.nav_links(nav, link_class="menu-link") }}</nav>
  </header>
  <main id="content">{% block content %}{% endblock %}</main>
  <footer>{{ ui.language_switcher(languages, class="langs") }}</footer>
</body>
</html>
```

**Overriding a component**: a theme's `partials/ui.html` replaces the **whole** file (every macro), so copy `default`'s
version and change what you need. The CSS classes produced (`photo-grid`, `cards`, `pill`…) are styled by `default`'s
`style.css`; a theme with its own stylesheet must style them.

## Developing a theme
- `THEME_RELOAD=true` reloads templates and manifest on every request: **no need to restart `cargo`** to change a theme.
- **CSS of the bundled themes (Tailwind 4)**: sources are at the repository root, `themes/<name>/theme.css` (`default`, `admin` = login
  pages, `common` = colors shared with the backoffice). They are compiled to `server/themes/<name>/assets/style.css`,
  **versioned** (the server and `cargo test` do not need Node; the CI checks it is up to date):
  ```sh
  yarn css:watch                                   # at the root: recompiles on every change
  cd server && THEME_RELOAD=true cargo run         # templates re-read on every request
  yarn css:build                                   # minified output, to commit before pushing
  ```
  Rules (in `default`, `admin` and `common`) are written with **`@apply`** (Tailwind utilities, theme tokens such as `text-muted-foreground`, `max-w-(--measure)`,
  arbitrary values like `text-[0.9rem]` when no step of the scale matches); plain CSS only where no utility exists (`@keyframes`,
  `animation-delay`, `-webkit-touch-callout`, `scrollbar-width`/`scrollbar-color`, a transition with two durations). Tailwind only reads the templates (`@source`):
  classes produced by the server (`kura-*` text blocks, pagination…) are defined in `@layer components` (`@apply` is compiled
  whether or not a template uses the class). Pitfalls: `size-*` is width + height (font size = `text-*`); `scale-*` and
  `translate-*` set the `scale` / `translate` properties, so a transition must name them (`transition-[scale]`); `hover:` in
  `@apply` only applies on devices that can hover. Avoid class names that are also Tailwind utilities (`grid`, `flex`, `hidden`…):
  utilities win (hence `photo-grid`). No JavaScript on the site: dark mode through `prefers-color-scheme`, mobile menu as
  `<details>`. `--accent` (set in `theme.css`, or by an `accent_color` setting, see "Settings") is exposed as the Tailwind color `accent` (`text-accent`, `bg-accent`).
- **Images**: always through the `picture` macro (`partials/ui.html`). It puts the image in an `.img-frame` frame with three loading
  dots (`.img-loader`, appearing one after the other) **behind** the image: pure CSS, the image covers them as soon as it is displayed
  (CSS cannot know that an image is loaded). The space is reserved by `width`/`height`: do not put `width: auto` on a theme
  image (the height would drop to 0 while loading), nor an opaque background on the `<img>` (it would hide the dots). Animation off with
  `prefers-reduced-motion`. Text block images (`kura-image`, HTML produced by the server) do not have this frame.
- `yarn css:watch` and `yarn css:build` produce the same (minified) output: what is committed passes the CI check.
- **Do not run an HTML formatter (Prettier…) on templates**: it breaks the MiniJinja syntax (`{{ … }}` inside `<style>` in particular).
  `.prettierignore` excludes them.
- `DUMP_DIR=/tmp/pages cargo test -p api --test integration dump_pages` writes the rendered pages to open them in a browser.
- Template errors (syntax, missing variable in a function call…) appear in the logs with the file name.

## Site code (analytics, fonts, scripts)
The `site.code` setting (Site → **Code and resources** in the backoffice) adds code to **every public page**, whatever the theme:
the server inserts it into the rendered page (`api/src/site/code.rs`), so a theme has nothing to do.
- `resources`: `script`, `module`, `stylesheet`, `preconnect`, `font` (preload) by **https://** address, with `defer`/`async` for scripts and
  extra attributes from an allow list (`data-*`, `crossorigin`, `integrity`, `referrerpolicy`, `id`): built and escaped by the server, before `</head>`.
- `head` / `body`: raw HTML inserted **as written** before `</head>` / `</body>` (e.g. the configuration snippet of Google Analytics), 32 KB each.
- Public pages only (404 included): never the text editor canvas nor its preview (strict CSP, no tracking of the administrator), never the
  administration pages. Feeds and the sitemap are not HTML pages and get nothing.
- Writing it requires a **console session** (403 with an API token): a stolen token cannot add a script to the site. It is trusted code, like a theme.
- Public pages have no `script-src` restriction (only `frame-ancestors`, `base-uri`, `object-src`): if one is added later, it must allow these resources.

## Site icon (favicon)
Uploaded in the backoffice (Site → **Site publication**, `POST /api/site/icon`, `api/src/site/icon.rs`): PNG, JPEG, WebP or GIF, 5 MB at most, longer
side at least 64 px (512 × 512 recommended). **SVG is refused** (it can hold scripts and would be served from the site's origin). The server makes
every size **once**, at upload: `favicon.ico` (16, 32, 48 px) and PNGs of 32, 180 (Apple touch icon), 192 and 512 px; a non-square image is
fitted **whole** on a transparent square. Files: `{STORAGE_DIR}/site/icon/<version>/` (a new version is written, then the `site.icon` setting
switches to it, then the old folder is removed). Requires a console session (403 with an API token).
- **Without an uploaded icon**, the theme's own is used: `assets/icons/` of the first theme of the chain that has `favicon.ico` (active → parents
  → `default`). The bundled theme ships the kura icon (source: `assets/icon.svg` at the root; to regenerate it, upload a 512 px render and copy
  the files made under `STORAGE_DIR/site/icon/<version>/` into `server/themes/default/assets/icons/`).
- URLs: `/favicon.ico` and `/apple-touch-icon.png` (asked for by browsers on their own, for any page of the origin: the administration and the
  backoffice included; cached 1 hour), `/site-icon/icon-{32,180,192,512}.png?v=…` (versioned: cached for a year).
- The `<link rel="icon">` / `apple-touch-icon` tags are added before `</head>` of **every public page, whatever the theme**, unless the page
  already declares a `rel="icon"` (a theme that wants its own tags keeps them). `site.icon` gives the 512 px URL to templates that show it.

## Site logo
Uploaded in the backoffice (Site → **Site publication**, `POST /api/site/logo/{light|dark}`, `api/src/site/logo.rs`): the **logo**, and
optionally a **dark variant** shown when the visitor's system is in dark mode (a dark logo vanishes on a dark page). PNG, JPEG or WebP,
5 MB at most, at least 48 px high (192 px or more recommended), at most 12 times wider than high; **SVG is refused** (as for the icon).
The server makes PNGs (transparency kept) **once**, at upload, 64, 128 and 192 px high, never enlarged (a 100 px original gives 64 and
100): enough for a logo up to 64 CSS px high at density 3. Files: `{STORAGE_DIR}/site/logo/{light,dark}/<version>/<height>.png`; settings
`site.logo` and `site.logo_dark` (`{"version", "width", "height"}`, written only by this API; same switch-then-remove order as the icon).
Requires a console session (403 with an API token). Shared code with the icon: `api/src/site/upload.rs` (decoding with limits, versions).
- Templates get `site.logo`: `src` (largest file), `srcset` (`w` descriptors), `width` / `height` (of the largest file: the aspect ratio),
  `dark` (same fields, or `none`). **A dark variant alone is ignored** (`site.logo` is `none` while there is no logo). Where and how
  to show it is the theme's choice; give `sizes` the displayed width (displayed height × `width` / `height`).
- URLs: `/site-logo/{light,dark}-{height}.png?v=…` (never prefixed by a language). The current version is cached for a year; an old
  `v=` gets the new file, cached 5 minutes.
- **Default theme**: setting `header_brand` (*Logo* by default: the logo appears as soon as it is uploaded; *Logo and title*; *Title*), macro `ui.brand(site, mode, height,
  md_height)` in `partials/ui.html`: a `<picture>` (`<source media="(prefers-color-scheme: dark)">` for the dark variant), 40 px high
  in the header (56 px from 768 px), 32 px in the footer (`.site-brand__logo` in `theme.css`). Alone, the logo's `alt` is the site title;
  next to the title it is decorative (`alt=""`). *Logo* without an uploaded logo shows the title.

## Scripts
A theme may ship JavaScript files in `assets/` (served as `text/javascript`, long cache with `asset()`), loaded with
`<script src="{{ asset('file.js') }}" defer></script>`. Public pages allow them; **no inline script** (the canvas of the text editor and
the preview have a CSP with `script-src 'self'`). Example: the default theme's **Protect images** option (`protect_images`, on by default)
loads `assets/protect.js` (no context menu nor dragging on the photos) and adds `protect-images` to `<body>` (stylesheet: no iOS long-press
menu). A deterrent only: the browser's tools or a screenshot still get the images.

The default theme's photo page loads `assets/photo.js` (`{% block head %}` of `photo.html`):
- **Full view**: the photo is a link to its `huge` size (what happens without JavaScript); the script opens instead a `<dialog
  class="lightbox">` (black, the whole screen, `sizes="min(100vw, <ratio>vh)"` so the browser picks the file for the shown size,
  `loading="lazy"`: fetched only on opening). Closed by the button, Escape, a tap outside the photo, a swipe down or the Back button
  (opening pushes a history entry). `#full` in the URL while it is open.
- **Album navigation**: ← / → keys and sideways swipes go to the previous / next photo of the album (the `rel` links of
  `.photo__context`); from the full view the next page opens in full view (`#full`). Swipes need one finger and an unzoomed page;
  the image follows the finger (CSSOM `style`, allowed by the CSP). Arrows in the full view with a mouse only (`pointer-fine`).
- Outside an album the full view works, without previous / next.

## Security
No file access nor code execution from a template; template and asset names validated (no `..`, no
symbolic link leaving the folder); typed settings; sanitized Markdown; JSON-LD protected against `</script>`.
**Only an administrator** can install a theme: a trusted template is still code deciding what is shown.

Rendering budget: every page rendering has a **fuel** budget (`THEME_FUEL`, default 1,000,000; MiniJinja feature `fuel`: about one
unit per instruction and per 64 bytes allocated), so a template that loops without end stops in a fraction of a second instead of
blocking a server thread, and cannot allocate more than ~64 MB. The output of a page is capped at **8 MB** (`theme::MAX_PAGE_BYTES`,
checked while writing). Either limit gives a 500 and a log line naming the template (`rendering budget exceeded` / `page larger than`);
the page is never cached. The default theme uses ~1,600 units on its heaviest page with the sample data; a theme author sees the
fuel of each page with `RUST_LOG=api::theme=debug` (`page rendered … fuel=…`). These limits are what makes installing
third-party themes possible (see "Installing a theme").

## Installing a theme (zip archive, 03/12/2026)
**Site → Themes → Install a theme…** (or the API below). **One themes folder**, `THEMES_DIR` (default `./themes`; `/themes` in
the Docker image, a volume of its own), apart from `STORAGE_DIR` (the photos): `default`, the administration pages and the installed
themes side by side (decided 03/12/2026, replacing a separate `INSTALLED_THEMES_DIR`). `THEME_INSTALL=false` disables installation
(the button is hidden, the routes answer 409).
- **Bundled themes** (`BUNDLED_THEMES_DIR`, set by the Docker image to `/app/themes`, also used from source installs): every
  folder of it (`default`, `admin`) is copied into `THEMES_DIR` at startup (`install::sync_bundled`: copied aside, then swapped in
  by renames), so that a new version brings its `default` into an existing volume. Unset (running from the repository):
  `THEMES_DIR` already holds them. A copy there that someone edited is replaced at the next start: customise through a child theme.
- **System themes**: `default` and the bundled ones are `system` (`origin` in the API): never replaced nor removed from the
  administration, their names cannot be installed, an upload never stands in for them (`theme::Themes::locate`). Any other theme
  of `THEMES_DIR` (installed, or copied by hand) is `installed`: it can be updated and removed. Names `admin`, `installation`,
  `uploads` are reserved.
- **Development**: from `server/`, installed themes land in `server/themes/` (ignored by git and by the Docker build context,
  except `default` and `admin`).
- **Two steps** (`theme/install.rs`): the upload is unpacked into `<THEMES_DIR>/.staging/<token>/` and **fully checked**
  as it would be once installed (manifest, `api_version`, parent, settings schema, catalogs, compilation of every template), and so
  is every installed theme inheriting from it that worked before (an update must not break a child). The answer is a report (version,
  author, parent, files and size, own templates, languages, number of settings, **scripts**, the version it replaces). Nothing is
  installed until the owner confirms; a staged upload not confirmed within an hour is removed (also swept at startup).
- **Archive**: at most 20 MB, 2,000 entries, 100 MB unpacked (counted while writing, the sizes announced by the archive are not
  trusted), 20 MB per file. `theme.toml` at the root or in a single top folder (GitHub's "Download ZIP"). Refused: absolute paths,
  `..`, symbolic links, encrypted entries, names differing only by case. `__MACOSX/`, hidden files and `Thumbs.db` are skipped.
- **Allow list**: `theme.toml`, `settings.schema.json`, README / LICENSE / CHANGELOG… (`md`, `txt`), `templates/**` (`html`,
  `htm`, `xml`, `txt`), `locales/*.ftl`, `assets/**` (`css`, `js`, `mjs`, `map`, `json`, `svg`, `png`, `jpg`, `jpeg`, `webp`, `gif`,
  `avif`, `ico`, `woff2`, `woff`, `ttf`, `otf`, `txt`). Any other file refuses the archive, and the message names it.
- **Scripts are allowed, with a warning**: they run in visitors' browsers and in the owner's, on the site's origin, which is also
  the administration's. The report lists them; the administration says plainly that a malicious script could act as the logged-in
  owner. **SVG** assets are allowed and served with `Content-Security-Policy: sandbox` (opened directly, an SVG cannot run a script
  with the site's origin; used through `<img>`, it never could).
- **Update**: uploading a theme already installed replaces it (the report says "Update" and the replaced version); its settings are
  kept. The replaced version is kept in `THEMES_DIR/.previous/<name>/` (one per theme), then the new one moved into
  place (renames: never a half-written theme). The page cache and the compiled templates are dropped at once.
- **Rollback** (03/12/2026): "Restore" on the card (`POST /api/themes/{name}/rollback`) checks the kept version as an upload (its
  parent or its children may have changed since; refused with the reason, nothing moved) and swaps it with the installed one, which
  is kept in turn: restoring again comes back. Settings are kept. Removal deletes the kept version too.
- **Removal**: only an installed theme, never the active one nor one another theme inherits from (the administration disables the
  button and says why); its files and its stored settings are deleted.
- **API** (console session only, like the site icon): `GET /api/themes/installation` (`enabled`, `max_archive_bytes`),
  `POST /api/themes/uploads` (multipart `file`; 422 with the reason if refused), `POST /api/themes/uploads/{token}/install`
  (returns the theme), `DELETE /api/themes/uploads/{token}`, `DELETE /api/themes/{name}` (409 with the reason if not possible),
  `POST /api/themes/{name}/rollback`, `POST|DELETE /api/themes/{name}/preview`, `GET /api/themes/{name}/archive`.
  `ThemeInfo.previous_version`: the kept version.
- **Download** (03/12/2026): `GET /api/themes/{name}/archive` (any theme, `default` included; any authenticated caller) answers
  `<name>-<version>.zip` (`install::export`): `<name>/…` with the theme's **own** files that an upload accepts (hidden files and
  anything outside the allow list left out, nothing inherited from the parent), so it installs again as is (a backup), or serves
  as the starting point of a new theme once renamed in its `theme.toml`. `Cache-Control: private, no-store`.
- Not done: a "child theme" starter, installation from the command line, the marketplace.

## Previewing a theme (03/12/2026)
"Preview" on the card of any valid theme but the active one (`site/preview.rs`): the public site in a new tab, with that theme,
**for the logged-in owner only**, during an hour, with a banner at the bottom ("only you see it", link back to the themes).
- `POST /api/themes/{name}/preview` (console session; full check of the theme, like activation) sets the `kura_cms_theme_preview`
  cookie (HttpOnly, SameSite=Lax, an hour); `DELETE …/preview` clears it ("End the preview" on the Themes page).
- A public page uses the previewed theme only if the request **also** carries a valid session (`auth::has_session`); the cookie alone
  (a visitor, an expired session) changes nothing. Visibility is unchanged: the preview shows what visitors would see.
- **Never cached**: a request with the cookie neither reads nor fills the page cache, and is answered `Cache-Control: private,
  no-store` (`site::cache::layer`), so a previewed page cannot reach a visitor nor the owner get a stale page
  (`tests/theme_install.rs`, `a_theme_preview_is_shown_to_its_owner_only_and_never_cached`).
- The theme's own settings apply (stored ones, otherwise its defaults): configure it, then preview, then activate.

## Administration (API)
`GET /api/themes` (list, broken themes included with the reason), `GET /api/themes/{name}` (schema + effective values + stored
values), `PUT /api/themes/{name}/settings` (replaces all settings; rejects unknown keys and invalid values, all errors
at once), `DELETE …/settings` (back to defaults), `POST /api/themes/{name}/activate` (**checks the whole theme**: manifest, contract
version, inheritance, compilation of every template; otherwise 422 and the active theme does not change). Read: any logged-in user;
write: `write` scope. Pages are cached (see `docs/ROADMAP.md`): a change through the API empties the cache; changing
a theme's **files** by hand does not (restart, or develop with `THEME_RELOAD=true`).

## Design of the default theme (1.1.0, 01/12/2026)
Editorial layout: serif titles, a quiet sans-serif interface, small uppercase labels (`.eyebrow`), thin rules between sections,
light or dark following the visitor's preference.
- **Fonts**: Lora (titles) and Inter (interface), variable `woff2` files in `assets/fonts/` (Latin and Latin Extended subsets,
  `unicode-range`), declared by `@font-face` in `themes/default/theme.css`; licenses `assets/fonts/LICENSE-*.txt` (SIL Open Font License).
  Served by the site itself (`font-src 'self'`): no call to a font service. Other scripts fall back to the system fonts.
- **Home**: label and title (`hero_eyebrow`, otherwise the catalog key `hero-eyebrow`; `hero_title`, otherwise the site title, `|`
  starts a new line), the site description and a link to the photos on the right; numbered sections: featured (or latest) photos as a
  large photo, a smaller one and the latest essay, the other photos in the grid; the albums ("Explore the albums"); the other essays.
- **Album**: way back (all albums or the parent albums), label, large title, summary on the right; sub-albums as large cards with
  their count; photos with their count. **Photo**: bar with the way back, position `01 / 04` and previous / next in the album;
  image, title, date, credit; technical data as one band (camera and lens, then focal length, aperture, exposure, ISO).
- **Footer**: site title, `tagline` setting, `site.copyright`, Atom feed and languages. The body is a column: the footer stays at the
  bottom of short pages.
- **404**: large serif "404" on the left; on the right a two-line title (`not-found-title`, `|` splits it), the text, a solid
  `.button` to the home page and a link to the albums.
- **Phones** (below `md`, 768 px): 64 px header; the menu (`<details class="mobile-nav">`, no JavaScript) opens a full-screen
  panel (`.mobile-menu`): large serif links, then the feed and the languages; the page does not scroll behind it
  (`body:has(.mobile-nav[open])`). Photo grids in two columns (below `sm`), the photo page image from edge to edge, position and
  previous / next on one line. Links of the breadcrumbs, the footer, the menu, the pagination and previous / next are at least
  44 px high. Hover effects written as `:hover` selectors sit in `@media (hover: hover)` (Tailwind's `hover:` variant already
  does it): a tap would leave them on.
- **Photo page**: full view and swipe through the album, see "Scripts".
- Catalog keys added in 1.1.0 (`en`, `fr`): `hero-eyebrow`, `explore-photos`, `see-all`, `collections`, `explore-albums`, `journal`,
  `latest-essays`, `featured-eyebrow`, `set-eyebrow`, `album-eyebrow`, `back-to-albums`, `back-to-photos`, `tag`, `category`,
  `collection-count` (`$count`, `$number`). `previous`, `next`, `all-*` lost their text arrows (SVG icons now).
- **Languages and direction** (01/12/2026): catalogs for every language the site can enable (list and terminology:
  `docs/GLOSSARY.md`). `<html>` carries `dir` (`rtl` for ar, he, fa, ur); icons have a class per name (`icon icon--arrow-left`…),
  direction arrows are mirrored under `[dir="rtl"]`; the skip link, the lightbox buttons, lists and quotes use start / end.
  Arabic, Hebrew and CJK pages (`:lang()`) get normal letter spacing and 12.5 px labels. New keys `photo-previous` / `photo-next`
  (photo page, full view); `previous` / `next` stay for the pagination of lists. A child theme that used `t('previous')` on a photo
  page still works (the page form).

## Not done yet
Conversion of Koken themes (incompatible by nature); after the installation MVP, see the end of "Installing a theme". The backoffice settings form is done
(`/admin/site/themes`, see `docs/BACKOFFICE.md`).
