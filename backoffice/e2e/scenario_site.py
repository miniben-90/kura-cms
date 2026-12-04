import sys
from helpers import *
import requests

def pub(path, **kw): return requests.get(B + path, allow_redirects=False, timeout=10, **kw)
def center(d, el):
    d.execute_script("arguments[0].scrollIntoView({block:'center'})", el); time.sleep(0.2); return el
def card(d, name): return d.find_element(By.CSS_SELECTOR, f"li[data-theme='{name}']")
def set_color(d, el, hex_):
    d.execute_script("const e = arguments[0]; const set = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set; set.call(e, arguments[1]); e.dispatchEvent(new Event('input', {bubbles: true}))", el, hex_)

d = driver(1600, 950)
try:
    login(d, "/admin/site"); wait(d, EC.presence_of_element_located((By.CSS_SELECTOR, "li[data-theme]"))); time.sleep(1.0); watch(d)

    # ============ navigation ============
    check("/site redirects to Themes", d.current_url.endswith("/admin/site/themes"), d.current_url)
    pages = [a.text for a in d.find_elements(By.CSS_SELECTOR, "aside[aria-label=Site] a")]
    check("five pages: Site publication, SEO, Themes, Redirects, Code and resources", pages == ["Site publication", "SEO", "Themes", "Redirects", "Code and resources"], str(pages))
    check("the \"Site\" tab is active", d.find_element(By.XPATH, "//header//a[normalize-space()='Site']").get_attribute("aria-current") == "page")

    # ============ themes ============
    names = [li.get_attribute("data-theme") for li in d.find_elements(By.CSS_SELECTOR, "li[data-theme]")]
    check("every installed theme is listed", names == ["couleur", "default", "futur", "sombre", "syntaxe"], str(names))
    check("the default theme is active", card(d, "default").get_attribute("data-active") == "true" and "Active" in card(d, "default").text)
    check("child theme: author, version, parent", all(x in card(d, "sombre").text for x in ["v0.2.0", "by Moi", "Inherits from \"default\""]), card(d, "sombre").text)
    check("incompatible theme: reason shown, neither activatable nor configurable", "api_version 2" in card(d, "futur").text and not card(d, "futur").find_element(By.XPATH, ".//button[normalize-space()='Settings']").is_enabled() and len(card(d, "futur").find_elements(By.XPATH, ".//button[normalize-space()='Activate']")) == 1 and not card(d, "futur").find_element(By.XPATH, ".//button[normalize-space()='Activate']").is_enabled())
    shot(d, "t1-themes")

    # activation
    check("before: the 404 is the default theme's", "Perdu dans la nuit" not in pub("/inexistant").text and pub("/inexistant").status_code == 404)
    card(d, "sombre").find_element(By.XPATH, ".//button[normalize-space()='Activate']").click(); time.sleep(1.8)
    check("activation: the \"Active\" badge changes card", card(d, "sombre").get_attribute("data-active") == "true" and card(d, "default").get_attribute("data-active") == "false")
    check("… and the public site uses the new theme", "Perdu dans la nuit" in pub("/inexistant").text)
    card(d, "syntaxe").find_element(By.XPATH, ".//button[normalize-space()='Activate']").click(); time.sleep(1.8)
    check("theme with a broken template: rejected, the faulty file is named", "casse.html" in card(d, "syntaxe").text, card(d, "syntaxe").text[-200:])
    check("… and the active theme did not change", card(d, "sombre").get_attribute("data-active") == "true" and "Perdu dans la nuit" in pub("/inexistant").text)
    shot(d, "t2-activation-error")
    card(d, "default").find_element(By.XPATH, ".//button[normalize-space()='Activate']").click(); time.sleep(1.8)
    check("back to the default theme", card(d, "default").get_attribute("data-active") == "true" and "Perdu dans la nuit" not in pub("/inexistant").text)

    # ============ theme settings (form generated from the schema) ============
    card(d, "default").find_element(By.XPATH, ".//button[normalize-space()='Settings']").click(); time.sleep(1.0)
    section = d.find_element(By.CSS_SELECTOR, "section[aria-label='Settings of the theme default']")
    labels = [l.text for l in section.find_elements(By.CSS_SELECTOR, "label")]
    check("one field per schema setting, no accent color (set by the theme's CSS)", all(x in " ".join(labels) for x in ["Grid layout", "Photos per page", "Photos on the home page", "Essays per page", "Show EXIF data"]) and "Accent color" not in " ".join(labels), str(labels))
    check("nothing to save at first", not d.find_element(By.XPATH, '//button[normalize-space()="Save"]').is_enabled())
    Select(center(d, d.find_element(By.ID, "theme-layout"))).select_by_value("grid")
    fill(center(d, d.find_element(By.ID, "theme-photos_per_page")), "12")
    center(d, d.find_element(By.XPATH, "//section[@aria-label='Settings of the theme default']//label[normalize-space()='Enabled']")).click(); time.sleep(0.4)
    check("changes detected", d.find_element(By.XPATH, '//button[normalize-space()="Save"]').is_enabled())
    shot(d, "t3-theme-settings")
    d.execute_script("arguments[0].click()", d.find_element(By.XPATH, '//button[normalize-space()="Save"]')); time.sleep(1.8)
    stored = api(d, "/themes/default")["stored"]
    check("only the differences from the defaults are saved", stored == {"layout": "grid", "photos_per_page": 12, "show_exif": False}, str(stored))
    home = pub("/photos").text  # the home shows the featured photos, without a grid for two of them
    check("the public site applies the settings", "grid--grid" in home and "--accent:" not in home)
    fill(center(d, d.find_element(By.ID, "theme-photos_per_page")), "3"); time.sleep(0.4)
    check("out-of-range value: immediate message, saving blocked", "At least 6" in section.text and not d.find_element(By.XPATH, '//button[normalize-space()="Save"]').is_enabled(), section.text[-200:])
    fill(center(d, d.find_element(By.ID, "theme-photos_per_page")), "12")
    click_text(d, "button", "Reset to default values"); time.sleep(0.5); js_click(d, '//div[@role="dialog"]//button[normalize-space()="Reset"]'); time.sleep(1.8)
    check("reset: nothing stored anymore, site back to its original state", api(d, "/themes/default")["stored"] is None and "grid--masonry" in pub("/photos").text)

    # ============ color field (theme that declares an accent_color setting) ============
    card(d, "couleur").find_element(By.XPATH, ".//button[normalize-space()='Activate']").click(); time.sleep(1.8)
    check("a theme with an accent setting injects it", "<style>:root { --accent: #2f4fd8; }</style>" in pub("/").text)
    card(d, "couleur").find_element(By.XPATH, ".//button[normalize-space()='Settings']").click(); time.sleep(1.0)
    section = d.find_element(By.CSS_SELECTOR, "section[aria-label='Settings of the theme couleur']")
    set_color(d, d.find_element(By.ID, "theme-accent_color"), "#ff0000"); time.sleep(0.4)
    set_color(d, d.find_element(By.CSS_SELECTOR, "input[aria-label=\"Accent color (code)\"]"), "red"); time.sleep(0.4)
    check("invalid color: message and saving blocked", "#rrggbb" in section.text and not d.find_element(By.XPATH, '//button[normalize-space()="Save"]').is_enabled())
    set_color(d, d.find_element(By.CSS_SELECTOR, "input[aria-label=\"Accent color (code)\"]"), "#ff0000"); time.sleep(0.4)
    d.execute_script("arguments[0].click()", d.find_element(By.XPATH, '//button[normalize-space()="Save"]')); time.sleep(1.8)
    check("the color is saved and applied", api(d, "/themes/couleur")["stored"] == {"accent_color": "#ff0000"} and "--accent: #ff0000" in pub("/").text)
    card(d, "default").find_element(By.XPATH, ".//button[normalize-space()='Activate']").click(); time.sleep(1.8)
    check("back to the default theme: no inline accent", "--accent:" not in pub("/").text)

    # ============ redirects ============
    click_text(d, "a", "Redirects"); wait(d, EC.presence_of_element_located((By.ID, "red-from"))); time.sleep(1.0)
    check("no redirect at first", "No redirects" in d.find_element(By.TAG_NAME, "main").text)
    check("creation impossible while the fields are empty", not d.find_element(By.XPATH, '//button[normalize-space()="Create"]').is_enabled())
    d.find_element(By.ID, "red-from").send_keys("ancien"); d.find_element(By.ID, "red-to").send_keys("/photos")
    d.find_element(By.XPATH, '//button[normalize-space()="Create"]').click(); time.sleep(0.5)
    check("old path without \"/\": clear message, nothing sent", "start with" in d.find_element(By.CSS_SELECTOR, "[role=alert]").text and api(d, "/redirects")["meta"]["total"] == 0)
    fill(d.find_element(By.ID, "red-from"), "/ancien"); d.find_element(By.XPATH, '//button[normalize-space()="Create"]').click(); time.sleep(1.5)
    check("redirect created", len(d.find_elements(By.CSS_SELECTOR, "tr[data-redirect]")) == 1 and "/ancien" in d.find_element(By.CSS_SELECTOR, "tr[data-redirect]").text)
    r = pub("/ancien")
    check("the visitor is redirected (301)", (r.status_code, r.headers.get("location")) == (301, "/photos"), str((r.status_code, r.headers.get("location"))))
    d.refresh(); wait(d, EC.presence_of_element_located((By.CSS_SELECTOR, "tr[data-redirect]"))); time.sleep(0.8)
    check("visits are counted", d.find_element(By.CSS_SELECTOR, "tr[data-redirect] td.tabular-nums").text == "1")
    fill(d.find_element(By.ID, "red-from"), "/ancien"); fill(d.find_element(By.ID, "red-to"), "/albums"); d.find_element(By.XPATH, '//button[normalize-space()="Create"]').click(); time.sleep(1.2)
    check("duplicate: rejected with the server message", len(d.find_elements(By.CSS_SELECTOR, "[role=alert]")) == 1 and "ancien" in d.find_element(By.CSS_SELECTOR, "[role=alert]").text.lower(), d.find_element(By.TAG_NAME, "main").text[-200:])
    Select(d.find_element(By.ID, "red-status")).select_by_value("302"); fill(d.find_element(By.ID, "red-from"), "/temporaire"); fill(d.find_element(By.ID, "red-to"), "https://exemple.fr/"); d.find_element(By.XPATH, '//button[normalize-space()="Create"]').click(); time.sleep(1.2)
    r = pub("/temporaire"); check("temporary redirect to a full address", (r.status_code, r.headers.get("location")) == (302, "https://exemple.fr/"), str((r.status_code, r.headers.get("location"))))

    ph = api(d, "/photos?q=Androm")["data"][0]
    old_slug = ph["slug"]
    api(d, f"/photos/{ph['id']}", "PATCH", {"slug": "andromede-renommee"})
    d.refresh(); wait(d, EC.presence_of_element_located((By.CSS_SELECTOR, "tr[data-redirect]"))); time.sleep(0.8)
    check("an address change creates an automatic redirect", f"/photos/{old_slug}" in d.find_element(By.TAG_NAME, "main").text and "Address change" in d.find_element(By.TAG_NAME, "main").text)
    shot(d, "t4-redirects")
    fill(d.find_element(By.CSS_SELECTOR, "input[aria-label='Search a redirect']"), old_slug); time.sleep(1.5)
    check("search: only keeps the matching redirects", len(d.find_elements(By.CSS_SELECTOR, "tr[data-redirect]")) == 1)
    fill(d.find_element(By.CSS_SELECTOR, "input[aria-label='Search a redirect']"), "zzz"); time.sleep(1.5)
    check("search without results: message", "No redirect matches" in d.find_element(By.TAG_NAME, "main").text)
    fill(d.find_element(By.CSS_SELECTOR, "input[aria-label='Search a redirect']"), "ancien"); time.sleep(1.5)
    d.find_element(By.CSS_SELECTOR, "tr[data-redirect] button").click(); time.sleep(0.5)
    check("deletion: confirmation explaining the consequence", "404" in d.find_element(By.CSS_SELECTOR, "[role=dialog]").text)
    js_click(d, '//div[@role="dialog"]//button[normalize-space()="Delete"]'); time.sleep(1.5)
    check("redirect deleted: the old address gives 404", pub("/ancien").status_code == 404)

    rep = report(d); check("no CSP violation", not rep["csp"], str(rep["csp"])); check("no JavaScript error", not rep["err"], str(rep["err"]))
finally:
    d.quit()
summary()
