"""Single photo view of the library (Koken style), Playwright + installed Chrome, against a server seeded with `cargo run -- seed` (BASE).

Zoom and focal point need a photo with a real file (the seed photos have none): a large JPEG is made and uploaded once
(BIG_JPEG=<a JPEG> to use your own). Run: python e2e/run.py photo_view (SOLID_DEV=1 build; see README).
"""
import os, re, sys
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
            "async ([p, m, b]) => { const r = await fetch('/api' + p, {method: m, credentials: 'same-origin', headers: b ? {'Content-Type': 'application/json'} : {}, body: b ? JSON.stringify(b) : undefined}); try { return await r.json() } catch { return r.status } }",
            [path, method, body],
        )

    page.goto(B + "/admin/login")
    page.fill("[name=email]", "admin@example.com")
    page.fill("[name=password]", "dev-password-123")
    page.click("button[type=submit]")
    page.wait_for_selector("[data-photo-id]")

    stage = page.locator("[data-testid=photo-stage]")
    position = page.locator("[data-testid=photo-position]")
    photo_btn = page.get_by_role("button", name="Photo", exact=True)
    cells = page.locator("[data-photo-id]")

    # ---- Footer button: disabled without a selection, opens the selected photo.
    check("Photo button disabled without a selection", photo_btn.is_disabled())
    third = cells.nth(2)
    third_id = int(third.get_attribute("data-photo-id"))
    third.click()
    check("Photo button enabled with a selection", photo_btn.is_enabled())
    photo_btn.click()
    stage.wait_for(timeout=5000)
    check("footer button opens the selected photo", f"photo={third_id}" in page.url and position.inner_text().startswith("3 of"), f"{page.url} {position.inner_text()}")
    check("photo mode button is active", photo_btn.get_attribute("aria-pressed") == "true")
    check("sort and thumbnail size are hidden", page.get_by_label("Sort by").count() == 0 or not page.get_by_label("Sort by").is_visible())
    check("Filter and search disabled", page.get_by_role("button", name=re.compile("Filter")).is_disabled() and page.get_by_label("Search", exact=True).is_disabled())
    caption = page.locator("[data-testid=photo-stage-caption]").inner_text()
    check("caption: title | file name | size", caption.count("|") == 2 and "×" in caption, caption)

    # ---- Prev / Next (footer and keys); the inspector follows.
    page.get_by_role("button", name="Next", exact=True).click()
    page.wait_for_timeout(400)
    check("Next shows the 4th photo", position.inner_text().startswith("4 of"), position.inner_text())
    shown = int(re.search(r"photo=(\d+)", page.url).group(1))
    title_field = page.locator("#ins-title")
    detail = api(f"/photos/{shown}")
    check("the inspector shows the photo on screen", title_field.input_value() == (detail.get("title") or ""), f"{title_field.input_value()!r} vs {detail.get('title')!r}")
    page.keyboard.press("ArrowLeft")
    page.wait_for_timeout(400)
    check("ArrowLeft goes back", position.inner_text().startswith("3 of"), position.inner_text())
    title_field.click()
    page.keyboard.press("ArrowLeft")
    page.wait_for_timeout(300)
    check("arrows in an inspector field do not change the photo", position.inner_text().startswith("3 of"), position.inner_text())
    page.locator("body").click(position={"x": 2, "y": 2})

    # ---- Back button: back to the thumbnails (Prev/Next replaced the history entry).
    page.go_back()
    page.wait_for_timeout(600)
    check("Back returns to the thumbnails", stage.count() == 0 and "photo=" not in page.url, page.url)
    page.go_forward()
    stage.wait_for(timeout=5000)
    check("Forward reopens the photo (the URL is the state)", position.inner_text().startswith("3 of"), position.inner_text())

    big = os.environ.get("BIG_JPEG")
    if not big:  # a 4000 x 2667 JPEG with detail (gradient and noise): zoom 100% needs an original larger than the screen
        import numpy as np
        from PIL import Image
        rng = np.random.default_rng(7)
        y, x = np.mgrid[0:2667, 0:4000]
        img = np.stack([x * 255 // 4000, y * 255 // 2667, np.full_like(x, 90)], -1) + rng.integers(0, 40, (2667, 4000, 3))
        big = os.path.join(OUT, "milkyway-stacked.jpg")
        Image.fromarray(np.clip(img, 0, 255).astype(np.uint8)).save(big, quality=85)
    sid = int(re.search(r"photo=(\d+)", page.url).group(1))
    if True:
# ---- Zoom on a photo with a real original (the seed photos have no files): uploaded once.
        found = [x for x in api("/photos?per_page=200&q=milkyway")["data"] if (x.get("filename") or "").startswith("milkyway")]
        if found:
            big_id = found[0]["id"]
        else:
            with open(big, "rb") as fh:
                r = page.request.post(B + "/api/photos", headers={"Origin": B}, multipart={"file": {"name": "milkyway-stacked.jpg", "mimeType": "image/jpeg", "buffer": fh.read()}}, timeout=180000)
            big_id = r.json()["id"]
        page.goto(f"{B}/admin/library?photo={big_id}")
        stage.wait_for(timeout=30000)
        page.get_by_role("button", name="Zoom to 100%").click()
        zoom = page.locator("[data-testid=photo-zoom]")
        zoom.wait_for(timeout=5000)
        page.wait_for_function("() => { const i = document.querySelector('[data-testid=photo-zoom] img'); return i && i.complete && i.naturalWidth > 0 }", timeout=120000)
        src = zoom.locator("img").get_attribute("src")
        nat = zoom.locator("img").evaluate("i => [i.naturalWidth, i.naturalHeight]")
        check("zoom shows the original at its real size", "/original" in src and nat[0] == api(f"/photos/{big_id}")["width"], f"{src} {nat}")
        box = zoom.bounding_box()
        before = zoom.evaluate("e => [e.scrollLeft, e.scrollTop]")
        page.mouse.move(box["x"] + box["width"] / 2, box["y"] + box["height"] / 2)
        page.mouse.down()
        page.mouse.move(box["x"] + box["width"] / 2 - 120, box["y"] + box["height"] / 2 - 80, steps=8)
        page.mouse.up()
        after = zoom.evaluate("e => [e.scrollLeft, e.scrollTop]")
        scrollable = zoom.evaluate("e => e.scrollWidth > e.clientWidth || e.scrollHeight > e.clientHeight")
        check("zoom is centred, dragging pans it", scrollable and before[0] > 1000 and after == [before[0] + 120, before[1] + 80], f"{before} → {after}")
        page.keyboard.press("Escape")
        page.wait_for_timeout(300)
        check("Escape leaves the zoom first", zoom.count() == 0 and stage.count() == 1)

        # ---- Focal point: drag the marker, saved on release.
        page.get_by_role("button", name="Focal point").click()
        marker = page.locator("[data-testid=focal-marker]")
        marker.wait_for(timeout=3000)
        img = stage.locator("img").first
        page.wait_for_function("() => { const i = document.querySelector('[data-testid=photo-stage] img'); return i && i.complete && i.naturalWidth > 0 }", timeout=30000)
        ib = img.bounding_box()
        page.mouse.move(ib["x"] + ib["width"] * 0.5, ib["y"] + ib["height"] * 0.5)
        page.mouse.down()
        page.mouse.move(ib["x"] + ib["width"] * 0.25, ib["y"] + ib["height"] * 0.75, steps=8)
        page.mouse.up()
        page.wait_for_timeout(1200)
        sid = int(re.search(r"photo=(\d+)", page.url).group(1))
        fp = api(f"/photos/{sid}").get("focal_point") or {}
        check("focal point saved where it was dropped", abs(fp.get("x", 0) - 25) < 2 and abs(fp.get("y", 0) - 75) < 2, str(fp))
        mb, ib = marker.bounding_box(), img.bounding_box()
        mx, my = mb["x"] + mb["width"] / 2, mb["y"] + mb["height"] / 2
        check("marker drawn at the saved point", abs(mx - (ib["x"] + ib["width"] * 0.25)) < 6 and abs(my - (ib["y"] + ib["height"] * 0.75)) < 6, f"{mx},{my}")
        check("focal hint replaces the caption", "focal point" in page.locator("[data-testid=photo-stage-caption]").inner_text())
        page.keyboard.press("Escape")
        page.wait_for_timeout(200)

    # ---- Leaving: footer List button, then the remembered mode on the next return.
    page.get_by_role("button", name="List", exact=True).click()
    page.wait_for_timeout(500)
    check("List button leaves the photo view, in list", stage.count() == 0 and page.locator("[data-mode=list]").count() == 1)
    check("the photo stays selected", page.locator(f"[data-photo-id='{sid}'][aria-selected=true]").count() == 1)
    page.locator(f"[data-photo-id='{sid}']").dblclick()
    stage.wait_for()
    # Switching album in the left column: back to the remembered display (list).
    page.locator("aside a[href*='/library/date/']:visible").first.click()
    page.wait_for_timeout(800)
    check("switching view in the left column leaves the photo view, in the remembered mode", stage.count() == 0 and "photo=" not in page.url and page.locator("[data-mode=list]").count() == 1, page.url)
    page.get_by_role("button", name="Thumbnails", exact=True).click()

    # ---- A link to a photo that does not exist: back to the thumbnails.
    page.goto(f"{B}/admin/library?photo=999999")
    page.wait_for_timeout(2500)
    check("unknown photo in the URL: thumbnails", stage.count() == 0 and "photo=" not in page.url, page.url)

    check("no page error", not errors, str(errors[:3]))
    browser.close()

print(f"\n{total - fails}/{total} checks passed")
sys.exit(1 if fails else 0)
