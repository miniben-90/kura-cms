"""Library translations (photo and album inspectors) and image loading states, Playwright + installed Chrome,
against a server seeded with `cargo run -- seed` (BASE). Enables a second site language for the run, then restores
the settings. Run: python e2e/scenario_translations.py (SOLID_DEV=1 build; see README).
"""
import os, sys
from playwright.sync_api import sync_playwright

from common import BASE as B, OUT, chromium
fails = 0
total = 0


def check(label, ok, detail=""):
    global fails, total
    total += 1
    print(("  ok   " if ok else "  FAIL ") + label + ("" if ok else f"  [{detail}]"))
    fails += 0 if ok else 1


with sync_playwright() as p:
    browser = chromium(p)
    page = browser.new_page(viewport={"width": 1500, "height": 950})
    errors = []
    page.on("pageerror", lambda e: errors.append(str(e)))
    page.on("console", lambda m: m.type == "error" and "404" not in m.text and errors.append(m.text))

    def api(path, method="GET", body=None):
        return page.evaluate(
            "async ([p, m, b]) => { const r = await fetch('/api' + p, {method: m, credentials: 'same-origin', headers: b ? {'Content-Type': 'application/json'} : {}, body: b ? JSON.stringify(b) : undefined}); if (r.status === 204) return 204; try { return await r.json() } catch { return r.status } }",
            [path, method, body],
        )

    def setting(key):
        r = api(f"/settings/{key}")
        return r.get("value") if isinstance(r, dict) and "value" in r else None

    page.goto(B + "/admin/login")
    page.fill("[name=email]", "admin@example.com")
    page.fill("[name=password]", "dev-password-123")
    page.click("button[type=submit]")
    page.wait_for_selector("[data-photo-id]")

    # ---- Loading states: every thumbnail placeholder goes away once its image has loaded (or failed).
    page.wait_for_function("() => [...document.querySelectorAll('[data-photo-id] img')].slice(0, 6).every(i => i.complete)", timeout=15000)
    page.wait_for_timeout(300)
    first_cells = page.locator("[data-photo-id]").first.locator("[data-loading-placeholder]")
    check("thumbnail placeholder removed after loading", first_cells.count() == 0)

    tabs = page.get_by_role("tablist", name="Language of the texts")
    cells = page.locator("[data-photo-id]")
    saved_default, saved_enabled = setting("site.language"), setting("site.languages")
    default = saved_default or "en"
    other = "de" if default != "de" else "es"

    # ---- A single language: no tabs. Then a second one, for this run only (the settings are restored at the end).
    api("/settings/site.languages", "PUT", {"value": [default]})
    try:
        page.reload()
        page.wait_for_selector("[data-photo-id]")
        cells.first.click()
        page.locator("#ins-title").wait_for()
        check("one language: no language tabs", tabs.count() == 0)
        api("/settings/site.languages", "PUT", {"value": [default, other]})
        page.reload()
        page.wait_for_selector("[data-photo-id]")
        cells.first.click()
        tabs.wait_for(timeout=5000)
        pid = int(cells.first.get_attribute("data-photo-id"))
        base = api(f"/photos/{pid}")
        check("two languages: tabs, the default one selected", tabs.get_by_role("tab").count() == 2 and tabs.locator(f"[data-locale={default}]").get_attribute("aria-selected") == "true")

        tabs.locator(f"[data-locale={other}]").click()
        title = page.locator("#tr-photos-title")
        title.wait_for(timeout=5000)
        check("translated title: empty, the base title as placeholder", title.input_value() == "" and title.get_attribute("placeholder") == (base.get("title") or ""), f"{title.input_value()!r} {title.get_attribute('placeholder')!r}")
        title.fill("Übersetzter Titel")
        title.press("Enter")
        page.wait_for_timeout(800)
        rows = api(f"/photos/{pid}/translations")
        row = next((r for r in rows if r["locale"] == other), None)
        check("translation saved on blur, base untouched", row and row["title"] == "Übersetzter Titel" and row.get("caption") is None and api(f"/photos/{pid}").get("title") == base.get("title"), str(rows))
        check("tab marked as translated", "translated" in (tabs.locator(f"[data-locale={other}]").get_attribute("aria-label") or ""))

        # Another photo: the chosen language stays, its own (empty) translation is shown.
        cells.nth(1).click()
        page.wait_for_timeout(500)
        check("language kept from one photo to the next", tabs.locator(f"[data-locale={other}]").get_attribute("aria-selected") == "true" and page.locator("#tr-photos-title").input_value() == "")
        cells.first.click()
        page.wait_for_timeout(500)
        check("coming back shows the saved translation", page.locator("#tr-photos-title").input_value() == "Übersetzter Titel")

        # Default tab: the base fields again.
        tabs.locator(f"[data-locale={default}]").click()
        page.locator("#ins-title").wait_for(timeout=3000)
        check("default tab: base fields", page.locator("#ins-title").input_value() == (base.get("title") or ""))

        # Remove the translation.
        tabs.locator(f"[data-locale={other}]").click()
        page.get_by_role("button", name="Remove the translation").click()
        page.wait_for_timeout(800)
        check("translation removed", all(r["locale"] != other for r in api(f"/photos/{pid}/translations")) and page.locator("#tr-photos-title").input_value() == "")

        # ---- Album inspector: same tabs, title / description / summary.
        page.locator("aside a[href*='/library/album/']:visible").first.click()
        page.wait_for_timeout(800)
        album_id = int(page.url.split("/library/album/")[1].split("?")[0].split("/")[0])
        page.locator("body").click(position={"x": 700, "y": 900})  # no photo selected: the album inspector
        desc = page.locator("#tr-albums-description")
        desc.wait_for(timeout=5000)
        desc.fill("Beschreibung")
        desc.blur()
        page.wait_for_timeout(800)
        arows = api(f"/albums/{album_id}/translations")
        check("album translation saved (description only)", any(r["locale"] == other and r.get("description") == "Beschreibung" and r.get("title") is None for r in arows), str(arows))
        api(f"/albums/{album_id}/translations/{other}", "DELETE")

        # ---- Photo view: blurred placeholder then the photo.
        # The seed photos have no files: a small real JPEG, uploaded for this check.
        import io
        from PIL import Image
        buf = io.BytesIO()
        Image.new("RGB", (900, 600), (40, 60, 120)).save(buf, "JPEG", quality=85)
        up = page.request.post(B + "/api/photos", headers={"Origin": B}, multipart={"file": {"name": "chargement.jpg", "mimeType": "image/jpeg", "buffer": buf.getvalue()}})
        page.goto(f"{B}/admin/library?photo={up.json()['id']}")
        page.locator("[data-testid=photo-stage]").wait_for()
        page.wait_for_function("() => { const i = document.querySelector('[data-testid=photo-stage] picture img'); return i && i.complete }", timeout=15000)
        page.wait_for_timeout(300)
        check("photo view: placeholder gone once the photo is loaded", page.locator("[data-testid=photo-stage-placeholder]").count() == 0)
        page.keyboard.press("Escape")
    finally:
        api("/settings/site.languages", "PUT", {"value": saved_enabled if saved_enabled is not None else []})

    check("no page error", not errors, str(errors[:3]))
    browser.close()

print(f"\n{total - fails}/{total} checks passed")
sys.exit(1 if fails else 0)
