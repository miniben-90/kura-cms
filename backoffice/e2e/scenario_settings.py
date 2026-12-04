import sys
from helpers import *

def nav(d, label): click_text(d, "a", label); time.sleep(1.0)
def save_btn(d): return d.find_element(By.XPATH, '//button[normalize-space()="Save"]')
def save(d):
    d.execute_script("arguments[0].click()", save_btn(d)); time.sleep(1.5)
def setting(d, key): 
    r = api(d, f"/settings/{key}"); return r.get("value") if r and "__status" not in r else None

d = driver(1600, 950)
try:
    login(d, "/admin/settings"); wait(d, EC.presence_of_element_located((By.CSS_SELECTOR, "aside[aria-label=Settings]"))); time.sleep(1.0); watch(d)

    # ============ navigation ============
    check("/settings redirects to Administrator", d.current_url.endswith("/admin/settings/admin"), d.current_url)
    links = [a.text for a in d.find_elements(By.CSS_SELECTOR, "aside[aria-label=Settings] a")]
    check("the 5 essential sections (Site publication and SEO are under Site)", links == ["Administrator", "Import", "Images", "API tokens", "System"], str(links))
    check("the \"Settings\" tab is active", d.find_element(By.XPATH, "//header//a[normalize-space()='Settings']").get_attribute("aria-current") == "page")

    # ============ Administrator ============
    wait(d, EC.presence_of_element_located((By.ID, "adm-email")))
    check("login address prefilled", d.find_element(By.ID, "adm-email").get_attribute("value") == "moi@exemple.fr")
    check("nothing to save at first", not save_btn(d).is_enabled())
    fill(d.find_element(By.ID, "adm-first"), "Hocine"); fill(d.find_element(By.CSS_SELECTOR, "input[aria-label='Last name']"), "Benkhadra")
    Select(d.find_element(By.ID, "adm-display")).select_by_value("first")
    check("changes detected: button enabled", save_btn(d).is_enabled())
    shot(d, "s1-admin")
    save(d)
    me = api(d, "/me")
    check("profile saved (server)", (me["first_name"], me["last_name"], me["public_display"]) == ("Hocine", "Benkhadra", "first"), str(me))
    check("the account name shows in the bar", "Hocine" in d.find_element(By.TAG_NAME, "header").text)
    check("button disabled again after saving", not save_btn(d).is_enabled())

    fill(d.find_element(By.ID, "adm-email"), "not-an-address"); save(d)
    check("invalid address: server message, nothing saved", "invalid" in d.find_element(By.CSS_SELECTOR, "[role=alert]").text and api(d, "/me")["email"] == "moi@exemple.fr", d.find_element(By.TAG_NAME, "main").text[-150:])
    fill(d.find_element(By.ID, "adm-email"), "moi@exemple.fr")

    d.find_element(By.CSS_SELECTOR, "input[aria-label='Current password']").send_keys("mon-mot-de-passe-long")
    d.find_element(By.CSS_SELECTOR, "input[aria-label='New password']").send_keys("a-new-strong-password")
    d.find_element(By.CSS_SELECTOR, "input[aria-label='Password confirmation']").send_keys("something-else-entirely")
    save(d)
    check("different confirmation: rejected with an explanation", "confirmation" in d.find_element(By.CSS_SELECTOR, "[role=alert]").text)
    old_ok = api(d, "/sessions", "POST", {"email": "moi@exemple.fr", "password": "mon-mot-de-passe-long"})
    check("… and the password did not change", old_ok and "__status" not in old_ok)
    fill(d.find_element(By.CSS_SELECTOR, "input[aria-label='Password confirmation']"), "a-new-strong-password"); save(d)
    check("password changed: the new one works", "__status" not in (api(d, "/sessions", "POST", {"email": "moi@exemple.fr", "password": "a-new-strong-password"}) or {}))
    check("… the old one is rejected", api(d, "/sessions", "POST", {"email": "moi@exemple.fr", "password": "mon-mot-de-passe-long"}).get("__status") == 401)
    check("… the password fields are emptied", d.find_element(By.CSS_SELECTOR, "input[aria-label='New password']").get_attribute("value") == "")

    # ============ Site publication (Site section) ============
    go(d, "/admin/site/site", "#site-lang"); time.sleep(0.5)
    check("Site publication lives in the Site section", d.find_element(By.XPATH, "//header//a[normalize-space()='Site']").get_attribute("aria-current") == "page")
    check("public address shown (read only)", B in d.find_element(By.TAG_NAME, "main").text)
    Select(centre(d.find_element(By.ID, "site-lang"))).select_by_value("fr"); fill(d.find_element(By.ID, "site-copy"), "© Hocine 2026")  # fr: not the default (en), so stored
    centre(d.find_element(By.XPATH, "//div[@aria-label='Enabled languages']//label[contains(., 'Deutsch')]")).click(); time.sleep(0.3)
    shot(d, "s2-site")
    save(d)
    check("language, languages, copyright saved", (setting(d, "site.language"), setting(d, "site.copyright")) == ("fr", "© Hocine 2026") and "de" in (setting(d, "site.languages") or []),
          str((setting(d, "site.language"), setting(d, "site.copyright"), setting(d, "site.languages"))))

    # ============ SEO ============
    nav(d, "SEO"); wait(d, EC.presence_of_element_located((By.ID, "seo-title")))
    fill(d.find_element(By.ID, "seo-title"), "Astrophotographie — Hocine"); fill(d.find_element(By.ID, "seo-desc"), "Nébuleuses, galaxies et amas.")
    fill(d.find_element(By.ID, "seo-keywords"), "astro, ciel")
    d.find_element(By.XPATH, "//button[@role='tab'][contains(., 'Deutsch')]").click(); time.sleep(0.3)
    check("another language shows the default value as placeholder", d.find_element(By.ID, "seo-title").get_attribute("placeholder") == "Astrophotographie — Hocine")
    fill(d.find_element(By.ID, "seo-title"), "Astrofotografie")
    shot(d, "s2-seo")
    save(d)
    seo = setting(d, "site.seo") or {}
    check("SEO saved per language", seo.get("fr", {}).get("title") == "Astrophotographie — Hocine" and seo.get("de", {}).get("title") == "Astrofotografie", str(seo))
    home = d.execute_async_script("const done = arguments[arguments.length-1]; fetch('/').then(r => r.text()).then(done)")
    check("the public site reflects the title and the language", "Astrophotographie — Hocine" in home and '<html lang="fr"' in home, home[:200])
    de = d.execute_async_script("const done = arguments[arguments.length-1]; fetch('/de').then(r => r.text()).then(done)")
    check("the German home has its title and og:locale", "Astrofotografie" in de and 'content="de_DE"' in de, de[:200])
    fill(d.find_element(By.ID, "seo-title"), "x" * 120); d.find_element(By.ID, "seo-title").send_keys("y")
    check("title: length limited to 120 characters", len(d.find_element(By.ID, "seo-title").get_attribute("value")) == 120)

    # ============ Import (back to the Settings section) ============
    go(d, "/admin/settings/import", "#imp-vis"); time.sleep(0.5)
    check("careful defaults: private everywhere", (Select(d.find_element(By.ID, "imp-vis")).first_selected_option.text, Select(d.find_element(By.ID, "imp-cvis")).first_selected_option.text) == ("Private", "Private"))
    Select(d.find_element(By.ID, "imp-license")).select_by_value("n,y"); Select(d.find_element(By.ID, "imp-vis")).select_by_value("unlisted")
    Select(d.find_element(By.ID, "imp-cvis")).select_by_value("public"); Select(d.find_element(By.ID, "imp-dl")).select_by_value("huge")
    d.find_element(By.XPATH, "//label[contains(., 'capture date')]").click(); time.sleep(0.3)
    shot(d, "s3-import")
    save(d)
    check("import settings saved", (setting(d, "import.license"), setting(d, "import.visibility"), setting(d, "import.collection_visibility"), setting(d, "import.max_download"), setting(d, "import.published_from_capture")) == ("n,y", "unlisted", "public", "huge", True))
    go(d, "/admin/library")
    file_events(d, ["defaut.jpg"], ["#369"], "dragenter,dragover", "[role=listbox]"); file_events(d, ["defaut.jpg"], ["#369"], "drop", "[role=listbox]")
    wait(d, lambda x: "imported" in x.find_element(By.CSS_SELECTOR, "section[aria-label='Uploads in progress']").text, 40); time.sleep(1.5)
    newest = api(d, "/photos?sort=-uploaded_at&per_page=1")["data"][0]
    check("a dropped file gets the default values of the settings", (newest["visibility"], newest["license"], newest["max_download"]) == ("unlisted", "n,y", "huge"), str((newest["visibility"], newest["license"], newest["max_download"])))
    d.find_element(By.CSS_SELECTOR, "button[aria-label='New collection']").click(); time.sleep(0.6); click_text(d, "button", "More properties"); time.sleep(0.3)
    check("collection creation offers the visibility of the setting", Select(d.find_element(By.ID, "col-vis")).first_selected_option.text == "Public")
    d.find_element(By.TAG_NAME, "body").send_keys(Keys.ESCAPE); time.sleep(0.4)

    # ============ Images ============
    go(d, "/admin/settings/images", "#img-jpeg"); time.sleep(0.8)
    size_before = d.find_element(By.CSS_SELECTOR, "[data-testid=image-cache-size]").text
    check("image cache size shown", "image" in size_before and not size_before.startswith("0 "), size_before)
    num = d.find_elements(By.CSS_SELECTOR, "input[type=number]")
    fill(num[0], "70"); fill(num[1], "75"); save(d)
    check("qualities saved", (setting(d, "image.jpeg_quality"), setting(d, "image.webp_quality")) == (70, 75), str((setting(d, "image.jpeg_quality"), setting(d, "image.webp_quality"))))
    num = d.find_elements(By.CSS_SELECTOR, "input[type=number]"); fill(num[0], "5"); save(d)
    check("out-of-range quality: server message", "between 10 and 100" in d.find_element(By.CSS_SELECTOR, "[role=alert]").text, d.find_element(By.TAG_NAME, "main").text[-160:])
    check("… and the previous value is kept", setting(d, "image.jpeg_quality") == 70)
    shot(d, "s4-images")
    click_text(d, "button", "Empty the image cache"); time.sleep(0.5)
    shot(d, "s4-purge-confirm")
    js_click(d, '//div[@role="dialog"]//button[normalize-space()="Empty the cache"]'); time.sleep(2.0)
    check("cache emptied: size at zero", d.find_element(By.CSS_SELECTOR, "[data-testid=image-cache-size]").text.startswith("0 "), d.find_element(By.CSS_SELECTOR, "[data-testid=image-cache-size]").text)
    check("… and images are regenerated on demand", d.execute_async_script("const done = arguments[arguments.length-1]; fetch('/api/photos?per_page=1').then(r => r.json()).then(j => fetch(j.data[0].urls.medium)).then(r => done(r.status))") == 200)

    # ============ API tokens ============
    nav(d, "API tokens"); wait(d, EC.presence_of_element_located((By.ID, "tok-name")))
    check("no token at first", "No tokens" in d.find_element(By.TAG_NAME, "main").text)
    check("creation impossible without a name", not d.find_element(By.XPATH, '//button[normalize-space()="Create"]').is_enabled())
    d.find_element(By.ID, "tok-name").send_keys("backup-e2e"); d.find_element(By.XPATH, '//button[normalize-space()="Create"]').click(); time.sleep(1.5)
    token = d.find_element(By.CSS_SELECTOR, "[data-testid=new-token]").text
    check("the token is shown once", token.startswith("pcat_") or len(token) > 20, token[:12])
    shot(d, "s5-token")
    js_click(d, '//div[@role="dialog"]//button[contains(., "I copied")]'); time.sleep(0.6)
    check("the token works (read)", api(d, "/me", headers={"Authorization": f"Bearer {token}"}).get("email") == "moi@exemple.fr")
    check("… but cannot write", api(d, "/albums", "POST", {"title": "x"}, headers={"Authorization": f"Bearer {token}"}).get("__status") == 403)
    check("the token is in the list, without its secret", "backup-e2e" in d.find_element(By.TAG_NAME, "main").text and token not in d.find_element(By.TAG_NAME, "main").text)
    click_text(d, "button", "Revoke"); time.sleep(0.5); js_click(d, '//div[@role="dialog"]//button[normalize-space()="Revoke"]'); time.sleep(1.4)
    check("token revoked: no more access", api(d, "/me", headers={"Authorization": f"Bearer {token}"}).get("__status") == 401)
    check("… and it disappears from the list", "No tokens" in d.find_element(By.TAG_NAME, "main").text)

    # ============ System ============
    nav(d, "System"); time.sleep(1.2)
    txt = d.find_element(By.TAG_NAME, "main").text
    check("version, connected database, content", "Connected" in txt and "photo" in txt and any(c.isdigit() for c in txt.split("Version")[1][:12]), txt[:200])
    shot(d, "s6-system")
    click_text(d, "button", "Empty the page cache"); time.sleep(0.8)
    check("page cache emptied (notification)", "Page cache emptied" in toast(d))

    r = report(d); check("no CSP violation", not r["csp"], str(r["csp"])); check("no JavaScript error", not r["err"], str(r["err"]))
finally:
    d.quit()
summary()
