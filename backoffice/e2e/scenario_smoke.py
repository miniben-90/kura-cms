"""Smoke scenario of the administration in a real browser (Playwright + the installed Chrome).

Self-contained, unlike the other scenarios: any running server (`BASE`, default http://127.0.0.1:8099) seeded with
`cargo run -- seed --photos 120` (account admin@example.com / dev-password-123; the extra photos page the Library and give
an album to reorder), no PostgreSQL snapshot nor /tmp path. Run in CI with the others (`.github/workflows/ci.yml`, job `e2e`, through `run.py`). Written for
the SolidJS 2 migration (22/11/2026): it checks what that migration can break and jsdom cannot see.

    python e2e/run.py smoke                 # a throwaway server of its own (see run.py), or by hand:
    # server: DATABASE_URL=sqlite://…/kura.db?mode=rwc cargo run -- seed --photos 120, then PORT=8099 ADMIN_DIR=../backoffice/dist cargo run
    python e2e/scenario_smoke.py            # HEADLESS=0 to watch, BROWSER=msedge|chrome|chromium (Playwright's own, CI)
"""

import os
import sys
import time

import requests
from playwright.sync_api import sync_playwright

sys.stdout.reconfigure(encoding="utf-8", errors="replace")  # Windows consoles default to cp1252
BASE = os.environ.get("BASE", "http://127.0.0.1:8099")
EMAIL, PASSWORD = "admin@example.com", "dev-password-123"
results: list[tuple[bool, str, str]] = []


def check(ok: bool, label: str, detail: str = "") -> None:
    results.append((bool(ok), label, detail))
    print(("  ok  " if ok else "  FAIL") + f" {label}" + (f"  ({detail})" if detail and not ok else ""), flush=True)


def at(page, path: str, timeout: int = 10000) -> None:
    """Waits for the application path (`location.pathname`: Playwright's `page.url` misses a `replaceState` made
    during the first load, which is how the router performs its redirects)."""
    page.wait_for_function("p => location.pathname === p", arg=path, timeout=timeout)


def api(path: str, cookie: str):
    r = requests.get(f"{BASE}/api{path}", headers={"Cookie": cookie}, timeout=10)
    return r.json() if r.ok else {"__status": r.status_code}


