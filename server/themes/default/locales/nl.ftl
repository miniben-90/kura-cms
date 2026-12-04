# Default theme: interface texts in Dutch (Fluent, https://projectfluent.org). See docs/I18N.md.
# Terminology: docs/GLOSSARY.md.
# A key missing in a language falls back to the default language of the site, then to English.

skip-to-content = Naar inhoud springen
nav-main = Hoofdnavigatie
nav-main-mobile = Hoofdnavigatie (mobiel)
nav-menu = Menu
nav-languages = Talen
photos = Foto’s
photo-count = { $count ->
    [one] { $count } foto
   *[other] { $count } foto’s
}
albums = Albums
sub-albums = Subalbums
essays = Essays
atom-feed = Atom-feed

page-not-found = Pagina niet gevonden
# 404 page: `|` in the title starts a new line.
not-found-title = Een beetje|buiten beeld.
page-not-found-text = De pagina die je zoekt is misschien verplaatst of bestaat niet meer. Er valt nog genoeg te ontdekken.
back-home = Terug naar de startpagina
browse-albums = Door de albums bladeren

featured = Uitgelicht
latest-photos = Nieuwste foto’s
all-photos = Alle foto’s
all-albums = Alle albums
all-essays = Alle essays
no-public-content = Deze site heeft nog geen openbare inhoud.
no-photos = Nog geen foto’s.
no-albums = Nog geen albums.
no-essays = Nog geen essays.
album-empty = Dit album is leeg.

# Home and page headings (small labels above titles, links with an arrow icon).
hero-eyebrow = Een fotografisch dagboek
explore-photos = Ontdek de foto’s
see-all = Alles bekijken
collections = Collecties
explore-albums = Ontdek de albums
journal = Dagboek
latest-essays = Uit het dagboek
featured-eyebrow = Een selectie
set-eyebrow = Een fotografische collectie
album-eyebrow = Een album
back-to-albums = Alle albums
back-to-photos = Alle foto’s
tag = Tag
category = Categorie
# $number: the count written with two digits ("02").
collection-count = { $count ->
    [one] { $number } collectie
   *[other] { $number } collecties
}

breadcrumb = Kruimelpad
pagination = Paginering
previous = Vorige
next = Volgende

photo = Foto
photo-previous = Vorige
photo-next = Volgende
in-the-album = In het album
view-full = Op volledig formaat bekijken
close = Sluiten
in-albums = In albums
technical-data = Opnamegegevens
exif-camera = Camera
exif-lens = Objectief
exif-focal-length = Brandpuntsafstand
exif-aperture = Diafragma
exif-exposure = Sluitertijd
exif-iso = ISO
download = Downloaden
download-original = Origineel downloaden
download-size = ({ $width } × { $height } px)
all-rights-reserved = Alle rechten voorbehouden

# Texts the server writes itself: page and feed titles (`site/mod.rs`, `site/seo.rs`).
default-site-title = Foto’s
title-page = { $title } — pagina { $page }
essay = Essay
feed-essays = { $site } — essays

# Labels of the theme settings, in the administration (Site → Themes).
setting-header_brand = Kop- en voettekst: titel, logo of beide (logo: Site → Publicatie van de site)
    .title = Titel
    .logo = Logo
    .logo_title = Logo en titel
setting-layout = Rasterindeling
    .masonry = Mozaïek
    .grid = Raster
setting-photos_per_page = Foto’s per pagina
setting-home_photos = Foto’s op de startpagina
setting-essays_per_page = Essays per pagina
setting-hero_eyebrow = Startpagina: klein label boven de titel (leeg: ‘{ hero-eyebrow }’, in elke taal)
setting-hero_title = Startpagina: titel (leeg: de titel van de site; | begint een nieuwe regel)
setting-tagline = Voettekst: slogan onder de titel van de site
setting-show_exif = EXIF-gegevens tonen
setting-protect_images = Afbeeldingen beschermen (niet opslaan via rechtermuisklik, niet slepen)
