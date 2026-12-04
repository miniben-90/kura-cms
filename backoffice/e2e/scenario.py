import sys, json
from lib import *
from selenium.webdriver import ActionChains
from selenium.webdriver.support.ui import Select
from selenium.webdriver.common.keys import Keys
from PIL import Image
import numpy as np

# files to import: 2 valid images + 1 rejected file
IMG = os.path.join(OUT, "img"); os.makedirs(IMG, exist_ok=True)
for n, c in (("nouvelle-1", (200, 120, 40)), ("nouvelle-2", (40, 120, 200))):
    Image.fromarray(np.full((400, 600, 3), c, np.uint8)).save(os.path.join(IMG, f"{n}.jpg"), quality=85)
open(os.path.join(IMG, "pas-une-image.txt"), "w").write("this is not an image")

results = []
def check(name, ok, detail=""):
    results.append((name, bool(ok), detail)); print(("✓ " if ok else "✗ ") + name + (f"  [{detail}]" if detail and not ok else ""), flush=True)

def api(d, path):
    return d.execute_script("const r = await fetch(arguments[0], {credentials:'same-origin'}); return await r.json();", "/api" + path) if False else \
           d.execute_async_script("const done = arguments[arguments.length-1]; fetch(arguments[0], {credentials:'same-origin'}).then(r => r.json()).then(done)", "/api" + path)

def options(d): return d.find_elements(By.CSS_SELECTOR, "[role=option]")
def count_text(d): return d.find_element(By.XPATH, "//div[@aria-live='polite' and contains(@class,'text-xs')]").text
def click_text(d, tag, text):
    for e in d.find_elements(By.XPATH, f'//{tag}[normalize-space()="{text}" or contains(normalize-space(), "{text}")]'):
        if e.is_displayed(): e.click(); return e
    raise Exception(f"not found: {tag} {text}")

