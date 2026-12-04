import os, time
from common import BASE, OUT, HEADLESS
from selenium import webdriver
from selenium.webdriver.common.by import By
from selenium.webdriver.firefox.options import Options
from selenium.webdriver.firefox.service import Service
from selenium.webdriver.support import expected_conditions as EC
from selenium.webdriver.support.ui import WebDriverWait

B = BASE
EMAIL, PASSWORD = "moi@exemple.fr", "mon-mot-de-passe-long"  # the account of seed.py (run.py creates it)

def driver(width=1600, height=950):
    o = Options()
    if HEADLESS: o.add_argument("--headless")
    if os.environ.get("FIREFOX_BIN"): o.binary_location = os.environ["FIREFOX_BIN"]
    o.set_preference("intl.accept_languages", "fr-FR,fr")
    service = Service(os.environ.get("GECKODRIVER"), log_output=os.path.join(OUT, "gecko.log"))  # None: found by Selenium
    d = webdriver.Firefox(options=o, service=service)
    d.set_window_size(width, height)
    return d

def wait(d, cond, t=20): return WebDriverWait(d, t).until(cond)

def login(d, next_path="/admin"):
    d.get(B + next_path)
    wait(d, EC.presence_of_element_located((By.NAME, "email")))
    d.find_element(By.NAME, "email").send_keys(EMAIL)
    d.find_element(By.NAME, "password").send_keys(PASSWORD)
    d.find_element(By.CSS_SELECTOR, "button[type=submit]").click()

def library_ready(d):
    wait(d, EC.presence_of_element_located((By.CSS_SELECTOR, "[role=option]")))
    # wait for the thumbnails to load
    wait(d, lambda x: x.execute_script("return [...document.images].every(i => i.complete)"), 15)
    time.sleep(0.4)

def shot(d, name):
    p = f"{OUT}/{name}.png"; d.save_screenshot(p); return p

def watch(d):
    d.execute_script("window.__csp=[];window.__err=[];document.addEventListener('securitypolicyviolation',e=>window.__csp.push(e.violatedDirective+' '+e.blockedURI));window.addEventListener('error',e=>window.__err.push(String(e.message)));window.addEventListener('unhandledrejection',e=>window.__err.push(String(e.reason)))")

def report(d):
    return d.execute_script("return {csp: window.__csp, err: window.__err}")
