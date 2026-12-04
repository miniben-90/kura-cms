# Default theme: interface texts in Swedish (Fluent, https://projectfluent.org). See docs/I18N.md.
# Terminology: docs/GLOSSARY.md.
# A key missing in a language falls back to the default language of the site, then to English.

skip-to-content = Hoppa till innehållet
nav-main = Huvudnavigering
nav-main-mobile = Huvudnavigering (mobil)
nav-menu = Meny
nav-languages = Språk
photos = Foton
photo-count = { $count ->
    [one] { $count } foto
   *[other] { $count } foton
}
albums = Album
sub-albums = Underalbum
essays = Essäer
atom-feed = Atom-flöde

page-not-found = Sidan hittades inte
# 404 page: `|` in the title starts a new line.
not-found-title = Lite|utanför bild.
page-not-found-text = Sidan du letar efter kan ha flyttats eller finns inte längre. Det finns fortfarande mycket att upptäcka.
back-home = Tillbaka till startsidan
browse-albums = Bläddra bland albumen

featured = Utvalda
latest-photos = Senaste foton
all-photos = Alla foton
all-albums = Alla album
all-essays = Alla essäer
no-public-content = Den här webbplatsen har inget offentligt innehåll ännu.
no-photos = Inga foton ännu.
no-albums = Inga album ännu.
no-essays = Inga essäer ännu.
album-empty = Det här albumet är tomt.

# Home and page headings (small labels above titles, links with an arrow icon).
hero-eyebrow = En fotografisk dagbok
explore-photos = Utforska fotografierna
see-all = Visa alla
collections = Samlingar
explore-albums = Utforska albumen
journal = Dagbok
latest-essays = Ur dagboken
featured-eyebrow = Ett urval
set-eyebrow = En fotografisk samling
album-eyebrow = Ett album
back-to-albums = Alla album
back-to-photos = Alla foton
tag = Tagg
category = Kategori
# $number: the count written with two digits ("02").
collection-count = { $count ->
    [one] { $number } samling
   *[other] { $number } samlingar
}

breadcrumb = Brödsmulor
pagination = Sidnumrering
previous = Föregående
next = Nästa

photo = Foto
photo-previous = Föregående
photo-next = Nästa
in-the-album = I albumet
view-full = Visa i full storlek
close = Stäng
in-albums = I album
technical-data = Tekniska uppgifter
exif-camera = Kamera
exif-lens = Objektiv
exif-focal-length = Brännvidd
exif-aperture = Bländare
exif-exposure = Slutartid
exif-iso = ISO
download = Ladda ner
download-original = Ladda ner originalet
download-size = ({ $width } × { $height } px)
all-rights-reserved = Alla rättigheter förbehållna

# Texts the server writes itself: page and feed titles (`site/mod.rs`, `site/seo.rs`).
default-site-title = Fotografier
title-page = { $title } — sida { $page }
essay = Essä
feed-essays = { $site } — essäer

# Labels of the theme settings, in the administration (Site → Themes).
setting-header_brand = Sidhuvud och sidfot: titel, logotyp eller båda (logotyp: Webbplats → Publicering)
    .title = Titel
    .logo = Logotyp
    .logo_title = Logotyp och titel
setting-layout = Rutnätslayout
    .masonry = Mosaik
    .grid = Rutnät
setting-photos_per_page = Foton per sida
setting-home_photos = Foton på startsidan
setting-essays_per_page = Essäer per sida
setting-hero_eyebrow = Startsida: liten etikett ovanför rubriken (tom: ”{ hero-eyebrow }”, på varje språk)
setting-hero_title = Startsida: rubrik (tom: webbplatsens titel; | börjar en ny rad)
setting-tagline = Sidfot: slogan under webbplatsens titel
setting-show_exif = Visa EXIF-data
setting-protect_images = Skydda bilderna (ingen sparning via högerklick, ingen dragning)
