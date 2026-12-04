"""Site logo from Site → Site publication (logo, dark variant, refused GIF), the default theme's `header_brand` setting
(Logo by default, then Logo and title), the public header in light and dark mode and on a phone. Playwright + Chrome, `sample`
data set. Leaves the site without a logo. Run: python e2e/run.py site_logo
"""
import os
import tempfile

from PIL import Image, ImageDraw
from playwright.sync_api import sync_playwright

from common import BASE as B, OUT, chromium

SHOTS = os.path.join(OUT, "site_logo")
os.makedirs(SHOTS, exist_ok=True)
results = []


def check(label, ok, detail=""):
    results.append(bool(ok))
    print(("  ok  " if ok else "  FAIL") + f" {label}" + (f"  ({detail})" if detail and not ok else ""))


def logo_file(color, name):
    """A wide logo on a transparent background: a mark and a bar of 'text'."""
    img = Image.new("RGBA", (900, 300), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    d.ellipse((20, 20, 280, 280), fill=color)
    d.rectangle((330, 110, 880, 190), fill=color)
    path = os.path.join(tempfile.gettempdir(), name)
    img.save(path)
    return path


with sync_playwright() as p:
    br = chromium(p)
    ctx = br.new_context(viewport={"width": 1500, "height": 950})
    pg = ctx.new_page()
    msgs, errors = [], []
    pg.on("console", lambda m: msgs.append(m.text))
    pg.on("console", lambda m: m.type == "error" and "Failed to load resource" not in m.text and errors.append(m.text))
    pg.on("pageerror", lambda e: errors.append(str(e)))
    pg.goto(B + "/admin/login")
    pg.wait_for_load_state("networkidle")
    pg.fill("input[type=email]", "moi@exemple.fr")
    pg.fill("input[type=password]", "mon-mot-de-passe-long")
    pg.keyboard.press("Enter")
    pg.wait_for_url(lambda u: "/login" not in u, timeout=15000)

    # ---- Admin: Site → Site publication
    pg.goto(B + "/admin/site/site")
    field = pg.locator("[data-testid=site-logo]")
    field.wait_for(timeout=10000)
    pg.wait_for_timeout(500)
    check("no logo: the title is said to be shown", "No logo: the site title is shown." in field.inner_text())
    check("dark variant cannot be uploaded before the logo", pg.get_by_role("button", name="Upload dark variant…").is_disabled())

    pg.locator("input[aria-label='Logo file']").set_input_files(logo_file((20, 20, 20, 255), "logo-black.png"))
    pg.wait_for_selector("[data-testid=site-logo-light] img", timeout=10000)
    pg.wait_for_function("() => [...document.querySelectorAll('[data-testid=site-logo] img')].every(i => i.complete && i.naturalWidth > 0)")
    check("logo uploaded: previewed on light and dark", pg.locator("[data-testid=site-logo] img").count() == 2)
    check("dark preview uses the logo itself, and says so", "Dark mode: the logo itself." in field.inner_text())
    h = pg.evaluate("document.querySelector('[data-testid=site-logo-light] img').getBoundingClientRect().height")
    check("previewed 40 px high, as in a header", round(h) == 40, str(h))
    check("Replace and Remove for the logo", pg.get_by_role("button", name="Replace logo…").count() == 1 and pg.get_by_role("button", name="Remove the logo").count() == 1)

    pg.locator("input[aria-label='Dark variant file']").set_input_files(logo_file((245, 245, 245, 255), "logo-white.png"))
    pg.wait_for_function("() => document.querySelector('[data-testid=site-logo-dark] img')?.src.includes('/site-logo/dark-')", timeout=10000)
    check("dark variant uploaded and previewed", "the logo itself" not in field.inner_text())
    pg.screenshot(path=f"{SHOTS}/admin.png", full_page=False, clip={"x": 230, "y": 200, "width": 1270, "height": 500})

    # Refused format: a message, nothing changed.
    gif = os.path.join(tempfile.gettempdir(), "logo.gif")
    Image.new("RGB", (300, 100), (200, 0, 0)).save(gif)
    pg.locator("input[aria-label='Logo file']").set_input_files(gif)
    pg.wait_for_timeout(1500)
    check("a GIF is refused with the server's message", pg.get_by_text("PNG, JPEG or WebP").count() >= 1)

    # ---- Theme setting: "Logo"
    pg.goto(B + "/admin/site/themes")
    pg.wait_for_selector("#theme-header_brand", timeout=10000)
    opts = pg.locator("#theme-header_brand option").all_inner_texts()
    check("setting labelled, options Title / Logo / Logo and title", opts == ["Title", "Logo", "Logo and title"], str(opts))
    check("its label names where the logo is uploaded", "Site publication" in pg.locator("#theme-settings").inner_text())
    # "Logo" by default: the uploaded logo shows on the site without touching the theme settings.
    check("default: Logo", pg.locator("#theme-header_brand").input_value() == "logo")
    check("nothing stored: the default applies", pg.request.get(B + "/api/themes/default").json()["stored"] is None)

    # ---- Public site
    def brand_state(page):
        return page.evaluate("""() => {
          const img = document.querySelector('header .site-brand__logo');
          const foot = document.querySelector('footer .site-brand__logo');
          const header = document.querySelector('header');
          return img && {current: img.currentSrc, h: img.getBoundingClientRect().height, w: img.getBoundingClientRect().width,
                         nat: img.naturalWidth, alt: img.alt, footH: foot && foot.getBoundingClientRect().height,
                         headerH: header.getBoundingClientRect().height,
                         title: !!document.querySelector('header .site-brand__title'),
                         overflow: document.documentElement.scrollWidth > innerWidth};
        }""")

    site = br.new_context(viewport={"width": 1500, "height": 950}, color_scheme="light")
    sp = site.new_page()
    sp.goto(B + "/")
    sp.wait_for_load_state("networkidle")
    s = brand_state(sp)
    check("light: logo in the header, loaded", s and s["nat"] > 0 and "/site-logo/light-" in s["current"], str(s))
    check("desktop: 56 px high in a 96 px header, 32 px in the footer", s and round(s["h"]) == 56 and round(s["footH"]) == 32 and round(s["headerH"]) == 97, str(s))
    check("alone, the logo carries the site title, no text title", s and s["alt"] and not s["title"], str(s))
    sp.screenshot(path=f"{SHOTS}/site-light.png", clip={"x": 0, "y": 0, "width": 1500, "height": 110})
    site.close()

    dark = br.new_context(viewport={"width": 1500, "height": 950}, color_scheme="dark")
    dp = dark.new_page()
    dp.goto(B + "/")
    dp.wait_for_load_state("networkidle")
    s = brand_state(dp)
    check("dark mode: the dark variant", s and "/site-logo/dark-" in s["current"] and s["nat"] > 0, str(s))
    dp.screenshot(path=f"{SHOTS}/site-dark.png", clip={"x": 0, "y": 0, "width": 1500, "height": 110})
    dark.close()

    phone = br.new_context(viewport={"width": 390, "height": 844}, device_scale_factor=3, is_mobile=True, has_touch=True)
    pp = phone.new_page()
    pp.goto(B + "/")
    pp.wait_for_load_state("networkidle")
    s = brand_state(pp)
    check("phone: 40 px high, the file for density 3 (128 px for 120), no horizontal overflow", s and round(s["h"]) == 40 and "-128.png" in s["current"] and not s["overflow"], str(s))
    pp.screenshot(path=f"{SHOTS}/site-phone.png", clip={"x": 0, "y": 0, "width": 390, "height": 80})
    phone.close()

    # Logo and title
    pg.goto(B + "/admin/site/themes")
    pg.wait_for_selector("#theme-header_brand")
    pg.locator("#theme-header_brand").select_option("logo_title")
    pg.get_by_role("button", name="Save").click()
    pg.wait_for_timeout(1200)
    both = br.new_context(viewport={"width": 1500, "height": 950})
    bp = both.new_page()
    bp.goto(B + "/")
    bp.wait_for_load_state("networkidle")
    s = brand_state(bp)
    check("logo and title: decorative logo, then the title", s and s["alt"] == "" and s["title"], str(s))
    bp.screenshot(path=f"{SHOTS}/site-both.png", clip={"x": 0, "y": 0, "width": 1500, "height": 110})
    both.close()

    # Clean up: remove both, back to the title.
    pg.goto(B + "/admin/site/site")
    pg.get_by_role("button", name="Remove the dark variant").click()
    pg.wait_for_timeout(800)
    pg.get_by_role("button", name="Remove the logo").click()
    pg.wait_for_timeout(1000)
    check("removed: back to 'No logo'", "No logo: the site title is shown." in pg.locator("[data-testid=site-logo]").inner_text())
    home = pg.request.get(B + "/").text()
    check("public site back to the title", "site-brand__logo" not in home and "site-brand__title" in home)

    diag = [m for m in msgs if "[" in m and "]" in m and m[m.index("[") + 1:m.index("]")].isupper()]
    check("no Solid diagnostics", not diag, str(diag[:3]))
    check("no console errors other than the refused GIF", all("415" in e or "Unsupported" in e for e in errors), str(errors[:3]))
    br.close()

print(f"{sum(results)}/{len(results)} checks passed")
