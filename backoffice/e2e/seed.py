import io, json, os, random, sys
import numpy as np, requests
from PIL import Image, ImageDraw, ImageFilter

B = os.environ.get("BASE", "http://127.0.0.1:8099")
s = requests.Session()
assert s.post(f"{B}/api/sessions", json={"email": "moi@exemple.fr", "password": "mon-mot-de-passe-long"}).ok

rng = np.random.default_rng(11)
def sky(w, h, tint, seed):
    r = np.random.default_rng(seed)
    y, x = np.mgrid[0:h, 0:w]
    base = np.zeros((h, w, 3), float) + 6
    for _ in range(3):                       # lueurs diffuses
        cx, cy, rad = r.integers(0, w), r.integers(0, h), r.integers(w // 6, w // 2)
        g = np.exp(-(((x - cx) ** 2 + (y - cy) ** 2) / (2 * rad ** 2)))
        for c in range(3): base[..., c] += g * tint[c] * r.uniform(0.3, 1)
    img = Image.fromarray(np.clip(base, 0, 255).astype(np.uint8))
    d = ImageDraw.Draw(img)
    for _ in range(int(w * h / 900)):        # stars
        sx, sy = r.integers(0, w), r.integers(0, h); v = int(r.integers(120, 255))
        d.point((sx, sy), fill=(v, v, min(255, v + 20)))
    return img.filter(ImageFilter.GaussianBlur(0.6))

# (title, hue, portrait, captured, published, visibility, tags)
photos = [
 ("Andromède M31",            (60, 70, 160),  False, "2023-09-25", "2023-10-02", "public",   ["galaxie", "ciel profond"]),
 ("Nébuleuse d'Orion M42",    (170, 60, 90),  False, "2021-12-31", "2022-01-09", "public",   ["nébuleuse", "ciel profond", "hiver"]),
 ("Galaxie du Tourbillon M51",(80, 90, 170),  False, "2022-05-28", "2022-06-03", "public",   ["galaxie"]),
 ("Galaxie de Bode M81",      (70, 110, 150), False, "2022-03-27", "2022-04-01", "public",   ["galaxie"]),
 ("Galaxie du Moulinet M101", (90, 90, 180),  False, "2022-05-28", "2022-06-03", "public",   ["galaxie"]),
 ("Étoile Polaire",           (40, 60, 90),   False, "2021-06-14", "2021-06-20", "public",   []),
 ("Aurore boréale",           (30, 200, 110), False, "2024-05-11", "2024-05-12", "public",   ["aurore"]),
 ("Aurore, portrait",         (200, 50, 190), True,  "2024-05-11", "2024-05-12", "public",   ["aurore"]),
 ("Voie lactée",              (110, 100, 80), True,  "2025-09-22", "2025-09-23", "public",   ["voie lactée"]),
 ("Comète NEOWISE",           (150, 110, 70), False, "2020-07-19", "2020-07-25", "public",   ["comète"]),
 ("Lune gibbeuse",            (200, 200, 190),False, "2021-02-23", "2021-02-24", "public",   ["lune"]),
 ("Pléiades M45",             (70, 110, 200), False, "2020-11-15", "2020-11-20", "public",   ["amas"]),
 ("Nébuleuse de la Rosette",  (190, 50, 70),  False, "2024-02-03", "2024-02-10", "unlisted", ["nébuleuse"]),
 ("Saturne (brouillon)",      (160, 140, 90), False, "2023-08-08", "2023-08-09", "private",  []),
]
ids = {}
for i, (title, tint, portrait, cap, pub, vis, tags) in enumerate(photos):
    w, h = (600, 900) if portrait else (900, 600)
    buf = io.BytesIO()
    ex = Image.Exif(); ex[0x9003] = cap.replace("-", ":") + " 22:10:00"; ex[0x010F] = "Canon"; ex[0x0110] = "EOS Ra"
    sky(w, h, tint, i).save(buf, "JPEG", quality=88, exif=ex)
    r = s.post(f"{B}/api/photos", files={"file": (f"IMG_{4100+i}.jpg", buf.getvalue(), "image/jpeg")}, data={"visibility": vis})
    r.raise_for_status(); p = r.json(); ids[title] = p["id"]
    body = {"title": title, "published_at": pub + "T20:00:00Z", "captured_at": cap + "T22:10:00Z", "visibility": vis, "max_download": "original" if i % 3 == 0 else "none"}
    if title in ("Andromède M31", "Nébuleuse d'Orion M42"): body["favorite"] = True
    if title in ("Andromède M31", "Aurore boréale"): body["featured"] = True
    s.patch(f"{B}/api/photos/{p['id']}", json=body).raise_for_status()
    if tags: s.put(f"{B}/api/photos/{p['id']}/tags", json={"tags": tags}).raise_for_status()
cat = s.post(f"{B}/api/categories", json={"title": "Ciel profond"}); print("category", cat.status_code)

def album(title, kind, parent=None, vis="public", photos_=()):
    r = s.post(f"{B}/api/albums", json={"title": title, "album_type": kind, "parent_id": parent, "visibility": vis}); r.raise_for_status()
    a = r.json()["id"]
    if photos_: s.post(f"{B}/api/albums/{a}/photos", json={"photo_ids": [ids[t] for t in photos_]}).raise_for_status()
    return a
deep = album("Deep Sky", "set")
album("M31 - Andromeda", "standard", deep, photos_=["Andromède M31"])
album("M42", "standard", deep, photos_=["Nébuleuse d'Orion M42"])
album("M51", "standard", deep, photos_=["Galaxie du Tourbillon M51"])
album("M81", "standard", deep, photos_=["Galaxie de Bode M81"])
album("M101", "standard", deep, photos_=["Galaxie du Moulinet M101"])
album("Orion", "standard", deep, photos_=["Nébuleuse d'Orion M42", "Nébuleuse de la Rosette"])
album("Polaris", "standard", deep, photos_=["Étoile Polaire"])
comets = album("Comets", "set"); album("NEOWISE", "standard", comets, photos_=["Comète NEOWISE"])
album("Solar System", "set"); album("Carnet privé", "standard", None, vis="private", photos_=["Saturne (brouillon)"])
print("ok", len(ids), "photos")
