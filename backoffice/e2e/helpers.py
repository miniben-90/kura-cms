import sys, json, time
from lib import *
from selenium.webdriver import ActionChains
from selenium.webdriver.common.keys import Keys
from selenium.webdriver.support.ui import Select

results = []
def check(name, ok, detail=""):
    results.append((name, bool(ok), detail)); print(("✓ " if ok else "✗ ") + name + (f"  [{detail}]" if detail and not ok else ""), flush=True)
def summary(): print(f"\n{sum(1 for _, ok, _ in results if ok)}/{len(results)} checks passed")

def api(d, path, method="GET", body=None, headers=None):
    return d.execute_async_script("""const [path, method, body, headers, done] = [arguments[0], arguments[1], arguments[2], arguments[3], arguments[arguments.length-1]];
      fetch('/api' + path, {method, credentials:'same-origin', headers: Object.assign(body ? {'Content-Type':'application/json'} : {}, headers || {}), body: body ? JSON.stringify(body) : undefined})
        .then(async r => { let j = null; try { j = await r.json() } catch(e) {} done(r.status >= 400 ? {__status: r.status, __body: j} : j) })""", path, method, body, headers)
def flat(nodes, out=None):
    out = {} if out is None else out
    for n in nodes: out[n["title"]] = n; flat(n["children"], out)
    return out
def tree(d): return api(d, "/albums/tree")
def aid(d, title): return flat(tree(d))[title]["id"]
def detail(d, title): return api(d, f"/albums/{aid(d, title)}")
def go(d, path, ready="[role=option], [role=listbox], h1"):
    d.get(B + path); wait(d, EC.presence_of_element_located((By.CSS_SELECTOR, ready))); time.sleep(0.8); watch(d)
def cards(d): return d.find_elements(By.CSS_SELECTOR, "[data-layout=card]")
def card(d, title): return d.find_element(By.XPATH, f'//div[@data-layout="card"][.//span[@title="{title}"]]')
def card_titles(d): return [e.get_attribute("title") for e in d.find_elements(By.CSS_SELECTOR, "[data-layout=card] span[title]")]
def row(d, title): return d.find_element(By.XPATH, f"//div[@data-album-row][not(@data-layout)][.//a[.//span[normalize-space()='{title}']]]")
def hold(d, src, tgt, ox=0, oy=0):
    d.execute_script("arguments[0].scrollIntoView({block:'center'})", tgt); time.sleep(0.2)
    ActionChains(d).move_to_element(src).click_and_hold().move_by_offset(10, 6).move_to_element_with_offset(tgt, ox, oy).pause(0.4).perform()
def release(d): ActionChains(d).release().perform(); time.sleep(1.0)
def click_text(d, tag, text):
    for e in d.find_elements(By.XPATH, f'//{tag}[normalize-space()="{text}" or contains(normalize-space(), "{text}")]'):
        if e.is_displayed(): e.click(); return e
    raise Exception(f"not found: {tag} {text}")
def inspector(d): return d.find_element(By.CSS_SELECTOR, "[aria-label=Inspector]")
def centre(el):
    # WebDriver scrolls an element only just into view, where a sticky bar (the save bar) can cover it: centre it first.
    el.parent.execute_script("arguments[0].scrollIntoView({block:'center'})", el); time.sleep(0.1)
    return el
def fill(el, text):
    centre(el).click(); el.send_keys(Keys.CONTROL, "a"); el.send_keys(Keys.BACKSPACE); el.send_keys(text)
def toast(d): return d.find_element(By.TAG_NAME, "body").text

JS_FILES = """
const [names, colors, type, selector, done] = [arguments[0], arguments[1], arguments[2], arguments[3], arguments[arguments.length-1]];
const mk = (name, color) => new Promise(res => { const c = document.createElement('canvas'); c.width = 640; c.height = 420; const x = c.getContext('2d'); x.fillStyle = color; x.fillRect(0,0,640,420); c.toBlob(b => res(new File([b], name, {type:'image/jpeg'})), 'image/jpeg', 0.9); });
(async () => { const dt = new DataTransfer(); for (let i = 0; i < names.length; i++) dt.items.add(await mk(names[i], colors[i]));
  const target = document.querySelector(selector); const out = {};
  for (const t of type.split(',')) { const ev = new DragEvent(t, {bubbles: true, cancelable: true, dataTransfer: dt}); target.dispatchEvent(ev); out[t] = ev.defaultPrevented; out[t + '_effect'] = dt.dropEffect; }
  done(out); })();
"""
def file_events(d, names, colors, types, selector): return d.execute_async_script(JS_FILES, names, colors, types, selector)
def click_menuitem(d, text):
    for e in d.find_elements(By.XPATH, f'//*[@role="menuitem"][contains(normalize-space(), "{text}")]'):
        if e.is_displayed(): e.click(); return e
    raise Exception(f"menu item not found: {text}")
def js_click(d, xpath):
    el = d.find_element(By.XPATH, xpath)
    d.execute_script("arguments[0].scrollIntoView({block:'center'}); arguments[0].click()", el)
    return el
