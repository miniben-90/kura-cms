"""Site icon (favicon) from Site → Site publication, Playwright + installed Chrome, against a server seeded with
`cargo run -- seed` (BASE). Leaves the site without an uploaded icon (the theme's default). Run: python e2e/scenario_site_icon.py
"""
import base64, os, re, sys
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
    page = browser.new_page(viewport={"width": 1400, "height": 950})
    errors = []
    page.on("pageerror", lambda e: errors.append(str(e)))
    # 4xx answers of the refused uploads are expected in the console.
    page.on("console", lambda m: m.type == "error" and not re.search(r"\b(4\d\d)\b", m.text) and errors.append(m.text))

    page.goto(B + "/admin/login")
    page.fill("[name=email]", "admin@example.com")
    page.fill("[name=password]", "dev-password-123")
    page.click("button[type=submit]")
    page.wait_for_selector("[data-photo-id]")
    page.evaluate("fetch('/api/site/icon', {method: 'DELETE'})")  # start from the default

    page.goto(B + "/admin/site/site")
    field = page.locator("[data-testid=site-icon]")
    source = page.locator("[data-testid=site-icon-source]")
    field.wait_for()
    page.wait_for_function("() => document.querySelector('[data-testid=site-icon-source]').textContent.includes('default')", timeout=5000)
    check("default: the theme's icon, previewed", "theme's default" in source.inner_text() and field.locator("img").count() == 6)
    page.wait_for_function("() => [...document.querySelectorAll('[data-testid=site-icon] img')].every(i => i.complete && i.naturalWidth > 0)", timeout=5000)
    check("previews loaded", field.locator("[data-loading-placeholder]").count() == 0)
    check("no Remove button for the default", page.get_by_role("button", name="Remove").count() == 0)

    # A distinct wide image, drawn in the page.
    data_url = page.evaluate("""() => { const c = document.createElement('canvas'); c.width = 600; c.height = 300;
        const g = c.getContext('2d'); g.fillStyle = '#2a9d8f'; g.fillRect(0, 0, 600, 300); g.fillStyle = '#fff'; g.fillRect(250, 100, 100, 100);
        return c.toDataURL('image/png') }""")
    png = base64.b64decode(data_url.split(",")[1])
    before = page.evaluate("fetch('/favicon.ico').then(r => r.arrayBuffer()).then(b => b.byteLength)")
    field.locator("input[type=file]").set_input_files({"name": "wide.png", "mimeType": "image/png", "buffer": png})
    page.wait_for_function("() => document.querySelector('[data-testid=site-icon-source]').textContent.includes('Your icon')", timeout=10000)
    check("upload: 'Your icon', Replace and Remove", page.get_by_role("button", name=re.compile("Replace")).count() == 1 and page.get_by_role("button", name="Remove").count() == 1)
    info = page.evaluate("fetch('/api/site/icon').then(r => r.json())")
    src = field.locator("img").first.get_attribute("src")
    check("preview shows the new version", src == info["urls"]["png_32"], f"{src} vs {info['urls']['png_32']}")
    after = page.evaluate("fetch('/favicon.ico', {cache: 'reload'}).then(r => r.arrayBuffer()).then(b => b.byteLength)")
    check("/favicon.ico serves the uploaded icon", after != before, f"{before} → {after}")
    home = page.evaluate("fetch('/', {cache: 'reload'}).then(r => r.text())")
    check("public pages link the new icon", f'href="{info["urls"]["png_180"]}"' in home)
    size = page.evaluate(f"new Promise(r => {{ const i = new Image(); i.onload = () => r([i.naturalWidth, i.naturalHeight]); i.src = '{info['urls']['png_512']}' }})")
    check("512 px square made from a wide image", size == [512, 512], str(size))

    # Refused: SVG (server), too large (checked before sending).
    svg = b'<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64"><rect width="64" height="64"/></svg>'
    field.locator("input[type=file]").set_input_files({"name": "logo.svg", "mimeType": "image/svg+xml", "buffer": svg})
    page.get_by_text("SVG is not accepted").wait_for(timeout=5000)
    check("SVG refused with a message, icon kept", "Your icon" in source.inner_text())
    field.locator("input[type=file]").set_input_files({"name": "huge.png", "mimeType": "image/png", "buffer": b"\0" * (6 * 1024 * 1024)})
    page.get_by_text("larger than 5 MB").wait_for(timeout=5000)
    check("too large refused before sending", "Your icon" in source.inner_text())

    # Remove: back to the theme's icon.
    page.get_by_role("button", name="Remove").click()
    page.wait_for_function("() => document.querySelector('[data-testid=site-icon-source]').textContent.includes('default')", timeout=10000)
    check("removed: the theme's icon again", page.get_by_role("button", name="Remove").count() == 0)

    check("no page error", not errors, str(errors[:3]))
    browser.close()

print(f"\n{total - fails}/{total} checks passed")
sys.exit(1 if fails else 0)
