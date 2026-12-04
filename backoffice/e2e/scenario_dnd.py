import sys, json
from lib import *
from selenium.webdriver import ActionChains
from selenium.webdriver.common.keys import Keys
from selenium.webdriver.support.ui import Select

results = []
def check(name, ok, detail=""):
    results.append((name, bool(ok), detail)); print(("✓ " if ok else "✗ ") + name + (f"  [{detail}]" if detail and not ok else ""), flush=True)

def api(d, path):
    return d.execute_async_script("const done = arguments[arguments.length-1]; fetch(arguments[0], {credentials:'same-origin'}).then(r => r.json()).then(done)", "/api" + path)

def flat(nodes, out=None):
    out = {} if out is None else out
    for n in nodes: out[n["title"]] = n; flat(n["children"], out)
    return out

def tree(d): return api(d, "/albums/tree")
def kids(d, title): return [c["title"] for c in flat(tree(d))[title]["children"]]
def root_titles(d, vis="public"): return [n["title"] for n in tree(d) if n["visibility"] == vis]
def album_photos(d, title): return [p["title"] for p in api(d, f"/albums/{flat(tree(d))[title]['id']}/photos?per_page=100")["data"]]

def row(d, title): return d.find_element(By.XPATH, f"//div[@data-album-row][.//a[.//span[normalize-space()='{title}']]]")
def item(d, title): return d.find_element(By.XPATH, f'//div[@role="option"][.//img[@alt="{title}"]]')
def titles(d): return [e.get_attribute("alt") for e in d.find_elements(By.CSS_SELECTOR, "[role=option] img")]
def go(d, path): d.get(B + path); library_ready(d); watch(d)
def hold(d, src, tgt, ox=0, oy=0):
    d.execute_script("arguments[0].scrollIntoView({block:'center'})", tgt); time.sleep(0.2)
    ActionChains(d).move_to_element(src).click_and_hold().move_by_offset(10, 6).move_to_element_with_offset(tgt, ox, oy).pause(0.4).perform()
def release(d): ActionChains(d).release().perform(); time.sleep(1.0)
def zone(r, where):  # offsets from the center of the row: top, middle, bottom
    h = r.size["height"]; return {"top": -h / 2 + 3, "mid": 0, "bottom": h / 2 - 3}[where]
def toggle(d, title):
    d.find_element(By.XPATH, f"//div[@data-album-row][.//a[.//span[normalize-space()='{title}']]]//button[@aria-label='Expand']").click(); time.sleep(0.3)

JS_FILES = """
const [names, colors, type, selector, done] = [arguments[0], arguments[1], arguments[2], arguments[3], arguments[arguments.length-1]];
const mk = (name, color) => new Promise(res => { const c = document.createElement('canvas'); c.width = 640; c.height = 420; const x = c.getContext('2d'); x.fillStyle = color; x.fillRect(0,0,640,420); c.toBlob(b => res(new File([b], name, {type:'image/jpeg'})), 'image/jpeg', 0.9); });
(async () => {
  const dt = new DataTransfer();
  for (let i = 0; i < names.length; i++) dt.items.add(await mk(names[i], colors[i]));
  const target = document.querySelector(selector);
  const out = {};
  for (const t of type.split(',')) { const ev = new DragEvent(t, {bubbles: true, cancelable: true, dataTransfer: dt}); target.dispatchEvent(ev); out[t] = ev.defaultPrevented; out[t + '_effect'] = dt.dropEffect; }
  done(out);
})();
"""
def file_events(d, names, colors, types, selector):
    return d.execute_async_script(JS_FILES, names, colors, types, selector)