with sync_playwright() as p:
    channel = os.environ.get("BROWSER", "chrome")
    browser = p.chromium.launch(channel=None if channel == "chromium" else channel, headless=os.environ.get("HEADLESS", "1") != "0")
    page = browser.new_page(viewport={"width": 1500, "height": 950})
    errors: list[str] = []
    # 404s of the seed data are expected: settings not stored yet, media files the seed does not create.
    expected_404 = ("/api/settings/", "/media/")
    page.on("response", lambda r: r.status >= 400 and not any(x in r.url for x in expected_404) and errors.append(f"HTTP {r.status} {r.url}"))
    page.on("console", lambda m: m.type == "error" and "Failed to load resource" not in m.text and errors.append(f"console: {m.text}"))
    page.on("pageerror", lambda e: errors.append(f"pageerror: {e}"))
    # Solid development diagnostics (SOLID_DEV=1 build, or `yarn dev`): every `[CODE]` report, whatever its console level
    # and location (a build has no `/src/` path: filtering on it hid them all).
    warnings: list[str] = []
    def on_warning(m) -> None:
        text = m.text
        if not text.startswith("[") or not text[1:2].isupper() or "] " not in text:
            return
        first = text.splitlines()[0]
        if any(f in first for f in ("what it means", "agent repair guide", "deeper evidence")):
            return  # footers of the first report of a code
        lines = [l.strip() for l in text.splitlines()]
        owner = next((l for l in lines if l.startswith("in ")), "")
        at = next((l for l in lines if l.startswith("at ")), "")
        entry = f"{first[:220]}\n        {at[:160]}\n        {owner[-160:]}"
        warnings.append(entry)

    page.on("console", on_warning)
    page.add_init_script(
        "document.addEventListener('securitypolicyviolation', e => console.error('CSP violation: ' + e.violatedDirective + ' ' + e.blockedURI));"
    )

    # ---- Login (server page) and redirect into the application
    page.goto(f"{BASE}/admin/login")
    page.fill("input[name=email]", EMAIL)
    page.fill("input[name=password]", PASSWORD)
    page.click("button[type=submit]")
    at(page, "/admin/library", 15000)
    check(True, "login lands in the library (/admin → /admin/library)")
    cookie = "; ".join(f"{c['name']}={c['value']}" for c in page.context.cookies())

    # ---- Library: photos, links, draggable
    page.wait_for_selector("[data-photo-id]", timeout=15000)
    n_photos = page.locator("[data-photo-id]").count()
    check(n_photos > 0, "the grid shows photos", str(n_photos))
    bad_links = page.eval_on_selector_all(
        "a[href^='/']", "as => as.map(a => a.getAttribute('href')).filter(h => !h.startsWith('/admin') && h !== '/')"
    )
    check(not bad_links, "every internal link carries /admin (Router 2: no implicit base)", str(bad_links[:5]))
    grab = page.eval_on_selector_all(
        "[data-photo-list] a, [data-photo-list] img, aside a", "els => els.filter(e => e.getAttribute('draggable') !== 'false').length"
    )
    check(grab == 0, "grabbable links and images have draggable=\"false\" (Firefox native drag)", f"{grab} without")

    # ---- Selection and inspector (staged writes, two-step effects)
    first = page.locator("[data-photo-id]").first
    pid = int(first.get_attribute("data-photo-id"))
    first.click()
    page.wait_for_selector("#ins-title", timeout=10000)
    check(first.get_attribute("aria-selected") == "true", "selected photo: aria-selected=\"true\"", str(first.get_attribute("aria-selected")))
    other = page.locator("[data-photo-id]").nth(1)
    check(other.get_attribute("aria-selected") == "false", "other photo: aria-selected=\"false\" (not removed)", str(other.get_attribute("aria-selected")))
    title = page.locator("#ins-title")
    before = title.input_value()
    check(before == api(f"/photos/{pid}", cookie).get("title"), "inspector shows the photo title", before)
    title.fill(before + " (e2e)")
    title.press("Tab")
    time.sleep(1.5)
    check(api(f"/photos/{pid}", cookie).get("title") == before + " (e2e)", "editing the title saves it on the server")
    # The inspector follows the selection (effect on the photo id).
    other.click()
    time.sleep(0.5)
    oid = int(other.get_attribute("data-photo-id"))
    check(page.locator("#ins-title").input_value() == (api(f"/photos/{oid}", cookie).get("title") or ""), "the inspector follows another selection")

    # ---- Kobalte: dropdown menu, dialog
    page.click("[aria-label=Account]")
    menu = page.locator("[role=menu]")
    menu.wait_for(timeout=5000)
    check(menu.is_visible() and "Log out" in menu.inner_text(), "account menu opens (Kobalte dropdown)")
    page.keyboard.press("Escape")
    time.sleep(0.3)
    check(page.locator("[role=menu]").count() == 0, "Escape closes the menu")
    page.click("[aria-label='New collection']")
    dialog = page.locator("[role=dialog]")
    dialog.wait_for(timeout=5000)
    check(dialog.is_visible(), "new collection dialog opens (Kobalte dialog)")
    page.keyboard.press("Escape")
    time.sleep(0.4)
    check(page.locator("[role=dialog]").count() == 0, "Escape closes the dialog")

    # ---- Drag and drop (pointer events): a photo onto an album of the sidebar
    # The seed albums are inside a set: open the collapsed nodes of the sidebar first.
    for _ in range(3):
        closed = page.locator("aside [data-album-row] button[aria-label=Expand]")
        if closed.count() == 0:
            break
        closed.first.click()
        time.sleep(0.3)
    album_rows = page.locator("aside [data-album-row][data-album-type=standard]")
    if album_rows.count():
        target = album_rows.first
        aid = int(target.get_attribute("data-album-row"))
        count_before = api(f"/albums/{aid}/photos?per_page=200", cookie).get("meta", {}).get("total", 0)
        src = page.locator("[data-photo-id]").nth(2)
        sid = int(src.get_attribute("data-photo-id"))
        sb, tb = src.bounding_box(), target.bounding_box()
        page.mouse.move(sb["x"] + sb["width"] / 2, sb["y"] + sb["height"] / 2)
        page.mouse.down()
        for i in range(1, 16):
            page.mouse.move(sb["x"] + (tb["x"] + 20 - sb["x"]) * i / 15, sb["y"] + (tb["y"] + tb["height"] / 2 - sb["y"]) * i / 15)
            time.sleep(0.02)
        page.mouse.up()
        time.sleep(1.5)
        after = api(f"/albums/{aid}/photos?per_page=200", cookie)
        ids = [x["id"] for x in after.get("data", [])]
        check(sid in ids, "dragging a photo onto an album adds it (pointer drag and drop)", f"{count_before} → {after.get('meta', {}).get('total')}")
    else:
        check(False, "a standard album in the sidebar for the drag and drop check")

    # ---- Single photo view (double click): in place of the grid, in the URL; next with the arrow key, Escape
    page.goto(f"{BASE}/admin/library")
    page.wait_for_selector("[data-photo-id]", timeout=15000)
    cells = page.locator("[data-photo-id]")
    total_shown = cells.count()
    cells.first.dblclick()
    stage = page.locator("[data-testid=photo-stage]")
    stage.wait_for(timeout=5000)
    position = page.locator("[data-testid=photo-position]")
    # `picture img`: the photo itself (a blurred placeholder may still be shown while it loads).
    check(stage.locator("picture img").count() == 1 and "?photo=" in page.url and position.inner_text().startswith("1 of"), "double click opens the photo view (URL ?photo=)", f"{page.url} {position.inner_text()}")
    srcset = stage.locator("picture img").get_attribute("srcset") or ""
    check("huge" in srcset and "w," in srcset, "photo view: responsive image (srcset with widths)", srcset[:120])
    page.keyboard.press("ArrowRight")
    time.sleep(0.4)
    check(position.inner_text().startswith("2 of"), "ArrowRight shows the next photo", position.inner_text())
    page.keyboard.press("Escape")
    time.sleep(0.4)
    check(stage.count() == 0 and "?photo=" not in page.url, "Escape goes back to the thumbnails")
    check(total_shown > 1 and cells.nth(1).get_attribute("aria-selected") == "true", "the last photo viewed is selected")

    # ---- Reorder an album sorted by title: the first drop switches it to the manual order (order shown kept)
    standard = [x for x in api("/albums?per_page=100", cookie).get("data", []) if x.get("album_type") == "standard"]
    album = next((x for x in standard if (api(f"/albums/{x['id']}/photos?per_page=200", cookie).get("meta", {}).get("total") or 0) >= 3), None)
    if album:
        requests.patch(f"{BASE}/api/albums/{album['id']}", json={"sort": "title ASC"}, headers={"Cookie": cookie, "Origin": BASE}, timeout=10)
        page.goto(f"{BASE}/admin/library/album/{album['id']}")
        page.wait_for_selector("[data-photo-id]", timeout=15000)
        time.sleep(0.8)
        # The order shown (the album may be longer than one page): the 3rd photo is dropped on the 1st.
        shown = [int(x) for x in page.eval_on_selector_all("[data-photo-id]", "els => els.map(e => e.dataset.photoId)")]
        src, dst = page.locator(f"[data-photo-id='{shown[2]}']"), page.locator(f"[data-photo-id='{shown[0]}']")
        sb, db = src.bounding_box(), dst.bounding_box()
        page.mouse.move(sb["x"] + sb["width"] / 2, sb["y"] + sb["height"] / 2)
        page.mouse.down()
        for i in range(1, 16):
            page.mouse.move(sb["x"] + (db["x"] + 4 - sb["x"]) * i / 15, sb["y"] + (db["y"] + db["height"] / 2 - sb["y"]) * i / 15)
            time.sleep(0.02)
        hint = page.locator("[data-testid=reorder-hint]").count()
        page.mouse.up()
        time.sleep(1.5)
        after = [x["id"] for x in api(f"/albums/{album['id']}/photos?per_page=200", cookie)["data"]]
        detail = api(f"/albums/{album['id']}", cookie)
        check(hint == 1, "dragging in a sorted album explains the switch to the manual order")
        expected = [shown[2], shown[0], shown[1]]
        check(detail.get("sort") == "manual" and after[:3] == expected, "the drop switches the album to the manual order, move applied", f"{detail.get('sort')} {expected} → {after[:3]}")
    else:
        check(False, "an album with 3 photos for the reorder check")

    # ---- Section pages: only <main> scrolls. The hidden native input of a checkbox (absolutely positioned) used to escape it
    # and lengthen the document in Chromium: a second scroll bar, the header scrolling away (Site → Themes, Settings).
    for path in ["/admin/site/themes", "/admin/site/site", "/admin/settings/import"]:
        page.goto(f"{BASE}{path}")
        page.wait_for_selector("main input[type='checkbox']", state="attached", timeout=10000)
        time.sleep(0.3)
        sizes = page.evaluate("[document.documentElement.scrollHeight, innerHeight, document.querySelector('main').scrollHeight]")
        check(sizes[0] <= sizes[1], f"{path}: one scroll bar, the document fits the window", str(sizes))

    # ---- Site → Code and resources: Plausible, saved, on the public pages only
    page.goto(f"{BASE}/admin/site/code")
    page.wait_for_selector("[aria-label='Plausible domain']", timeout=10000)
    page.fill("[aria-label='Plausible domain']", "photos.example.com")
    page.click("button:has-text('Add Plausible')")
    check(page.locator("[data-resource]").count() >= 1, "Add Plausible fills a resource")
    page.fill("#code-head", "<meta name=\"kura-smoke\" content=\"1\">")
    page.click("button:has-text('Save')")
    time.sleep(1.2)
    home = requests.get(f"{BASE}/", timeout=10).text
    check('src="https://plausible.io/js/script.js" defer data-domain="photos.example.com"' in home and 'name="kura-smoke"' in home, "the public site carries the code and the resource")
    check("plausible.io" not in page.content(), "the administration does not")
    requests.delete(f"{BASE}/api/settings/site.code", headers={"Cookie": cookie, "Origin": BASE}, timeout=10)

    # ---- Navigation between sections (redirect routes, nested layouts)
    page.click("header a:has-text('Texts')")
    at(page, "/admin/text")
    check(True, "Texts section")
    page.click("header a:has-text('Site')")
    at(page, "/admin/site/themes")
    check(True, "/admin/site redirects to Themes")
    page.wait_for_selector("li[data-theme]", timeout=10000)
    actives = page.eval_on_selector_all("li[data-theme]", "els => els.map(e => e.getAttribute('data-active'))")
    check(actives.count("true") == 1 and all(a in ("true", "false") for a in actives), "theme cards: data-active is \"true\"/\"false\"", str(actives))
    page.click("aside a:has-text('SEO')")
    at(page, "/admin/site/seo")
    page.wait_for_selector("#seo-title", timeout=10000)
    check(True, "Site → SEO page")
    page.click("header a:has-text('Settings')")
    at(page, "/admin/settings/admin")
    check(True, "/admin/settings redirects to Administrator")

    # ---- Select component (value applied after the options) and settings save
    page.click("aside a:has-text('Import')")
    page.wait_for_selector("#imp-vis", timeout=10000)
    time.sleep(0.5)
    current = api("/settings/import.visibility", cookie).get("value", "private")
    check(page.locator("#imp-vis").input_value() == current, "Select shows the stored value", f"{page.locator('#imp-vis').input_value()} vs {current}")
    wanted = "public" if current == "unlisted" else "unlisted"  # a change, whatever a previous run left
    page.select_option("#imp-vis", wanted)
    page.click("button:has-text('Save')")
    time.sleep(1.2)
    check(api("/settings/import.visibility", cookie).get("value") == wanted, "settings saved on the server")

    # ---- Back / forward (router history)
    page.go_back()
    at(page, "/admin/settings/admin")
    page.go_forward()
    at(page, "/admin/settings/import")
    check(True, "browser back / forward")

    # ---- Text editor: the canvas (theme page in a frame) loads
    texts = api("/texts?per_page=5", cookie).get("data", [])
    if texts:
        page.goto(f"{BASE}/admin/text/{texts[0]['id']}")
        frame_el = page.wait_for_selector("iframe", timeout=15000)
        frame = frame_el.content_frame()
        frame.wait_for_load_state("load", timeout=15000)
        time.sleep(1.0)
        check(frame.locator("body").inner_text().strip() != "", "text editor: the canvas shows the theme page")
        check(frame_el.get_attribute("data-edit") in ("true", "false"), "canvas frame: data-edit is \"true\"/\"false\"", str(frame_el.get_attribute("data-edit")))
    else:
        check(False, "a text exists to open the editor")

    # ---- Unknown route
    page.goto(f"{BASE}/admin/does-not-exist")
    page.wait_for_selector("text=Back to the library", timeout=10000)
    check(True, "unknown route: not-found page")

    check(not errors, "no console error, page error nor CSP violation", "; ".join(errors[:6]))
    # Reported, not a failing check: some come from libraries (Solid Query rc, the router). How to read them and the
    # known ones: docs/BACKOFFICE.md, "Solid diagnostics".
    ours = sorted(set(warnings))
    print(f"\n  Solid diagnostics: {len(ours)} distinct ({len(warnings)} reports)")
    if ours:
        print("    " + "\n    ".join(ours))
    page.screenshot(path=os.path.join(os.environ.get("TEMP", "."), "kura-smoke.png"))
    browser.close()

failed = [r for r in results if not r[0]]
print(f"\n{len(results) - len(failed)}/{len(results)} checks passed")
sys.exit(1 if failed else 0)
