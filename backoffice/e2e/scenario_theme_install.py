"""Theme installation from Site → Themes (docs/THEMES.md, "Installing a theme"), Playwright + Chrome, `sample` data set:
a refused archive and its reason, the report of a theme with scripts, cancel, install, preview (owner only), activate,
update, restore the previous version and back, a child theme without scripts, removal rules and removal. Leaves the site
on the default theme with nothing installed.
Run: python e2e/run.py theme_install
"""
import io
import os
import re
import urllib.error
import urllib.request
import tempfile
import zipfile

from playwright.sync_api import sync_playwright

from common import BASE as B, OUT, chromium

INSTALLED = os.environ.get("E2E_THEMES_DIR", "")  # the server's THEMES_DIR, where themes get installed
results = []


def check(label, ok, detail=""):
    results.append(bool(ok))
    print(("  ok  " if ok else "  FAIL") + f" {label}" + (f"  ({detail})" if detail and not ok else ""))


def archive(name, entries):
    """A zip file on disk, its entries in a folder (as GitHub's "Download ZIP" does)."""
    path = os.path.join(tempfile.gettempdir(), name)
    with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as z:
        for rel, body in entries.items():
            z.writestr(rel, body)
    return path


def anonymous(path):
    """A visitor's request: no cookie at all (urllib, outside the browser)."""
    try:
        with urllib.request.urlopen(B + path) as r:
            return r.status, r.read().decode()
    except urllib.error.HTTPError as e:
        return e.code, e.read().decode()


def sepia(version, marker):
    return archive(f"sepia-{version}.zip", {
        "sepia-main/theme.toml": f'name = "sepia"\nversion = "{version}"\nauthor = "Moi"\ndescription = "Tons chauds"\napi_version = 1\nparent = "default"\n',
        "sepia-main/templates/404.html": "{% extends 'base.html' %}{% block content %}<p class=\"sepia\">" + marker + "</p>{% endblock %}",
        "sepia-main/assets/app.js": "document.documentElement.dataset.sepia = '1';",
        "sepia-main/locales/fr.ftl": "photos = Clichés\n",
        "sepia-main/README.md": "# Sepia",
    })


