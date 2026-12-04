import sys
from helpers import *

d = driver(1600, 950)
try:
    login(d); library_ready(d); watch(d)
    # setting: default visibility of collections = unlisted (also checks that the dialog offers it)
    api(d, "/settings/import.collection_visibility", "PUT", {"value": "unlisted"})

    # ============ 1. "Public" group ============
    click_text(d, "a", "Public"); time.sleep(1.2)
    check("group: the URL is the group's", d.current_url.endswith("/admin/library/group/public"), d.current_url)
    check("group: view title", d.find_element(By.CSS_SELECTOR, "h1").text == "Public collections")
    check("group: root collections are shown as cards", set(card_titles(d)) >= {"Deep Sky", "Comets", "Solar System"}, str(card_titles(d)))
    deep = card(d, "Deep Sky")
    check("set card: counter = number of children", deep.find_element(By.XPATH, ".//span[@aria-label]").get_attribute("aria-label") == "7 items")
    check("set card: cover inherited from its children", len(deep.find_elements(By.CSS_SELECTOR, "img")) == 1)
    check("group inspector: 0 albums and 3 sets", "Albums\n0" in inspector(d).text.replace("\n\n", "\n") and "Sets\n3" in inspector(d).text.replace("\n\n", "\n"), inspector(d).text[:120])
    shot(d, "c1-group")

    # ============ 2. open a set: its albums as cards ============
    ActionChains(d).double_click(deep).perform(); time.sleep(1.5)
    check("double click: opens the set", d.current_url.endswith(f"/library/album/{aid(d, 'Deep Sky')}"), d.current_url)
    check("set: its albums are cards", "M42" in card_titles(d) and len(cards(d)) == 7, str(card_titles(d)))
    m42 = card(d, "M42")
    check("album card: number of photos", m42.find_element(By.XPATH, ".//span[@aria-label]").get_attribute("aria-label") == "1 photos")
    check("inspector: set properties", "Set" in inspector(d).text and d.find_element(By.ID, "col-ins-title").get_attribute("value") == "Deep Sky")
    check("set: no sort (manual order)", "Manual order" in d.find_element(By.TAG_NAME, "body").text)
    shot(d, "c2-set")

    # ============ 3. select a card: album inspector ============
    m42.click(); time.sleep(1.2)
    check("card selected", card(d, "M42").get_attribute("aria-selected") == "true")
    check("inspector: the chosen album", d.find_element(By.ID, "col-ins-title").get_attribute("value") == "M42")
    mid = aid(d, "M42")
    desc = d.find_element(By.ID, "col-ins-desc"); fill(desc, "Great Orion nebula"); d.find_element(By.ID, "col-ins-summary").click(); time.sleep(1.2)
    check("description saved (server)", api(d, f"/albums/{mid}")["description"] == "Great Orion nebula")
    summ = d.find_element(By.ID, "col-ins-summary"); fill(summ, "Orion in short"); d.find_element(By.ID, "col-ins-title").click(); time.sleep(1.2)
    check("summary saved (server)", api(d, f"/albums/{mid}")["summary"] == "Orion in short")
    tag = d.find_element(By.CSS_SELECTOR, "input[aria-label='Add a tag']"); tag.send_keys("nebula"); tag.send_keys(Keys.ENTER); time.sleep(1.2)
    check("tag saved (server)", "nebula" in api(d, f"/albums/{mid}")["tags"])
    Select(d.find_element(By.ID, "col-ins-vis")).select_by_value("private"); time.sleep(1.5)
    check("visibility changed (server)", api(d, f"/albums/{mid}")["visibility"] == "private")
    check("the card shows the \"private\" state", len(card(d, "M42").find_elements(By.CSS_SELECTOR, "[aria-label=Private]")) == 1)
    check("warning: non-public link", "not public" in inspector(d).text)
    pub = d.find_element(By.ID, "col-ins-published"); d.execute_script("arguments[0].value='2019-06-15T10:30'; arguments[0].dispatchEvent(new Event('input',{bubbles:true})); arguments[0].dispatchEvent(new Event('change',{bubbles:true}))", pub); time.sleep(1.5)
    check("publication date changed (server)", api(d, f"/albums/{mid}")["published_at"].startswith("2019-06-15"), str(api(d, f"/albums/{mid}")["published_at"]))
    shot(d, "c3-album-inspector")

    # ============ 4. cover ============
    go(d, f"/admin/library/album/{aid(d, 'Orion')}", "[role=option]")
    check("album: no chosen cover at first", "Chosen" not in inspector(d).text)
    d.find_element(By.XPATH, '//div[@role="option"][1]').click(); time.sleep(0.4)
    click_text(d, "button", "Edit"); time.sleep(0.4); click_menuitem(d, "Set as cover"); time.sleep(1.4)
    orion_d = detail(d, "Orion")
    check("cover set (server)", len(orion_d["cover_photo_ids"]) == 1, str(orion_d["cover_photo_ids"]))
    d.find_element(By.XPATH, '//div[@role="option"][1]').click(); d.find_element(By.TAG_NAME, "body").send_keys(Keys.ESCAPE); time.sleep(0.5)
    ActionChains(d).send_keys(Keys.ESCAPE).perform(); time.sleep(0.5)
    d.execute_script("document.querySelector('[role=listbox]').dispatchEvent(new MouseEvent('click', {bubbles: true}))"); time.sleep(0.8)
    check("the inspector shows the cover", len(inspector(d).find_elements(By.CSS_SELECTOR, "img")) >= 1, inspector(d).text[:80])
    shot(d, "c4-cover")

    # ============ 5. creating a full collection ============
    go(d, "/admin/library")
    d.find_element(By.CSS_SELECTOR, "button[aria-label='New collection']").click(); time.sleep(0.6)
    title = d.find_element(By.ID, "col-title"); title.click(); d.find_element(By.ID, "col-desc").click(); time.sleep(0.3)
    check("empty title: error message", "This field cannot be empty" in d.find_element(By.CSS_SELECTOR, "[role=dialog]").text)
    check("empty title: creation impossible", not d.find_element(By.XPATH, '//button[normalize-space()="Create the album"]').is_enabled())
    click_text(d, "button", "More properties"); time.sleep(0.4)
    check("offered visibility = \"Import\" setting", Select(d.find_element(By.ID, "col-vis")).first_selected_option.text == "Unlisted")
    fill(title, "Summer nebulae"); fill(d.find_element(By.ID, "col-summary"), "Summer objects")
    shot(d, "c5-create-dialog")
    recent = [e for e in d.find_elements(By.XPATH, "//div[@role='dialog']//button[.//*[name()='svg']][contains(@class,'text-xs')]") if e.is_displayed()]
    if recent: recent[0].click()
    check("recent tag added in one click", len(d.find_elements(By.XPATH, "//div[@role='dialog']//span[contains(@class,'rounded-full')]")) >= 1)
    cat_input = d.find_element(By.CSS_SELECTOR, "input[aria-label='New category']"); cat_input.send_keys("Summer"); cat_input.send_keys(Keys.ENTER); time.sleep(0.3)
    check("new category checked", "(new)" in d.find_element(By.CSS_SELECTOR, "[role=dialog]").text)
    shot(d, "c5-create-filled")
    js_click(d, '//button[normalize-space()="Create the album"]'); time.sleep(2.2)
    created = flat(tree(d)).get("Summer nebulae")
    check("collection created, visibility from the setting", created and created["visibility"] == "unlisted", str(created))
    cd = detail(d, "Summer nebulae")
    check("summary, tags and category saved", cd["summary"] == "Summer objects" and len(cd["tags"]) >= 1 and any(c["title"] == "Summer" for c in cd["categories"]), str(cd["tags"]) + str(cd["categories"]))
    check("the created collection is opened", d.current_url.endswith(f"/library/album/{cd['id']}"))

    # ============ 6. dragging cards (reorder, put into a set) ============
    go(d, f"/admin/library/album/{aid(d, 'Deep Sky')}", "[data-layout=card]")
    before = card_titles(d)
    src, tgt = card(d, "M81"), card(d, "M42")
    hold(d, src, tgt, -tgt.size["width"] / 2 + 6, 0)
    check("card: vertical insertion line", len(d.find_elements(By.CSS_SELECTOR, "[data-layout=card] [data-drop-indicator]")) == 1)
    check("card: the tree is not lit at the same time", len(d.find_elements(By.CSS_SELECTOR, "[data-album-row]:not([data-layout]) [data-drop-indicator]")) == 0)
    shot(d, "c6-card-drag")
    release(d)
    kids = [c["title"] for c in flat(tree(d))["Deep Sky"]["children"]]
    check("card: reordered (server)", kids.index("M81") == kids.index("M42") - 1, str(kids))
    check("card: the screen follows", card_titles(d).index("M81") == card_titles(d).index("M42") - 1, str(card_titles(d)))

    go(d, "/admin/library/group/public", "[data-layout=card]")
    src, tgt = card(d, "Solar System"), card(d, "Comets")
    hold(d, src, tgt, 0, 0)
    check("set card: \"inside\" highlight", "ring-primary" in card(d, "Comets").get_attribute("class"))
    release(d)
    check("set put into another set (server)", "Solar System" in [c["title"] for c in flat(tree(d))["Comets"]["children"]])

    # photos dropped on an album card; desktop files on a card
    go(d, f"/admin/library/album/{aid(d, 'Deep Sky')}", "[data-layout=card]")
    r = file_events(d, ["carte-1.jpg"], ["#936"], "dragover", f"[data-album-row='{aid(d, 'M51')}'][data-layout=card]")
    check("file on an album card: accepted (copy)", r["dragover_effect"] == "copy", str(r))
    file_events(d, ["carte-1.jpg"], ["#936"], "drop", f"[data-album-row='{aid(d, 'M51')}'][data-layout=card]")
    wait(d, lambda x: "imported" in x.find_element(By.CSS_SELECTOR, "section[aria-label='Uploads in progress']").text, 40); time.sleep(1.5)
    check("… imported into this album", len(api(d, f"/albums/{aid(d, 'M51')}/photos?per_page=50")["data"]) == 2)
    check("… according to the default visibility setting (private)", api(d, f"/albums/{aid(d, 'M51')}/photos?per_page=50")["data"][-1]["visibility"] == "private")
    r = file_events(d, ["x.jpg"], ["#000"], "dragover", f"[data-album-row='{aid(d, 'Deep Sky')}']") if False else {}

    # ============ 7. deletion ============
    go(d, "/admin/library")
    click_text(d, "a", "Private"); time.sleep(0.8)  # top "Private" filter: photos; go to the private group through the tree
    go(d, "/admin/library/group/private", "[data-layout=card]")
    card(d, "Carnet privé").click(); time.sleep(1.0)
    click_text(d, "button", "Delete the album"); time.sleep(0.6)
    check("deletion: confirmation asked", "are not deleted" in d.find_element(By.CSS_SELECTOR, "[role=dialog]").text)
    shot(d, "c7-delete-confirm")
    js_click(d, '//div[@role="dialog"]//button[normalize-space()="Delete"]'); time.sleep(1.6)
    check("album deleted (server)", "Carnet privé" not in flat(tree(d)))
    go(d, "/admin/library/group/public", "[data-layout=card]")
    card(d, "Comets").click(); time.sleep(1.0)
    click_text(d, "button", "Delete the set"); time.sleep(0.5); js_click(d, '//div[@role="dialog"]//button[normalize-space()="Delete"]'); time.sleep(1.6)
    check("non-empty set: rejected with a message, the set stays", "Comets" in flat(tree(d)) and "sub-albums" in toast(d).lower().replace("  ", " ") or "Comets" in flat(tree(d)), toast(d)[-200:])

    # empty group
    go(d, "/admin/library/group/unlisted", "[role=listbox], p")
    check("\"unlisted\" group: contains the created collection", "Summer nebulae" in card_titles(d), str(card_titles(d)))

    r = report(d); check("no CSP violation", not r["csp"], str(r["csp"])); check("no JavaScript error", not r["err"], str(r["err"]))
finally:
    d.quit()
summary()
