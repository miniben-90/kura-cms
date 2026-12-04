# Text editor (blocks)

For people who know neither Markdown nor HTML: a text is made of **blocks** (heading, paragraph, image, gallery, quote, list,
button, separator, image + text) edited **directly in the page of the active theme**, with the rendering visitors will get.

> Status: tested — Rust (`cargo test --workspace`, clippy), Vitest, build, and an end-to-end Chromium scenario (`backoffice/e2e/scenario_texts.py`, 32 checks).

## Why not GrapesJS
GrapesJS produces free HTML/CSS, with inline styles and scripts: incompatible with the site's strict CSP and with reliable sanitization. Here the content is
a **JSON document**; the server validates it, cleans the rich text and produces the HTML itself. The browser never sends HTML to publish.

## The document
```json
{ "version": 1, "blocks": [ { "id": "b1", "type": "heading", "level": 2, "html": "Title" }, … ] }
```
Types: `heading` (level 2–4), `paragraph` (alignment), `image` (photo, caption, size small|medium|large|full, alignment, link), `gallery` (≤ 60 photos, 2–4 columns),
`quote` (text, author), `list` (ordered or not), `button` (label, URL, solid|outline, alignment), `separator`, `media_text` (photo left/right + text),
`markdown` (old content only).

Server rules: 300 blocks max; 20,000 characters per rich field; ids `[A-Za-z0-9_-]` ≤ 40 chars and unique; URL `http(s)`, `mailto:`, `/path` or `#anchor`.
Rich text cleaned (ammonia): `strong b em i u s a[href] br code sup sub`; links `rel="noopener noreferrer"`. Plain fields: tags removed.

## Storage
| Column | Role |
|---|---|
| `texts.draft` | the JSON document (working copy). An old Markdown draft/content is converted on read into a `markdown` block. |
| `texts.content_html` | published HTML, **produced only by the server** at publication |
| `texts.content` | Markdown rendering of the document (fallback for old themes, SEO, feeds) |
| `draft_saved_at` / `html_published_at` | `unpublished_changes` = draft more recent than the publication |

Changing `content` with `PATCH` empties `content_html`: Markdown becomes the rendering source again. Publication renders from the **anonymous visitor** point of view: private photos are omitted.

## API (authenticated)
- `GET /api/texts/{id}/doc` → `{doc, from_legacy, unpublished_changes}` · `PUT /api/texts/{id}/doc` `{doc}` → `{saved_at}` (validated, normalized)
- `POST /api/texts/render` `{doc}` → `{html}` (editor rendering)
- `GET /api/texts/{id}/canvas?edit=true|false` → HTML page of the **active theme** (essay.html / page.html) with the draft; for an admin `<iframe>`
- `POST /api/texts/{id}/publish` `{published_at?}` (title or slug required; future date = scheduled) · `POST /api/texts/{id}/unpublish`

## Canvas
The server renders the theme page; the body is wrapped in `<div data-kura-body>` and the page gets `/admin/app-assets/canvas.css` + `canvas.js`
(no inline script/style; CSP `script-src 'self'`, `frame-ancestors 'self'`, `Cache-Control: no-store`). `canvas.js` makes the fields editable in place
(`[data-field]`), shows the toolbar of the selected block (move, up, down, duplicate, delete) and talks with the editor through `postMessage`
(same origin, parent window only; the editor also checks source, origin and shape, `bridge.ts`). Enter in a paragraph splits it in two; Backspace on an empty paragraph deletes it;
pasting is converted to plain text.

## Small screens (03/12/2026)
Widths as in `docs/BACKOFFICE.md`, "Small screens".
- **Desktop** (1024 px and up): unchanged (palette and structure on the left, block settings on the right).
- **Tablet**: both columns become sheets, opened by "Blocks" (left: add a block, structure; adding or choosing a block closes it) and
  "Block settings" (right) in the header. The canvas toolbar keeps every action; its buttons are 40 px on a touch screen
  (`pointer: coarse` in `canvas.css`).
- **Phone** (below 768 px), **limited editing**: the text of the existing blocks (typing, Enter to split a paragraph, Backspace on an empty
  one, formatting, link), undo / redo, title, preview, publish and remove from the site. No palette, structure, block settings, block
  toolbar nor drop: the editor sends `{t: "mode", limited: true}` to the canvas (again after a preview and on rotation), which then hides
  the toolbar, ignores drops and no longer outlines blocks (`kura-limited` class). A dismissible hint says so. The header has two rows:
  back, title and actions; then formatting, undo / redo and the save state. The mobile / desktop toggle is hidden (the screen is a phone).
- Texts list: filters on a grid, badges on a row under the title.

## Classes for themes
`kura-align-{left,center,right}`, `kura-size-{small,medium,large,full}`, `kura-gallery` + `kura-cols-{2,3,4}`, `kura-quote`, `kura-separator`, `kura-button` (+ `kura-button-outline`),
`kura-media-text` (+ `kura-side-{left,right}`). The default theme styles them in `.prose`.

## Known limits
- Frozen published HTML: a photo that became private after publication stays in it until the next publication.
- No video, embed or nested columns.
- `canvas.js` has no unit test: it is covered by the Chromium scenario; the pure logic is tested in `doc.ts`, `bridge.ts`, `status.ts`.
- The canvas CSP allows the theme's inline `<style>` through their SHA-256 hash (e.g. the accent color of a theme with an `accent_color` setting), never through `unsafe-inline`.
  It also accepts `https:` for stylesheets, images and fonts (external resources of a theme); scripts stay limited to `'self'`.
- The title is updated live in the canvas (`{t: "title"}` message) on the template's `[data-title]` element (see `docs/THEMES.md`).

## Checking
```
cd server && cargo test --workspace && cargo clippy --workspace --all-targets
cd backoffice && yarn test && yarn build
```
Full journey in a browser: `backoffice/e2e/scenario_texts.py` (Playwright + Chromium, see `e2e/README.md`).
