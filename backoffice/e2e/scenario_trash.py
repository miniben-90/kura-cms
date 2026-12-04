"""Trash, end to end: deletion by drag and drop, restore (button and drag and drop),
permanent deletion, emptying. Playwright + Chromium (Firefox could not be installed in this environment)."""
import glob, os, time
from playwright.sync_api import sync_playwright

from common import BASE as B, OUT, STORAGE, chromium
results = []
def check(name, ok, detail=""):
    results.append((name, bool(ok), detail)); print(("✓ " if ok else "✗ ") + name + (f"  [{detail}]" if detail and not ok else ""), flush=True)

def originals(): return len([f for f in glob.glob(os.path.join(STORAGE, "originals", "**", "*"), recursive=True) if os.path.isfile(f)])

with sync_playwright() as pw:
    browser = chromium(pw)
    ctx = browser.new_context(viewport={"width": 1600, "height": 950}, locale="en-GB", device_scale_factor=1)
    page = ctx.new_page()
    errors = []
    page.on("pageerror", lambda e: errors.append(str(e)))
    page.on("console", lambda m: m.type == "error" and errors.append(m.text))
    csp_hits = []
    page.on("console", lambda m: "Content Security Policy" in m.text and csp_hits.append(m.text))
    unexpected = []
    def on_response(r):
        if r.status < 400 or r.status == 401: return
        # Expected: settings never saved (404 handled by the application) and the rejection of a non-empty set (409).
        if r.status == 404 and "/api/settings/" in r.url: return
        if r.status == 409 and r.request.method == "DELETE" and "/api/albums/" in r.url: return
        unexpected.append(f"{r.status} {r.request.method} {r.url}")
    page.on("response", on_response)

    def api(path, method="GET", body=None):
        return page.evaluate("""async ([path, method, body]) => { const r = await fetch('/api' + path, {method, credentials:'same-origin', headers: body ? {'Content-Type':'application/json'} : {}, body: body ? JSON.stringify(body) : undefined});
          let j = null; try { j = await r.json() } catch(e) {} return {status: r.status, body: j} }""", [path, method, body])
    def flat(nodes, out=None):
        out = {} if out is None else out
        for n in nodes: out[n["title"]] = n; flat(n["children"], out)
        return out
    def album_id(title): return flat(api("/albums/tree")["body"])[title]["id"]
    def trash(): return api("/trash")["body"]
    def trash_titles(): t = trash(); return sorted(p["title"] for p in t["photos"]), sorted(a["title"] for a in t["albums"])
    def photo_titles(): return [p["title"] for p in api("/photos?per_page=100")["body"]["data"]]
    def badge():
        l = page.locator("[data-testid=trash-count]")
        return l.inner_text().strip() if l.count() else ""
    def go(path):
        page.goto(B + path); page.wait_for_selector("aside[aria-label=Library]"); page.wait_for_timeout(900)
    def library(path="/admin/library"):
        go(path); page.wait_for_selector("[role=option]"); page.wait_for_timeout(500)
    def center(loc):
        loc.scroll_into_view_if_needed(); b = loc.bounding_box(); return b["x"] + b["width"] / 2, b["y"] + b["height"] / 2
    def drag(src, tgt, release=True):
        sx, sy = center(src); tx, ty = center(tgt)
        page.mouse.move(sx, sy); page.mouse.down(); page.mouse.move(sx + 10, sy + 6, steps=3)
        page.mouse.move(tx, ty, steps=12); page.wait_for_timeout(450)
        if release: page.mouse.up(); page.wait_for_timeout(1100)
    def photo(title): return page.locator(f'[role=option]:has(img[alt="{title}"])')
    def row(title): return page.locator(f'div[data-album-row]:not([data-layout]):has(a:has-text("{title}"))').first
    trash_link = lambda: page.locator("a[data-trash-drop]")
    def expand(title):
        r = row(title)
        if r.locator("button[aria-label=Expand]").count(): r.locator("button[aria-label=Expand]").click(); page.wait_for_timeout(300)

    # --- login
    page.goto(B + "/admin"); page.fill("[name=email]", "moi@exemple.fr"); page.fill("[name=password]", "mon-mot-de-passe-long")
    page.click("button[type=submit]"); library()
    page.evaluate("""() => { window.__csp = []; document.addEventListener('securitypolicyviolation', e => window.__csp.push(e.violatedDirective + ' ' + e.blockedURI)) }""")

    # --- left column entry
    check("the Trash entry is a real link", trash_link().count() == 1 and trash_link().get_attribute("href").endswith("/library/trash"))
    check("no counter when the trash is empty", badge() == "")
    trash_link().click(); page.wait_for_selector("[data-testid=trash-screen]"); page.wait_for_timeout(500)
    check("empty trash: message", page.locator("[data-testid=trash-empty]").count() == 1 and "empty" in page.locator("[data-testid=trash-empty]").inner_text())
    check("empty trash: inspector summary", "no items" in page.locator("[data-testid=trash-summary]").inner_text())
    check("empty trash: actions disabled", page.get_by_role("button", name="Empty the trash").is_disabled() and page.get_by_role("button", name="Restore").first.is_disabled())
    check("the entry is marked active", trash_link().get_attribute("aria-current") == "page")
    page.screenshot(path=f"{OUT}/trash-empty.png")

    # --- deleting a photo by drag and drop
    library()
    before = len(photo_titles())
    drag(photo("Lune gibbeuse"), trash_link(), release=False)
    check("hovering the trash: the target is highlighted", "ring-destructive" in (trash_link().get_attribute("class") or ""))
    page.screenshot(path=f"{OUT}/trash-hover.png")
    page.mouse.up(); page.wait_for_timeout(1200)
    check("photo moved: no longer in the library", photo("Lune gibbeuse").count() == 0 and len(photo_titles()) == before - 1)
    check("photo moved: present in the trash (server)", trash_titles() == (["Lune gibbeuse"], []))
    check("counter at 1", badge() == "1", badge())
    check("confirmation message", "trash" in page.locator("body").inner_text().lower())

    # --- several selected photos
    photo("Comète NEOWISE").click(); photo("Pléiades M45").click(modifiers=["Control"])
    drag(photo("Pléiades M45"), trash_link())
    check("multiple selection dropped: all in the trash", trash_titles()[0] == ["Comète NEOWISE", "Lune gibbeuse", "Pléiades M45"], str(trash_titles()))
    check("counter at 3", badge() == "3", badge())

    # --- a collection
    expand("Deep Sky"); expand("Comets")
    drag(row("M42"), trash_link())
    check("album moved to the trash (server)", trash_titles()[1] == ["M42"])
    check("the album left the tree", row("M42").count() == 0 or not row("M42").is_visible())
    check("counter at 4", badge() == "4", badge())
    # a set that still contains albums is rejected, with an explanation
    drag(row("Deep Sky"), trash_link())
    check("non-empty set rejected: still in the tree", "Deep Sky" in flat(api("/albums/tree")["body"]) and trash_titles()[1] == ["M42"])
    check("non-empty set rejected: explanation shown", "sub-albums" in page.locator("body").inner_text())
    check("deleting a photo did not touch the albums", "Nébuleuse d'Orion M42" in photo_titles())

    # --- the trash screen
    trash_link().click(); page.wait_for_selector("[data-testid=trash-screen]"); page.wait_for_timeout(900)
    check("the screen lists the deleted photos", all(page.locator(f'[role=option]:has(img[alt="{t}"])').count() == 1 for t in ["Lune gibbeuse", "Comète NEOWISE", "Pléiades M45"]))
    check("the screen lists the deleted collections", page.locator("[data-trash-album]").count() == 1)
    check("total shown", "4 items" in page.locator("[data-testid=trash-total]").inner_text())
    check("inspector summary", "3 photos and 1 collection" in page.locator("[data-testid=trash-summary]").inner_text())
    check("previews of the deleted photos load", page.evaluate("[...document.querySelectorAll('[role=option] img')].every(i => i.complete && i.naturalWidth > 0)"))
    page.screenshot(path=f"{OUT}/trash-full.png")

    # --- restoring with the button
    photo("Lune gibbeuse").click()
    check("selection: the actions are enabled", page.get_by_role("button", name="Restore").first.is_enabled())
    check("the inspector describes the chosen item", "Lune gibbeuse" in page.locator("[aria-label='Trash inspector']").inner_text())
    page.get_by_role("button", name="Restore").first.click(); page.wait_for_timeout(1200)
    check("restored: back in the library (server)", "Lune gibbeuse" in photo_titles() and "Lune gibbeuse" not in trash_titles()[0])
    check("restored: gone from the screen", photo("Lune gibbeuse").count() == 0)
    check("counter at 3", badge() == "3", badge())

    # --- restoring by drag and drop: on "Content"
    drag(photo("Comète NEOWISE"), page.locator("div[data-restore-drop] a").first, release=False)
    check("hovering \"Content\": target highlighted", "ring-primary" in (page.locator("div[data-restore-drop]").first.get_attribute("class") or ""))
    page.mouse.up(); page.wait_for_timeout(1200)
    check("dragged onto Content: restored", "Comète NEOWISE" in photo_titles())

    # --- restoring into an album: the photo is also added to it
    drag(photo("Pléiades M45"), row("Polaris"))
    pid = album_id("Polaris")
    in_album = [p["title"] for p in api(f"/albums/{pid}/photos?per_page=100")["body"]["data"]]
    check("dragged onto an album: restored and added to the album", "Pléiades M45" in photo_titles() and "Pléiades M45" in in_album, str(in_album))
    # a set does not accept photos
    # --- restoring a collection
    drag(page.locator("[data-trash-album]").first, page.locator("div[data-restore-drop] a").first)
    check("collection dragged onto Content: restored", "M42" in flat(api("/albums/tree")["body"]))
    check("the trash is empty again", trash_titles() == ([], []) and badge() == "")
    check("empty trash message", page.locator("[data-testid=trash-empty]").count() == 1)

    # --- what is already in the trash is not deleted a second time
    library()
    page.screenshot(path=f"{OUT}/trash-restored.png")

    # --- deletion with the keyboard with confirmation, then permanent deletion
    photo("Étoile Polaire").click(); page.keyboard.press("Delete")
    page.wait_for_selector("[role=dialog]")
    check("the confirmation talks about the trash", "trash" in page.locator("[role=dialog]").inner_text().lower())
    page.get_by_role("button", name="Delete", exact=True).click(); page.wait_for_timeout(1200)
    check("keyboard deletion: in the trash", trash_titles()[0] == ["Étoile Polaire"])
    files_before = originals()
    trash_link().click(); page.wait_for_selector("[data-testid=trash-screen]"); page.wait_for_timeout(800)
    photo("Étoile Polaire").click()
    page.get_by_role("button", name="Delete permanently…").first.click(); page.wait_for_selector("[role=dialog]")
    check("irreversibility warning", "cannot be undone" in page.locator("[role=dialog]").inner_text())
    page.get_by_role("button", name="Cancel").click(); page.wait_for_timeout(400)
    check("cancel deletes nothing", trash_titles()[0] == ["Étoile Polaire"])
    page.get_by_role("button", name="Delete permanently…").first.click(); page.wait_for_selector("[role=dialog]")
    page.locator("[role=dialog]").get_by_role("button", name="Delete permanently").click(); page.wait_for_timeout(1300)
    check("permanent deletion: trash empty (server)", trash_titles() == ([], []))
    check("permanent deletion: file erased from the disk", originals() == files_before - 1, f"{files_before} → {originals()}")
    check("permanent deletion: photo not found", "Étoile Polaire" not in photo_titles())

    # --- emptying the trash
    library(); expand("Comets")
    drag(photo("Voie lactée"), trash_link()); drag(photo("Aurore, portrait"), trash_link()); drag(row("NEOWISE"), trash_link())
    check("three items in the trash", badge() == "3", badge())
    files_before = originals()
    trash_link().click(); page.wait_for_selector("[data-testid=trash-screen]"); page.wait_for_timeout(800)
    page.get_by_role("button", name="Empty the trash…").click(); page.wait_for_selector("[role=dialog]")
    page.locator("[role=dialog]").get_by_role("button", name="Empty the trash").click(); page.wait_for_timeout(1300)
    check("trash emptied (server)", trash_titles() == ([], []))
    check("trash emptied: files erased", originals() == files_before - 2, f"{files_before} → {originals()}")
    check("trash emptied: empty screen", page.locator("[data-testid=trash-empty]").count() == 1)
    check("the emptied albums are gone", "NEOWISE" not in flat(api("/albums/tree")["body"]))

    # --- anonymous: nothing is exposed
    anon = browser.new_context().new_page()
    anon.goto(B + "/")
    st = anon.evaluate("async () => (await fetch('/api/trash')).status")
    check("the trash is refused to anonymous visitors", st == 401, str(st))

    check("no CSP violation", csp_hits == [], str(csp_hits[:2]))
    check("no unexpected API error response", unexpected == [], str(unexpected[:4]))
    real = [e for e in errors if "Failed to load resource" not in e]
    check("no JavaScript error", real == [], str(real[:3]))
    browser.close()

ok = sum(1 for _, o, _ in results if o)
print(f"\n{ok}/{len(results)} checks passed")