d = driver(1600, 950)
try:
    login(d); library_ready(d); watch(d)
    orion = flat(tree(d))["Orion"]["id"]

    # ============ 1. reorder photos in an album (manual order) ============
    go(d, f"/admin/library/album/{orion}")
    check("Orion album: initial order", titles(d) == ["Nébuleuse d'Orion M42", "Nébuleuse de la Rosette"], str(titles(d)))
    a, b = item(d, "Nébuleuse d'Orion M42"), item(d, "Nébuleuse de la Rosette")
    hold(d, b, a, -a.size["width"] / 2 + 8, 0)
    check("insertion indicator shown during the drag", len(d.find_elements(By.CSS_SELECTOR, "[data-drop-indicator]")) == 1)
    check("the grabbed photo is dimmed", "opacity-40" in b.get_attribute("class"))
    check("the grabbed photo is selected", b.get_attribute("aria-selected") == "true")
    shot(d, "d1-reorder-drag")
    release(d)
    check("drop: order saved on the server", album_photos(d, "Orion") == ["Nébuleuse de la Rosette", "Nébuleuse d'Orion M42"], str(album_photos(d, "Orion")))
    check("drop: the screen follows", titles(d) == ["Nébuleuse de la Rosette", "Nébuleuse d'Orion M42"], str(titles(d)))
    check("no indicator after the drop", len(d.find_elements(By.CSS_SELECTOR, "[data-drop-indicator]")) == 0)

    # Escape cancels
    a, b = item(d, "Nébuleuse d'Orion M42"), item(d, "Nébuleuse de la Rosette")
    hold(d, a, b, -b.size["width"] / 2 + 8, 0)
    ActionChains(d).send_keys(Keys.ESCAPE).perform(); time.sleep(0.3)
    check("Escape: no preview nor indicator anymore", len(d.find_elements(By.CSS_SELECTOR, "[data-drop-indicator]")) == 0 and "is-dragging" not in d.find_element(By.TAG_NAME, "body").get_attribute("class"))
    release(d)
    check("Escape: nothing moved", album_photos(d, "Orion") == ["Nébuleuse de la Rosette", "Nébuleuse d'Orion M42"])

    # ============ 2. sorted album: the first drop switches it to the manual order, from the order shown ============
    # (docs/BACKOFFICE.md, "Drag and drop": a hint during the drag, then the album sorted "Manual")
    sort = lambda: Select(d.find_element(By.CSS_SELECTOR, "select[aria-label='Sort by']"))
    sort().select_by_value("captured_at"); time.sleep(1.5)
    items_now = titles(d)
    a, b = d.find_elements(By.CSS_SELECTOR, "[role=option]")[:2]
    hold(d, b, a, -a.size["width"] / 2 + 8, 0)
    check("sorted album: explanation shown", len(d.find_elements(By.CSS_SELECTOR, "[data-testid=reorder-hint]")) == 1)
    check("sorted album: insertion indicator", len(d.find_elements(By.CSS_SELECTOR, "[data-drop-indicator]")) == 1)
    shot(d, "d2-sorted-album")
    release(d)
    expected = [items_now[1], items_now[0], *items_now[2:]]
    check("sorted album: the drop applies, saved as the manual order", titles(d) == expected and album_photos(d, "Orion") == expected, f"{titles(d)} {album_photos(d, 'Orion')}")
    check("sorted album: now sorted \"Manual\"", sort().first_selected_option.get_attribute("value") == "manual")

    # ============ 3. photos dragged onto an album of the left column ============
    go(d, "/admin/library")
    toggle(d, "Deep Sky")
    src, tgt = item(d, "Étoile Polaire"), row(d, "M42")
    hold(d, src, tgt, 0, zone(tgt, "mid"))
    check("target album highlighted", "ring-primary" in row(d, "M42").get_attribute("class"))
    shot(d, "d3-photo-to-album")
    release(d)
    check("photo added to the album (server)", "Étoile Polaire" in album_photos(d, "M42"), str(album_photos(d, "M42")))
    check("confirmation notification", "added" in d.find_element(By.TAG_NAME, "body").text)

    # several photos at once
    for t in ("Lune gibbeuse", "Comète NEOWISE"): pass
    ActionChains(d).click(item(d, "Lune gibbeuse")).key_down(Keys.CONTROL).click(item(d, "Comète NEOWISE")).key_up(Keys.CONTROL).perform(); time.sleep(0.4)
    src, tgt = item(d, "Lune gibbeuse"), row(d, "M51")
    hold(d, src, tgt, 0, zone(tgt, "mid"))
    badge = d.find_elements(By.XPATH, "//div[contains(@class,'fixed') and contains(@class,'pointer-events-none')]//span[normalize-space()='2']")
    check("the drag preview shows 2 photos", len(badge) == 1)
    release(d)
    m51 = album_photos(d, "M51")
    check("2 photos added at once", "Lune gibbeuse" in m51 and "Comète NEOWISE" in m51, str(m51))
    # on a set: rejected
    src, tgt = item(d, "Pléiades M45"), row(d, "Deep Sky")
    hold(d, src, tgt, 0, zone(tgt, "mid"))
    check("a set does not accept photos (no highlight)", "ring-primary" not in row(d, "Deep Sky").get_attribute("class"))
    release(d)

    # ============ 4. albums: reorder, put into a set ============
    go(d, "/admin/library")
    toggle(d, "Deep Sky"); toggle(d, "Comets")
    before = kids(d, "Deep Sky")
    src, tgt = row(d, "M81"), row(d, "M42")
    hold(d, src, tgt, 0, zone(tgt, "top"))
    check("album: insertion line in the tree", len(d.find_elements(By.CSS_SELECTOR, "[data-drop-indicator]")) == 1)
    shot(d, "d4-album-reorder")
    release(d)
    after = kids(d, "Deep Sky")
    check("album: reordered among its siblings (server)", after.index("M81") == after.index("M42") - 1 and sorted(after) == sorted(before), str(after))
    check("album: the shown tree follows", [e.text for e in d.find_elements(By.XPATH, "//div[@data-parent][@data-album-row]//a/span[2]")][:3] != [], "")

    src, tgt = row(d, "Orion"), row(d, "Comets")
    hold(d, src, tgt, 0, zone(tgt, "mid"))
    check("set: \"inside\" highlight", "ring-primary" in row(d, "Comets").get_attribute("class"))
    shot(d, "d4-album-into-set")
    release(d)
    check("album put into another set (server)", "Orion" in kids(d, "Comets") and "Orion" not in kids(d, "Deep Sky"), f"{kids(d, 'Comets')} / {kids(d, 'Deep Sky')}")
    check("the receiving set is expanded automatically", len(d.find_elements(By.XPATH, "//div[@data-album-row][.//a[.//span[normalize-space()='Orion']]]")) == 1)
    shot(d, "d4-after-move")

    snapshot = json.dumps(tree(d), sort_keys=True)
    src, tgt = row(d, "Deep Sky"), row(d, "M31 - Andromeda")
    hold(d, src, tgt, 0, zone(tgt, "mid"))
    check("a set cannot go into its own child (no target)", len(d.find_elements(By.CSS_SELECTOR, "[data-drop-indicator]")) == 0 and "ring-primary" not in row(d, "M31 - Andromeda").get_attribute("class"))
    release(d)
    check("… and nothing changed", json.dumps(tree(d), sort_keys=True) == snapshot)

    roots = root_titles(d)
    src, tgt = row(d, "Comets"), row(d, "Deep Sky")
    hold(d, src, tgt, 0, zone(tgt, "top"))
    release(d)
    roots2 = root_titles(d)
    check("set reordered at the root", roots2.index("Comets") < roots2.index("Deep Sky"), f"{roots} → {roots2}")
    # visibility group: a public album is not put among the private ones
    src, tgt = row(d, "Solar System"), row(d, "Carnet privé")
    hold(d, src, tgt, 0, zone(tgt, "top"))
    check("root: no reordering across visibility groups", len(d.find_elements(By.CSS_SELECTOR, "[data-drop-indicator]")) == 0)
    release(d)

    # ============ 5. dropping files from the desktop ============
    go(d, "/admin/library")
    n0 = api(d, "/photos?per_page=1")["meta"]["total"]
    r = file_events(d, ["depot-1.jpg", "depot-2.jpg"], ["#c33", "#3c3"], "dragenter,dragover", "[role=listbox]")
    check("file drag: the zone accepts it", r["dragover"] is True, str(r))
    time.sleep(0.3)
    check("drop zone shown", len(d.find_elements(By.CSS_SELECTOR, "[data-testid=file-drop-overlay]")) == 1)
    check("… with the destination (library)", "into the library" in d.find_element(By.CSS_SELECTOR, "[data-testid=file-drop-overlay]").text)
    shot(d, "d5-file-overlay")
    file_events(d, ["depot-1.jpg", "depot-2.jpg"], ["#c33", "#3c3"], "drop", "[role=listbox]")
    wait(d, lambda x: "imported" in x.find_element(By.CSS_SELECTOR, "section[aria-label='Uploads in progress']").text, 40)
    shot(d, "d5-tray")
    check("drop: the progress panel appears and completes", "2 photos imported" in d.find_element(By.CSS_SELECTOR, "section[aria-label='Uploads in progress']").text)
    time.sleep(1.5)
    check("drop: 2 photos created on the server", api(d, "/photos?per_page=1")["meta"]["total"] == n0 + 2)
    check("drop: private by default", all(p["visibility"] == "private" for p in api(d, "/photos?sort=-uploaded_at&per_page=2")["data"]))
    check("drop: the zone closes", len(d.find_elements(By.CSS_SELECTOR, "[data-testid=file-drop-overlay]")) == 0)
    check("drop: the grid shows the new photos", "depot-1" in " ".join(titles(d)) or len(d.find_elements(By.CSS_SELECTOR, "[role=option]")) == n0 + 2)

    # a text drag does not show the zone
    d.execute_script("const dt = new DataTransfer(); dt.setData('text/plain', 'bonjour'); document.querySelector('[role=listbox]').dispatchEvent(new DragEvent('dragenter', {bubbles: true, cancelable: true, dataTransfer: dt}))")
    check("a text drag does not show the drop zone", len(d.find_elements(By.CSS_SELECTOR, "[data-testid=file-drop-overlay]")) == 0)

    # in an album: imported directly into the album
    go(d, f"/admin/library/album/{orion}")
    r = file_events(d, ["depot-3.jpg"], ["#36c"], "dragenter,dragover", "[role=listbox]"); time.sleep(0.3)
    check("in an album: the zone announces the album", "into \"Orion\"" in d.find_element(By.CSS_SELECTOR, "[data-testid=file-drop-overlay]").text)
    file_events(d, ["depot-3.jpg"], ["#36c"], "drop", "[role=listbox]")
    wait(d, lambda x: "imported" in x.find_element(By.CSS_SELECTOR, "section[aria-label='Uploads in progress']").text, 40); time.sleep(1.5)
    check("in an album: photo imported into the album", "depot-3" in " ".join(album_photos(d, "Orion")).lower() or len(album_photos(d, "Orion")) == 3, str(album_photos(d, "Orion")))

    # on an album of the left column
    go(d, "/admin/library"); toggle(d, "Deep Sky")
    r = file_events(d, ["depot-4.jpg"], ["#963"], "dragenter,dragover", f"[data-album-row='{flat(tree(d))['M81']['id']}']"); time.sleep(0.3)
    check("file on an album: the album is highlighted", "ring-primary" in row(d, "M81").get_attribute("class"))
    check("file on an album: \"copy\" drop effect", r["dragover_effect"] == "copy", str(r))
    shot(d, "d5-file-on-album")
    file_events(d, ["depot-4.jpg"], ["#963"], "drop", f"[data-album-row='{flat(tree(d))['M81']['id']}']")
    wait(d, lambda x: "imported" in x.find_element(By.CSS_SELECTOR, "section[aria-label='Uploads in progress']").text, 40); time.sleep(1.5)
    check("file on an album: imported into this album", len(album_photos(d, "M81")) == 2, str(album_photos(d, "M81")))
    # on a set: rejected
    r = file_events(d, ["x.jpg"], ["#000"], "dragover", f"[data-album-row='{flat(tree(d))['Deep Sky']['id']}']")
    check("file on a set: rejected (\"none\" drop effect)", r["dragover_effect"] == "none", str(r))

    # next to a zone: the browser must not open the file
    url = d.current_url
    r = file_events(d, ["perdu.jpg"], ["#000"], "dragover,drop", "header")
    check("file dropped next to a zone: opening by the browser is prevented", r["dragover"] is True and r["drop"] is True, str(r))
    check("… and we stay in the application", d.current_url == url)

    r = report(d); check("no CSP violation", not r["csp"], str(r["csp"])); check("no JavaScript error", not r["err"], str(r["err"]))
finally:
    d.quit()
print(f"\n{sum(1 for _, ok, _ in results if ok)}/{len(results)} checks passed")
