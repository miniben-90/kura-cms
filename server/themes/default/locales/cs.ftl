# Default theme: interface texts in Czech (Fluent, https://projectfluent.org). See docs/I18N.md.
# Terminology: docs/GLOSSARY.md.
# A key missing in a language falls back to the default language of the site, then to English.

skip-to-content = Přejít k obsahu
nav-main = Hlavní navigace
nav-main-mobile = Hlavní navigace (mobilní)
nav-menu = Menu
nav-languages = Jazyky
photos = Fotografie
photo-count = { $count ->
    [one] { $count } fotografie
    [few] { $count } fotografie
    [many] { $count } fotografie
   *[other] { $count } fotografií
}
albums = Alba
sub-albums = Podalba
essays = Eseje
atom-feed = Kanál Atom

page-not-found = Stránka nenalezena
# 404 page: `|` in the title starts a new line.
not-found-title = Trochu|mimo záběr.
page-not-found-text = Hledaná stránka byla možná přesunuta nebo už neexistuje. Stále je tu ale spousta k objevování.
back-home = Zpět na úvodní stránku
browse-albums = Procházet alba

featured = Vybrané
latest-photos = Nejnovější fotografie
all-photos = Všechny fotografie
all-albums = Všechna alba
all-essays = Všechny eseje
no-public-content = Tento web zatím nemá žádný veřejný obsah.
no-photos = Zatím žádné fotografie.
no-albums = Zatím žádná alba.
no-essays = Zatím žádné eseje.
album-empty = Toto album je prázdné.

# Home and page headings (small labels above titles, links with an arrow icon).
hero-eyebrow = Fotografický deník
explore-photos = Prozkoumat fotografie
see-all = Zobrazit vše
collections = Kolekce
explore-albums = Prozkoumat alba
journal = Deník
latest-essays = Z deníku
featured-eyebrow = Výběr
set-eyebrow = Fotografická kolekce
album-eyebrow = Album
back-to-albums = Všechna alba
back-to-photos = Všechny fotografie
tag = Štítek
category = Kategorie
# $number: the count written with two digits ("02").
collection-count = { $count ->
    [one] { $number } kolekce
    [few] { $number } kolekce
    [many] { $number } kolekce
   *[other] { $number } kolekcí
}

breadcrumb = Drobečková navigace
pagination = Stránkování
previous = Předchozí
next = Další

photo = Fotografie
photo-previous = Předchozí
photo-next = Další
in-the-album = V albu
view-full = Zobrazit v plné velikosti
close = Zavřít
in-albums = V albech
technical-data = Technické údaje
exif-camera = Fotoaparát
exif-lens = Objektiv
exif-focal-length = Ohnisková vzdálenost
exif-aperture = Clona
exif-exposure = Expoziční čas
exif-iso = ISO
download = Stáhnout
download-original = Stáhnout originál
download-size = ({ $width } × { $height } px)
all-rights-reserved = Všechna práva vyhrazena

# Texts the server writes itself: page and feed titles (`site/mod.rs`, `site/seo.rs`).
default-site-title = Fotografie
title-page = { $title } — strana { $page }
essay = Esej
feed-essays = { $site } — eseje

# Labels of the theme settings, in the administration (Site → Themes).
setting-header_brand = Záhlaví a patička: název, logo nebo obojí (logo: Web → Publikování webu)
    .title = Název
    .logo = Logo
    .logo_title = Logo a název
setting-layout = Rozvržení mřížky
    .masonry = Mozaika
    .grid = Mřížka
setting-photos_per_page = Fotografií na stránku
setting-home_photos = Fotografií na úvodní stránce
setting-essays_per_page = Esejí na stránku
setting-hero_eyebrow = Úvodní stránka: malý popisek nad nadpisem (prázdné: „{ hero-eyebrow }“, v každém jazyce)
setting-hero_title = Úvodní stránka: nadpis (prázdné: název webu; | začíná nový řádek)
setting-tagline = Patička: slogan pod názvem webu
setting-show_exif = Zobrazit údaje EXIF
setting-protect_images = Chránit obrázky (bez ukládání pravým tlačítkem a přetahování)
