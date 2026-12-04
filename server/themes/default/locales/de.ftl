# Default theme: interface texts in German (Fluent, https://projectfluent.org). See docs/I18N.md.
# Terminology: docs/GLOSSARY.md.
# A key missing in a language falls back to the default language of the site, then to English.

skip-to-content = Zum Inhalt springen
nav-main = Hauptnavigation
nav-main-mobile = Hauptnavigation (mobil)
nav-menu = Menü
nav-languages = Sprachen
photos = Fotos
photo-count = { $count ->
    [one] { $count } Foto
   *[other] { $count } Fotos
}
albums = Alben
sub-albums = Unteralben
essays = Essays
atom-feed = Atom-Feed

page-not-found = Seite nicht gefunden
# 404 page: `|` in the title starts a new line.
not-found-title = Etwas|aus dem Rahmen.
page-not-found-text = Die gesuchte Seite wurde vielleicht verschoben oder existiert nicht mehr. Es gibt trotzdem noch viel zu entdecken.
back-home = Zur Startseite
browse-albums = Alben durchstöbern

featured = Highlights
latest-photos = Neueste Fotos
all-photos = Alle Fotos
all-albums = Alle Alben
all-essays = Alle Essays
no-public-content = Diese Website hat noch keine öffentlichen Inhalte.
no-photos = Noch keine Fotos.
no-albums = Noch keine Alben.
no-essays = Noch keine Essays.
album-empty = Dieses Album ist leer.

# Home and page headings (small labels above titles, links with an arrow icon).
hero-eyebrow = Ein fotografisches Journal
explore-photos = Die Fotografien entdecken
see-all = Alle ansehen
collections = Sammlungen
explore-albums = Die Alben entdecken
journal = Journal
latest-essays = Aus dem Journal
featured-eyebrow = Eine Auswahl
set-eyebrow = Eine fotografische Sammlung
album-eyebrow = Ein Album
back-to-albums = Alle Alben
back-to-photos = Alle Fotos
tag = Schlagwort
category = Kategorie
# $number: the count written with two digits ("02").
collection-count = { $count ->
    [one] { $number } Sammlung
   *[other] { $number } Sammlungen
}

breadcrumb = Brotkrümelnavigation
pagination = Seitennavigation
previous = Vorherige
next = Nächste

photo = Foto
photo-previous = Vorheriges
photo-next = Nächstes
in-the-album = Im Album
view-full = In voller Größe anzeigen
close = Schließen
in-albums = In Alben
technical-data = Aufnahmedaten
exif-camera = Kamera
exif-lens = Objektiv
exif-focal-length = Brennweite
exif-aperture = Blende
exif-exposure = Belichtungszeit
exif-iso = ISO
download = Herunterladen
download-original = Original herunterladen
download-size = ({ $width } × { $height } px)
all-rights-reserved = Alle Rechte vorbehalten

# Texts the server writes itself: page and feed titles (`site/mod.rs`, `site/seo.rs`).
default-site-title = Fotografien
title-page = { $title } — Seite { $page }
essay = Essay
feed-essays = { $site } — Essays

# Labels of the theme settings, in the administration (Site → Themes).
setting-header_brand = Kopf- und Fußzeile: Titel, Logo oder beides (Logo: Website → Veröffentlichung)
    .title = Titel
    .logo = Logo
    .logo_title = Logo und Titel
setting-layout = Rasterlayout
    .masonry = Mosaik
    .grid = Raster
setting-photos_per_page = Fotos pro Seite
setting-home_photos = Fotos auf der Startseite
setting-essays_per_page = Essays pro Seite
setting-hero_eyebrow = Startseite: kleine Zeile über dem Titel (leer: „{ hero-eyebrow }“, in jeder Sprache)
setting-hero_title = Startseite: Titel (leer: der Titel der Website; | beginnt eine neue Zeile)
setting-tagline = Fußzeile: Slogan unter dem Titel der Website
setting-show_exif = EXIF-Daten anzeigen
setting-protect_images = Bilder schützen (kein Speichern per Rechtsklick, kein Ziehen)
