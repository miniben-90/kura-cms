# End-to-end checks (real browser)

Scenarios of the administration in a real browser, against the **real server**: login through the form, library, inspectors
(edits checked **on the server**), albums, import, drag and drop, trash, texts, settings, site, **no CSP violation and no JavaScript
error**, Solid diagnostics, screenshots. Some defects were only visible this way (Firefox sends `Origin: null` under
`Referrer-Policy: no-referrer`: see `docs/ADMIN.md`; a keyed `<For>` read as a plain value: see `docs/HISTORY.md`, 03/12/2026).

## Running them

`run.py` runs every scenario (or some of them), **each against a throwaway server of its own**: SQLite database, temporary
storage, free port, a copy of its data set seeded once per run. Nothing to install on the side (no PostgreSQL, no snapshot,
no fixed path); Windows, Linux and CI alike.

```sh
yarn install && SOLID_DEV=1 yarn workspace kura-cms-backoffice build   # the administration (Solid diagnostics on)
cd server && cargo build && cd ..                                       # the server (server/target/debug)
pip install -r backoffice/e2e/requirements.txt && python -m playwright install chromium   # or use the installed Chrome
python backoffice/e2e/run.py                    # all (about 7 minutes)
python backoffice/e2e/run.py trash texts        # some (names: --list)
```

| Variable / option | Role |
|---|---|
| `--server` / `KURA_SERVER` | server binary, when it is not `server/target/debug/kura-cms-server` (another `CARGO_TARGET_DIR`) |
| `--out` / `E2E_DIR` | where each scenario keeps its database copy, `server.log`, `output.txt` and screenshots (`shots/`); default `<temp>/kura-e2e` |
| `BROWSER` | Playwright scenarios: `chrome` (default, the installed Chrome), `msedge`, or `chromium` (Playwright's own: CI) |
| `HEADLESS=0` | watch the browser |
| `FIREFOX_BIN`, `GECKODRIVER` | Selenium scenarios: Firefox and geckodriver when they are not found by Selenium (a geckodriver too old for the installed Firefox is only a warning) |

CI runs them all (job `e2e` of `.github/workflows/ci.yml`, `BROWSER=chromium`, the runner's Firefox). A scenario passes when its
last line says `N/N checks passed` and it exits with 0.

A scenario can also be run alone against any server: `BASE=http://127.0.0.1:8080 python backoffice/e2e/scenario_smoke.py`
(it needs the data set below; `E2E_OUT` sets its screenshot folder).

## Data sets

| Set | Made by | Account | Content |
|---|---|---|---|
| `sample` | `seed.py`, through the API, after `create-admin` | `moi@exemple.fr` / `mon-mot-de-passe-long` | 14 photos with real images (dates, tags, favorites, a private and an unlisted one), sets and albums, a category; titles in French on purpose |
| `dev` | the server's `seed` command | `admin@example.com` / `dev-password-123` | the development data: rows only, **no image files** (the scenarios that need one upload it) |
| `dev120` | `seed --photos 120` | same | plus 120 photos in an album of their own (paging, reordering) |

## Scenarios

| Name (`run.py`) | File | Data | Browser | What |
|---|---|---|---|---|
| `main` | `scenario.py` | sample | Firefox | library, inspector, import (with a rejected file), collections, text and tag search, keyboard, views, sorting (35 checks) |
| `collections` | `scenario_collections.py` | sample | Firefox | groups, cards, album inspector, covers, full creation, dragging cards, deletion (46) |
| `settings` | `scenario_settings.py` | sample | Firefox | profile and password, site publication, SEO per language, import (defaults applied to a real drop), images and cache, tokens, system (45) |
| `site` | `scenario_site.py` | sample | Firefox | themes (activation, incompatible or broken theme, generated settings, color field), redirects; its own themes folder (`themes_fixture` in `run.py`) (39) |
| `dnd` | `scenario_dnd.py` | sample | Firefox | drag and drop: reorder photos (a sorted album switches to the manual order) and albums, photos to an album, desktop files (48) |
| `trash` | `scenario_trash.py` | sample | Chromium | deletion by drag and drop, restore, permanent deletion, emptying, erased files (51) |
| `texts` | `scenario_texts.py` | sample | Chromium | text editor: blocks, typing in the theme page, formatting, undo, block toolbar, drag and drop, gallery, preview, publication (32) |
| `cover` | `scenario_cover.py` | sample | Chromium | album cover from a photo's inspector (9) |
| `site_icon` | `scenario_site_icon.py` | dev | Chromium | site icon: default, upload, `/favicon.ico`, SVG and size refused, removal (12) |
| `site_logo` | `scenario_site_logo.py` | sample | Chromium | site logo and its dark variant, GIF refused, logo shown by default, theme setting Logo and title, public header (light, dark, phone) (22) |
| `theme_install` | `scenario_theme_install.py` | sample | Chromium | theme zip refused with its reason, report with the script warning, cancel, install, preview (new tab with the banner, visitors unaffected, ended), activate, update, restore the previous version and back, download as a zip, child theme without scripts, removal rules and removal (35) |
| `translations` | `scenario_translations.py` | dev | Chromium | translations in the photo and album inspectors, image loading placeholders (13) |
| `photo_view` | `scenario_photo_view.py` | dev | Chromium | single photo view: Prev/Next, URL state, zoom 100% and focal point on a generated large JPEG (24) |
| `smoke` | `scenario_smoke.py` | dev120 | Chromium | what the SolidJS 2 migration could break; lists every Solid diagnostic code seen (36) |

Shared code: `common.py` (address, output folder, browser), `lib.py` and `helpers.py` (Selenium: Firefox, login, waits, API calls).
The Selenium scenarios stay on Firefox on purpose: the other browser engine, and pointer drag and drop with real mouse actions.
