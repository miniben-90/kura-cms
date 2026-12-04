"""Album cover from a photo's inspector (Playwright + Chromium)."""
from playwright.sync_api import sync_playwright
from common import BASE as B, OUT, STORAGE, chromium
results = []
def check(name, ok, detail=""):
    results.append(bool(ok)); print(("✓ " if ok else "✗ ") + name + (f"  [{detail}]" if detail and not ok else ""), flush=True)
with sync_playwright() as pw:
    browser = chromium(pw); page = browser.new_context(viewport={"width": 1600, "height": 950}, locale="en-GB").new_page()
    errs = []; page.on("pageerror", lambda e: errs.append(str(e)))
    def api(path, method="GET", body=None):
        return page.evaluate("""async ([path, method, body]) => { const r = await fetch('/api' + path, {method, credentials:'same-origin', headers: body ? {'Content-Type':'application/json'} : {}, body: body ? JSON.stringify(body) : undefined});
          let j = null; try { j = await r.json() } catch(e) {} return {status: r.status, body: j} }""", [path, method, body])
    page.goto(B + "/admin"); page.fill("[name=email]", "moi@exemple.fr"); page.fill("[name=password]", "mon-mot-de-passe-long")
    page.click("button[type=submit]"); page.wait_for_selector("aside[aria-label=Library]")
    # a seed album with photos and no chosen cover
    tree = api("/albums/tree")["body"]
    def flat(ns):
        for n in ns:
            yield n; yield from flat(n["children"])
    cand = [a for a in flat(tree) if a.get("album_type") != "set"]
    aid = None
    for a in cand:
        d = api(f"/albums/{a['id']}")["body"]
        if d["photo_count"] >= 2 and not d["cover_photo_ids"]: aid = a["id"]; break
    check("an album without a chosen cover exists in the seed", aid is not None)
    photos = api(f"/albums/{aid}/photos?per_page=100")["body"]["data"]
    page.goto(B + f"/admin/library/album/{aid}"); page.wait_for_selector("[role=option]"); page.wait_for_timeout(800)
    check("without a chosen cover, the first photo has the \"default\" badge", page.locator('[role=option] [aria-label="Default cover"]').count() == 1)
    second = page.locator("[role=option]").nth(1); second.click(); page.wait_for_timeout(600)
    btn = page.locator("[data-testid=cover-button]")
    check("the \"Set as cover\" button appears for the selected photo", btn.count() == 1 and "Set as cover" in btn.inner_text())
    btn.click(); page.wait_for_timeout(1200)
    d = api(f"/albums/{aid}")["body"]
    check("the cover is saved on the server", d["cover_photo_ids"] == [photos[1]["id"]], str(d["cover_photo_ids"]))
    check("the button switches to \"Album cover\"", "Album cover" in page.locator("[data-testid=cover-button]").inner_text())
    check("the cover badge is on the chosen photo, no default badge anymore", page.locator('[role=option] [aria-label="Album cover"]').count() == 1 and page.locator('[role=option] [aria-label="Default cover"]').count() == 0)
    parent = d["parent_id"]
    cards_cover = [c for c in api("/albums/cards" + (f"?parent_id={parent}" if parent else ""))["body"] if c["id"] == aid]
    check("the album thumbnail uses this photo", bool(cards_cover) and cards_cover[0]["cover"]["id"] == photos[1]["id"], str(cards_cover[:1]))
    page.locator("[data-testid=cover-button]").click(); page.wait_for_timeout(1200)
    check("a second click removes the cover (back to the first photo)", api(f"/albums/{aid}")["body"]["cover_photo_ids"] == [])
    check("no JavaScript error", errs == [], str(errs[:2]))
    browser.close()
print(f"\n{sum(results)}/{len(results)} checks passed")
