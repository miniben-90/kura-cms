"""Block text editor, end to end (Playwright + Chromium): creation, blocks from the palette, typing in the (themed) canvas,
Enter = split, formatting, drag and drop, undo, photo, autosave (checked on the server), preview, publication."""
import os
import re
from playwright.sync_api import sync_playwright

from common import BASE as B, OUT, STORAGE, chromium
results = []
def check(name, ok, detail=""):
    results.append((name, bool(ok), detail)); print(("✓ " if ok else "✗ ") + name + (f"  [{detail}]" if detail and not ok else ""), flush=True)

with sync_playwright() as pw:
    browser = chromium(pw)
    ctx = browser.new_context(viewport={"width": 1600, "height": 950}, locale="en-GB")
    page = ctx.new_page()
    errors, csp = [], []
    page.on("pageerror", lambda e: errors.append(str(e)))
    page.on("console", lambda m: m.type == "error" and errors.append(m.text))
    page.on("console", lambda m: "Content Security Policy" in m.text and csp.append("…" + m.text[-120:] + " @ " + (m.location.get("url") or "")))
    bad = []
    page.on("response", lambda r: r.status >= 400 and r.status != 401 and "/essays/" not in r.url and not (r.status == 404 and "/api/settings/" in r.url) and bad.append(f"{r.status} {r.request.method} {r.url}"))

    def api(path, method="GET", body=None):
        return page.evaluate("""async ([path, method, body]) => { const r = await fetch('/api' + path, {method, credentials:'same-origin', headers: body ? {'Content-Type':'application/json'} : {}, body: body ? JSON.stringify(body) : undefined});
          let j = null; try { j = await r.json() } catch(e) {} return {status: r.status, body: j} }""", [path, method, body])

    page.goto(B + "/admin"); page.fill("[name=email]", "moi@exemple.fr"); page.fill("[name=password]", "mon-mot-de-passe-long")
    page.click("button[type=submit]"); page.wait_for_selector("aside[aria-label=Library]")

    # --- list, creation
    page.goto(B + "/admin/text"); page.wait_for_selector("h1:has-text('Texts')")
    check("the list of texts is shown", True)
    page.get_by_role("button", name="New essay").click()
    page.wait_for_url("**/admin/text/*"); tid = int(page.url.rstrip("/").split("/")[-1])
    page.wait_for_selector("iframe[title='Page being edited']", timeout=15000)
    fr = page.frame_locator("iframe[title='Page being edited']")
    fr.locator("[data-empty-doc]").wait_for(timeout=15000)
    check("the canvas shows the theme page with the empty document prompt", True)
    check("the iframe is same-origin and under CSP (no error)", csp == [], str(csp[:2]))

    def doc(): return api(f"/texts/{tid}/doc")["body"]["doc"]["blocks"]
    def wait_saved(): page.locator("[data-testid=save-state]", has_text=re.compile(r"^Saved$")).wait_for(timeout=8000); page.wait_for_timeout(200)
    def palette(label): page.locator("aside[aria-label=Blocks]").get_by_role("button", name=label, exact=False).first.click(); page.wait_for_timeout(700)

    page.get_by_label("Title", exact=True).fill("Essai de bout en bout")

    # --- adding from the palette, typing in the theme page
    palette("Heading")
    check("a heading block is created and rendered in the canvas", fr.locator("[data-block] >> nth=0").count() == 1 and fr.locator("h2[data-block]").count() == 1)
    page.keyboard.type("Une nuit claire"); page.wait_for_timeout(300)
    palette("Paragraph")
    page.keyboard.type("Premier paragraphe"); page.wait_for_timeout(300)
    wait_saved()
    b = doc()
    check("autosave: heading and paragraph on the server", len(b) == 2 and b[0]["type"] == "heading" and "Une nuit claire" in b[0]["html"] and "Premier paragraphe" in b[1]["html"], str(b))
    check("typing did not lose the focus (full text)", fr.locator("h2[data-block]").inner_text().strip() == "Une nuit claire")

    # --- Enter splits the paragraph
    p = fr.locator("p[data-block][data-field]").first
    p.click(); page.keyboard.press("End")
    for _ in range(len(" paragraphe")): page.keyboard.press("ArrowLeft")
    page.keyboard.press("Enter"); page.wait_for_timeout(900)
    page.keyboard.type("Second"); page.wait_for_timeout(300); wait_saved()
    b = doc(); paras = [x for x in b if x["type"] == "paragraph"]
    check("Enter splits the paragraph in two", len(paras) == 2 and "Premier" in paras[0]["html"] and "Second" in paras[1]["html"], str(b))

    # --- formatting
    p0 = fr.locator("p[data-block][data-field]").first
    p0.click(click_count=3); page.wait_for_timeout(200)
    page.get_by_role("button", name="Bold").click(); page.wait_for_timeout(500); wait_saved()
    html0 = [x for x in doc() if x["type"] == "paragraph"][0]["html"]
    check("bold is applied (allowed tag)", "<b>" in html0 or "<strong>" in html0, html0)

    # --- undo / redo
    before = len(doc())
    palette("Separator"); wait_saved()
    check("a separator is added", len(doc()) == before + 1 and fr.locator("hr[data-block]").count() == 1)
    page.get_by_role("button", name="Undo").click(); page.wait_for_timeout(900); wait_saved()
    check("Undo removes the separator (canvas and server)", len(doc()) == before and fr.locator("hr[data-block]").count() == 0)
    page.get_by_role("button", name="Redo").click(); page.wait_for_timeout(900); wait_saved()
    check("Redo brings it back", len(doc()) == before + 1)

    # --- block toolbar: duplicate then delete
    fr.locator("hr[data-block]").click(); page.wait_for_timeout(300)
    check("the toolbar of the selected block appears", fr.locator(".kura-toolbar.kura-on").count() == 1)
    fr.locator(".kura-toolbar button[data-act=duplicate]").click(); page.wait_for_timeout(900); wait_saved()
    check("Duplicate", fr.locator("hr[data-block]").count() == 2 and len(doc()) == before + 2)
    fr.locator(".kura-toolbar button[data-act=delete]").click(); page.wait_for_timeout(900)
    fr.locator("hr[data-block]").first.click(); fr.locator(".kura-toolbar button[data-act=delete]").click(); page.wait_for_timeout(900); wait_saved()
    check("Delete", fr.locator("hr[data-block]").count() == 0 and len(doc()) == before)

    # --- drag and drop from the palette
    src = page.locator("aside[aria-label=Blocks]").get_by_role("button", name="Quote").first
    tgt = fr.locator("h2[data-block]")
    src.drag_to(tgt, target_position={"x": 40, "y": 2}); page.wait_for_timeout(1200); wait_saved()
    b = doc()
    check("palette → page drag and drop: the quote is inserted before the heading", b[0]["type"] == "quote", str([x["type"] for x in b]))

    # --- gallery with photos of the library
    palette("Gallery")
    page.get_by_role("button", name="Choose photos").click(); page.wait_for_selector("[role=dialog]")
    tiles = page.locator("[role=dialog] button[aria-pressed]")
    tiles.nth(0).click(); tiles.nth(1).click()
    page.get_by_role("button", name="Confirm (2)").click(); page.wait_for_timeout(1000); wait_saved()
    g = [x for x in doc() if x["type"] == "gallery"][0]
    check("the gallery contains the 2 chosen photos", len(g["photo_ids"]) == 2, str(g))
    check("the gallery is rendered with the theme (images)", fr.locator(".kura-gallery picture").count() == 2)

    # --- preview = public page of the theme, without editing markers
    page.get_by_role("button", name="Preview").click(); page.wait_for_timeout(1500)
    pv = page.frame_locator("iframe[title='Text preview']")
    pv.locator("body").wait_for()
    check("preview: the text is shown", pv.locator("text=Une nuit claire").count() >= 1)
    check("preview: no editing marker", pv.locator("[data-block]").count() == 0 and pv.locator(".kura-toolbar").count() == 0)
    page.get_by_role("button", name="Edit").click(); page.wait_for_timeout(1500)
    fr = page.frame_locator("iframe[title='Page being edited']"); fr.locator("[data-block]").first.wait_for(timeout=10000)
    check("back to editing: the blocks are there again", fr.locator("[data-block]").count() >= 4)

    # --- publication
    check("before publication: draft invisible to the public", page.evaluate("async () => (await fetch('/essays/essai-de-bout-en-bout')).status") == 404)
    page.get_by_role("button", name="Publish", exact=True).click(); page.wait_for_selector("[role=dialog]")
    page.locator("[role=dialog]").get_by_role("button", name="Publish", exact=True).click(); page.wait_for_timeout(1800)
    t = api(f"/texts/{tid}")["body"]
    check("published on the server, with no pending change", t["published"] is True and t.get("unpublished_changes") is False, str(t))
    anon = browser.new_context().new_page()
    r = anon.goto(B + "/essays/" + t["slug"])
    body = anon.content()
    check("public page: 200, content and images", r.status == 200 and "Une nuit claire" in body and body.count("<picture>") >= 2)
    check("public page: no editing marker nor canvas script", "data-block" not in body and "canvas.js" not in body and "contenteditable" not in body)
    check("public page: the bold heading is cleaned HTML", "<b>" in body or "<strong>" in body)

    # --- editing after publication
    fr.locator("h2[data-block]").click(); page.keyboard.press("End"); page.keyboard.type(" !"); page.wait_for_timeout(300); wait_saved()
    check("change after publication: \"Publish the changes\" offered", page.get_by_role("button", name="Publish the changes").count() == 1)
    check("the public page did not change", "Une nuit claire !" not in anon.goto(B + "/essays/" + t["slug"]).text())
    page.get_by_role("button", name="Remove from the site").click(); page.wait_for_timeout(1000)
    check("remove from the site: public 404", anon.goto(B + "/essays/" + t["slug"]).status == 404)

    # --- list
    page.goto(B + "/admin/text"); page.wait_for_selector("text=Essai de bout en bout")
    check("the list shows the text as a draft", page.locator("li:has-text('Essai de bout en bout'):has-text('Draft')").count() == 1)
    page.screenshot(path=f"{OUT}/texts-list.png")

    check("no CSP violation", csp == [], str(csp[:2]))
    check("no unexpected error response", bad == [], str(bad[:4]))
    real = [e for e in errors if "Failed to load resource" not in e]
    check("no JavaScript error", real == [], str(real[:3]))
    browser.close()

ok = sum(1 for _, o, _ in results if o)
print(f"\n{ok}/{len(results)} checks passed")