with sync_playwright() as p:
    br = chromium(p)
    pg = br.new_page(viewport={"width": 1400, "height": 950})
    msgs, errors = [], []
    pg.on("console", lambda m: msgs.append(m.text))
    # The refused archive answers 422: expected in the console.
    pg.on("console", lambda m: m.type == "error" and not re.search(r"\b4\d\d\b", m.text) and errors.append(m.text))
    pg.on("pageerror", lambda e: errors.append(str(e)))
    pg.goto(B + "/admin/login")
    pg.wait_for_load_state("networkidle")
    pg.fill("input[type=email]", "moi@exemple.fr")
    pg.fill("input[type=password]", "mon-mot-de-passe-long")
    pg.keyboard.press("Enter")
    pg.wait_for_url(lambda u: "/login" not in u, timeout=15000)
    pg.goto(B + "/admin/site/themes")
    install_button = pg.get_by_role("button", name="Install a theme…")
    install_button.wait_for(timeout=10000)
    check("the Install button is offered", install_button.is_visible())

    def card(name):
        return pg.locator(f"li[data-theme='{name}']")

    def upload(path):
        pg.locator("input[aria-label='Theme archive']").set_input_files(path)

    # 1. A refused archive: the reason, no dialog.
    upload(archive("bad.zip", {"theme.toml": 'name = "bad"\nversion = "1"\napi_version = 1\n', "index.php": "<?php"}))
    pg.wait_for_selector("[data-testid=theme-upload-error]", timeout=10000)
    check("refused archive: the reason names the file", "index.php" in pg.locator("[data-testid=theme-upload-error]").inner_text())
    check("… and no report", pg.locator("[data-testid=theme-report]").count() == 0)

    # 2. The report, then Cancel: nothing installed, the upload dropped.
    upload(sepia("1.0.0", "Perdu dans le sépia"))
    pg.wait_for_selector("[data-testid=theme-report]", timeout=10000)
    dialog = pg.get_by_role("dialog")
    check("report titled 'Install the theme \"sepia\"'", 'Install the theme "sepia"' in dialog.inner_text())
    check("the upload error is gone", pg.locator("[data-testid=theme-upload-error]").count() == 0)
    scripts = pg.locator("[data-testid=theme-scripts]")
    check("its script is listed with the warning", scripts.count() == 1 and "assets/app.js" in scripts.inner_text()
          and "act as you" in scripts.inner_text(), scripts.inner_text() if scripts.count() else "")
    report = pg.locator("[data-testid=theme-report]").inner_text()
    check("version, author, parent, own template, language", all(x in report for x in ["1.0.0", "Moi", "default", "404.html", "fr"]), report)
    pg.screenshot(path=os.path.join(OUT, "report.png"))
    dialog.get_by_role("button", name="Cancel").click()
    pg.wait_for_timeout(600)
    check("cancel: no sepia card", card("sepia").count() == 0)
    staging = os.path.join(INSTALLED, ".staging")
    check("cancel: the upload is dropped on the server", not INSTALLED or not os.path.isdir(staging) or not os.listdir(staging),
          str(os.listdir(staging)) if INSTALLED and os.path.isdir(staging) else "")

    # 3. Install: a card marked Installed, not active.
    upload(sepia("1.0.0", "Perdu dans le sépia"))
    pg.wait_for_selector("[data-testid=theme-report]", timeout=10000)
    pg.get_by_role("dialog").get_by_role("button", name="Install").click()
    card("sepia").wait_for(timeout=10000)
    check("installed: its card, marked Installed, not active", "installed" in card("sepia").inner_text().lower() and card("sepia").get_attribute("data-active") == "false")
    check("… and removable", card("sepia").get_by_role("button", name="Remove the theme sepia").is_enabled())
    check("default has no Remove button (server folder)", card("default").get_by_role("button", name=re.compile("Remove")).count() == 0)

    # 3b. Preview: a new tab shows the site with sepia and a banner, to this browser only; then ended.
    with pg.context.expect_page() as new_tab:
        card("sepia").get_by_role("button", name="Preview the theme sepia").click()
    tab = new_tab.value
    tab.wait_for_load_state()
    tab.wait_for_url(B + "/", timeout=10000)
    check("preview: the new tab shows the site with the banner", "Preview of the theme “sepia”" in tab.content())
    lost = tab.request.get(B + "/nowhere")
    check("preview: its pages use the theme", "Perdu dans le sépia" in lost.text() and lost.headers.get("cache-control") == "private, no-store")
    st, body = anonymous("/nowhere")
    check("preview: a visitor still gets the active theme", "Perdu dans le sépia" not in body and "kura-theme-preview" not in body)
    tab.screenshot(path=os.path.join(OUT, "preview-site.png"))
    tab.close()
    status = pg.locator("[data-testid=theme-preview-status]")
    check("preview: the Themes page says so", status.count() == 1 and '"sepia"' in status.inner_text())
    pg.screenshot(path=os.path.join(OUT, "preview.png"))
    status.get_by_role("button", name="End the preview").click()
    pg.wait_for_selector("[data-testid=theme-preview-status]", state="detached", timeout=10000)
    check("preview ended: the owner sees the active theme again", "Perdu dans le sépia" not in pg.request.get(B + "/nowhere").text())

    # 4. Activate it: the site uses it; it can no longer be removed.
    card("sepia").get_by_role("button", name="Activate").click()
    pg.wait_for_function("() => document.querySelector(\"li[data-theme='sepia']\")?.dataset.active === 'true'", timeout=10000)
    lost = pg.request.get(B + "/nowhere")
    check("public site: its 404 page", lost.status == 404 and "Perdu dans le sépia" in lost.text())
    remove = card("sepia").get_by_role("button", name="Remove the theme sepia")
    check("active: Remove disabled, the reason in its title", remove.is_disabled() and "active theme" in (remove.get_attribute("title") or ""))

    # 5. Update: the report says so; the site changes at once.
    upload(sepia("1.1.0", "Toujours perdu"))
    pg.wait_for_selector("[data-testid=theme-report]", timeout=10000)
    dialog = pg.get_by_role("dialog")
    check("update: 'Update the theme' and the replaced version", 'Update the theme "sepia"' in dialog.inner_text() and "installed version 1.0.0" in dialog.inner_text())
    dialog.get_by_role("button", name="Update").click()
    pg.wait_for_function("() => document.querySelector(\"li[data-theme='sepia']\")?.textContent.includes('v1.1.0')", timeout=10000)
    check("updated: v1.1.0 on its card, still active", card("sepia").get_attribute("data-active") == "true")
    check("public site: the new version at once", "Toujours perdu" in pg.request.get(B + "/nowhere").text())

    # 5b. Restore the previous version, then come back.
    check("the replaced version is offered", "Previous version: v1.0.0" in card("sepia").inner_text())
    card("sepia").get_by_role("button", name="Restore version 1.0.0 of the theme sepia").click()
    confirm = pg.get_by_role("alertdialog").or_(pg.get_by_role("dialog"))
    check("restore: the confirmation names both versions", "1.0.0" in confirm.inner_text() and "1.1.0" in confirm.inner_text())
    confirm.get_by_role("button", name="Restore", exact=True).click()
    pg.wait_for_function("() => document.querySelector(\"li[data-theme='sepia']\")?.textContent.includes('Previous version: v1.1.0')", timeout=10000)
    check("restored: v1.0.0, and v1.1.0 kept", "Previous version: v1.1.0" in card("sepia").inner_text())
    check("public site: the restored version at once", "Perdu dans le sépia" in anonymous("/nowhere")[1])
    card("sepia").get_by_role("button", name="Restore version 1.1.0 of the theme sepia").click()
    pg.get_by_role("alertdialog").or_(pg.get_by_role("dialog")).get_by_role("button", name="Restore", exact=True).click()
    pg.wait_for_function("() => document.querySelector(\"li[data-theme='sepia']\")?.textContent.includes('Previous version: v1.0.0')", timeout=10000)
    check("and back to v1.1.0", "Toujours perdu" in anonymous("/nowhere")[1])

    # 5c. Download it as a zip: the file is named after the version and holds the theme's files.
    with pg.expect_download() as dl:
        card("sepia").get_by_role("link", name="Download the theme sepia as a zip").click()
    download = dl.value
    path = download.path()
    with zipfile.ZipFile(path) as z:
        names = z.namelist()
        manifest = z.read("sepia/theme.toml").decode() if "sepia/theme.toml" in names else ""
    check("download: sepia-1.1.0.zip with its files", download.suggested_filename == "sepia-1.1.0.zip"
          and "sepia/templates/404.html" in names and 'version = "1.1.0"' in manifest, f"{download.suggested_filename} {names}")

    # 6. A child of sepia without scripts: "No JavaScript"; sepia then cannot be removed.
    upload(archive("plain.zip", {
        "theme.toml": 'name = "plain"\nversion = "0.1.0"\napi_version = 1\nparent = "sepia"\n',
        "assets/extra.css": "body { letter-spacing: 0.01em; }",
    }))
    pg.wait_for_selector("[data-testid=theme-report]", timeout=10000)
    check("no script: said plainly", pg.locator("[data-testid=theme-no-scripts]").count() == 1 and pg.locator("[data-testid=theme-scripts]").count() == 0)
    pg.get_by_role("dialog").get_by_role("button", name="Install").click()
    card("plain").wait_for(timeout=10000)

    # 7. Removal: back to default, remove the child, then sepia.
    card("default").get_by_role("button", name="Activate").click()
    pg.wait_for_function("() => document.querySelector(\"li[data-theme='default']\")?.dataset.active === 'true'", timeout=10000)
    remove = card("sepia").get_by_role("button", name="Remove the theme sepia")
    check("a parent: Remove disabled, the child named", remove.is_disabled() and "plain" in (remove.get_attribute("title") or ""))
    card("plain").get_by_role("button", name="Remove the theme plain").click()
    confirm = pg.get_by_role("alertdialog").or_(pg.get_by_role("dialog"))
    check("confirmation names the theme", 'Remove the theme "plain"?' in confirm.inner_text())
    confirm.get_by_role("button", name="Remove", exact=True).click()
    pg.wait_for_function("() => !document.querySelector(\"li[data-theme='plain']\")", timeout=10000)
    card("sepia").get_by_role("button", name="Remove the theme sepia").click()
    pg.get_by_role("dialog").get_by_role("button", name="Remove", exact=True).click()
    pg.wait_for_function("() => !document.querySelector(\"li[data-theme='sepia']\")", timeout=10000)
    check("both removed, their files gone", card("sepia").count() == 0 and (not INSTALLED or not os.path.exists(os.path.join(INSTALLED, "sepia"))))
    check("public site back to the default theme", "Toujours perdu" not in pg.request.get(B + "/nowhere").text())

    diag = [m for m in msgs if "[" in m and "]" in m and m[m.index("[") + 1:m.index("]")].isupper()]
    check("no Solid diagnostics", not diag, str(diag[:3]))
    check("no console errors (other than the refused archive's 422)", not errors, str(errors[:3]))
    br.close()

print(f"{sum(results)}/{len(results)} checks passed")