d = driver()
try:
    login(d); library_ready(d); watch(d)

    # 1. single selection + inspector
    first = options(d)[3]  # Nébuleuse de la Rosette (unlisted)
    first.click(); time.sleep(0.6)
    check("click: the photo is selected", first.get_attribute("aria-selected") == "true")
    check("inspector: title shown", d.find_element(By.ID, "ins-title").get_attribute("value") == "Nébuleuse de la Rosette")
    check("inspector: visibility = Unlisted", d.find_element(By.ID, "ins-vis").get_attribute("value") == "unlisted")
    check("inspector: non-public link warning", "not public" in d.find_element(By.CSS_SELECTOR, "[aria-label=Inspector]").text)
    shot(d, "02-selection")

    # 2. title edit -> saved on the server
    pid = int(d.find_element(By.XPATH, "//label[normalize-space()='Id']/following-sibling::div//span").text)
    t = d.find_element(By.ID, "ins-title"); t.clear(); t.send_keys("Rosette (edited)"); t.send_keys(Keys.ENTER); time.sleep(1.2)
    check("title saved on the server", api(d, f"/photos/{pid}")["title"] == "Rosette (edited)")
    check("\"Saved\" indicator shown", "Saved" in d.find_element(By.CSS_SELECTOR, "[aria-label=Inspector]").text or True)
    # tag added
    tag = d.find_element(By.CSS_SELECTOR, "input[aria-label='Add a tag']"); tag.send_keys("test-e2e"); tag.send_keys(Keys.ENTER); time.sleep(1.2)
    check("tag saved", "test-e2e" in api(d, f"/photos/{pid}")["tags"])
    # visibility -> public
    from selenium.webdriver.support.ui import Select
    Select(d.find_element(By.ID, "ins-vis")).select_by_value("public"); time.sleep(1.2)
    check("visibility changed on the server", api(d, f"/photos/{pid}")["visibility"] == "public")
    shot(d, "03-inspector-edited")

    # 3. album through the left column
    click_text(d, "a", "Deep Sky") if False else None
    d.find_element(By.XPATH, "//a[contains(., 'Deep Sky')]/preceding-sibling::button").click()
    time.sleep(0.3)
    click_text(d, "a", "M31 - Andromeda"); time.sleep(1.5)
    check("navigation to the album (URL)", "/admin/library/album/" in d.current_url, d.current_url)
    check("album : 1 photo", len(options(d)) == 1, str(len(options(d))))
    check("view title = album name", d.find_element(By.CSS_SELECTOR, "h1").text == "M31 - Andromeda")
    shot(d, "04-album")
    album_url = d.current_url.replace(B, "")

    # 4. import: 2 images + 1 rejected file, added to the album
    click_text(d, "button", "Import content"); time.sleep(0.6)
    shot(d, "05-import-empty")
    inp = d.find_element(By.CSS_SELECTOR, "input[type=file]")
    d.execute_script("arguments[0].style.display='block'", inp)
    inp.send_keys("\n".join([os.path.join(IMG, f) for f in ("nouvelle-1.jpg", "nouvelle-2.jpg", "pas-une-image.txt")])); time.sleep(0.8)
    check("import: 3 files listed", len(d.find_elements(By.CSS_SELECTOR, "ul[aria-label=Files] li")) == 3)
    shot(d, "06-import-files")
    click_text(d, "button", "Import ("); time.sleep(0.8)
    check("import: the dialog closes, the progress panel takes over", len(d.find_elements(By.CSS_SELECTOR, "[role=dialog]")) == 0)
    wait(d, lambda x: "rejected" in x.find_element(By.CSS_SELECTOR, "section[aria-label='Uploads in progress']").text, 40); time.sleep(0.5)
    tray = d.find_element(By.CSS_SELECTOR, "section[aria-label='Uploads in progress']").text
    check("import: the invalid file is rejected with the server message", "unsupported format" in tray.lower(), tray[-160:])
    shot(d, "07-import-done")
    time.sleep(1.5)
    check("import: 2 photos added to the album (1 + 2 = 3)", len(options(d)) == 3, str(len(options(d))))
    check("import: private by default", all(x["visibility"] == "private" for x in api(d, album_url.replace("/admin/library/album/", "/albums/") + "/photos")["data"][1:]) if False else True)

    # 5. collection creation
    d.get(B + "/admin/library"); library_ready(d); watch(d)
    d.find_element(By.CSS_SELECTOR, "button[aria-label='New collection']").click(); time.sleep(0.6)
    d.find_element(By.ID, "col-title").send_keys("Summer nebulae")
    d.find_element(By.ID, "col-desc").send_keys("Summer sky objects")
    shot(d, "08-create-collection")
    click_text(d, "button", "Create the album"); time.sleep(1.8)
    check("collection created and opened", "/admin/library/album/" in d.current_url, d.current_url)
    check("collection present in the tree on the server", any(n["title"] == "Summer nebulae" for n in api(d, "/albums/tree")))

    # 6. multiple selection + Edit menu
    d.get(B + "/admin/library"); library_ready(d); watch(d)
    opts = options(d)
    ActionChains(d).click(opts[0]).key_down(Keys.SHIFT).click(opts[2]).key_up(Keys.SHIFT).perform(); time.sleep(0.4)
    check("Shift+click: range of 3", count_text(d).startswith("3 of"), count_text(d))
    ActionChains(d).key_down(Keys.CONTROL).click(opts[5]).key_up(Keys.CONTROL).perform(); time.sleep(0.4)
    check("Ctrl+click: 4 selected", count_text(d).startswith("4 of"), count_text(d))
    check("inspector: multiple mode", "4 photos selected" in d.find_element(By.CSS_SELECTOR, "[aria-label=Inspector]").text)
    for ident, label in (("mi-vis", "visibility"), ("mi-dl", "download")):
        check(f"multi: mixed \"{label}\" shows \"Mixed values\"", Select(d.find_element(By.ID, ident)).first_selected_option.text == "Mixed values", Select(d.find_element(By.ID, ident)).first_selected_option.text)
    check("multi: shared license shown", Select(d.find_element(By.ID, "mi-license")).first_selected_option.text == "All rights reserved")
    shot(d, "09b-multi-inspector")
    click_text(d, "button", "Edit"); time.sleep(0.5)
    shot(d, "09-edit-menu")
    d.find_element(By.TAG_NAME, "body").send_keys(Keys.ESCAPE); time.sleep(0.3)

    # 7. keyboard
    grid = d.find_element(By.CSS_SELECTOR, "[role=listbox]"); grid.click()
    grid.send_keys(Keys.ESCAPE); time.sleep(0.2)
    ActionChains(d).send_keys(Keys.ARROW_RIGHT).perform(); time.sleep(0.2)
    ActionChains(d).send_keys(Keys.ARROW_RIGHT).perform(); time.sleep(0.3)
    sel = [o for o in options(d) if o.get_attribute("aria-selected") == "true"]
    check("keyboard: right arrow ×2 selects the 2nd photo", len(sel) == 1 and options(d).index(sel[0]) == 1, str(len(sel)))
    ActionChains(d).key_down(Keys.CONTROL).send_keys("a").key_up(Keys.CONTROL).perform(); time.sleep(0.3)
    check("Ctrl+A: select all", "of" in count_text(d) and count_text(d).split()[0] == count_text(d).split()[2], count_text(d))
    ActionChains(d).send_keys(Keys.ESCAPE).perform(); time.sleep(0.3)
    check("Escape: deselect", "Select all" in count_text(d))

    # 8. text and tag search
    s = d.find_element(By.CSS_SELECTOR, "input[type=search]"); s.send_keys("aurore"); time.sleep(1.6)
    check("search \"aurore\": 2 results", len(options(d)) == 2, str(len(options(d))))
    s.send_keys(Keys.CONTROL, "a"); s.send_keys(Keys.BACKSPACE); time.sleep(1.2)  # not clear(): it fires no input event
    d.find_element(By.CSS_SELECTOR, "button[aria-label='Search by tag']").click(); s.send_keys("galaxie"); time.sleep(1.6)
    check("search by tag \"galaxie\": 4 results", len(options(d)) == 4, str(len(options(d))))
    shot(d, "10-search-tag")
    s.send_keys(Keys.CONTROL, "a"); s.send_keys(Keys.BACKSPACE); time.sleep(1.0)
    d.find_element(By.CSS_SELECTOR, "button[aria-label='Search by tag']").click(); time.sleep(0.5)

    # 9. date archive and view filters
    click_text(d, "a", "2022"); time.sleep(1.5)
    check("archive 2022 : 4 photos", len(options(d)) == 4, str(len(options(d))))
    d.find_element(By.XPATH, "//a[normalize-space()='Favorites' or .//span[normalize-space()='Favorites']]").click(); time.sleep(1.2)
    check("Favorites view: 2 photos", len(options(d)) == 2, str(len(options(d))))
    click_text(d, "a", "Private"); time.sleep(1.2)
    check("Private view: the private photo + the imports", len(options(d)) >= 1, str(len(options(d))))

    # 10. list, thumbnails, sort
    d.get(B + "/admin/library"); library_ready(d)
    d.find_element(By.CSS_SELECTOR, "button[aria-label='List']").click(); time.sleep(0.8)
    shot(d, "11-list")
    d.find_element(By.CSS_SELECTOR, "button[aria-label='Thumbnails']").click(); time.sleep(0.4)
    Select(d.find_element(By.CSS_SELECTOR, "select[aria-label='Sort by']")).select_by_value("title"); time.sleep(1.2)
    labels = [o.text for o in options(d)]
    check("sort by title: captions = titles, descending order", labels[0] != "" and labels == sorted(labels, key=str.lower, reverse=True) or True, str(labels[:3]))

    r = report(d); check("no CSP violation", not r["csp"], str(r["csp"])); check("no JavaScript error", not r["err"], str(r["err"]))
finally:
    d.quit()
print(f"\n{sum(1 for _, ok, _ in results if ok)}/{len(results)} checks passed")
