# Default theme: interface texts in Norwegian Bokmål (Fluent, https://projectfluent.org). See docs/I18N.md.
# Terminology: docs/GLOSSARY.md.
# A key missing in a language falls back to the default language of the site, then to English.

skip-to-content = Gå til innhold
nav-main = Hovednavigasjon
nav-main-mobile = Hovednavigasjon (mobil)
nav-menu = Meny
nav-languages = Språk
photos = Bilder
photo-count = { $count ->
    [one] { $count } bilde
   *[other] { $count } bilder
}
albums = Album
sub-albums = Underalbum
essays = Essays
atom-feed = Atom-strøm

page-not-found = Fant ikke siden
# 404 page: `|` in the title starts a new line.
not-found-title = Litt|utenfor bildet.
page-not-found-text = Siden du leter etter, kan ha blitt flyttet eller finnes ikke lenger. Det er fortsatt mye å utforske.
back-home = Tilbake til forsiden
browse-albums = Bla gjennom albumene

featured = Utvalgte
latest-photos = Nyeste bilder
all-photos = Alle bilder
all-albums = Alle album
all-essays = Alle essays
no-public-content = Dette nettstedet har ikke noe offentlig innhold ennå.
no-photos = Ingen bilder ennå.
no-albums = Ingen album ennå.
no-essays = Ingen essays ennå.
album-empty = Dette albumet er tomt.

# Home and page headings (small labels above titles, links with an arrow icon).
hero-eyebrow = En fotografisk dagbok
explore-photos = Utforsk fotografiene
see-all = Se alle
collections = Samlinger
explore-albums = Utforsk albumene
journal = Dagbok
latest-essays = Fra dagboken
featured-eyebrow = Et utvalg
set-eyebrow = En fotografisk samling
album-eyebrow = Et album
back-to-albums = Alle album
back-to-photos = Alle bilder
tag = Stikkord
category = Kategori
# $number: the count written with two digits ("02").
collection-count = { $count ->
    [one] { $number } samling
   *[other] { $number } samlinger
}

breadcrumb = Brødsmulesti
pagination = Sidenavigasjon
previous = Forrige
next = Neste

photo = Bilde
photo-previous = Forrige
photo-next = Neste
in-the-album = I albumet
view-full = Vis i full størrelse
close = Lukk
in-albums = I album
technical-data = Tekniske data
exif-camera = Kamera
exif-lens = Objektiv
exif-focal-length = Brennvidde
exif-aperture = Blender
exif-exposure = Lukkertid
exif-iso = ISO
download = Last ned
download-original = Last ned originalen
download-size = ({ $width } × { $height } px)
all-rights-reserved = Alle rettigheter reservert

# Texts the server writes itself: page and feed titles (`site/mod.rs`, `site/seo.rs`).
default-site-title = Fotografier
title-page = { $title } — side { $page }
essay = Essay
feed-essays = { $site } — essays

# Labels of the theme settings, in the administration (Site → Themes).
setting-header_brand = Topp- og bunntekst: tittel, logo eller begge (logo: Nettsted → Publisering)
    .title = Tittel
    .logo = Logo
    .logo_title = Logo og tittel
setting-layout = Rutenettoppsett
    .masonry = Mosaikk
    .grid = Rutenett
setting-photos_per_page = Bilder per side
setting-home_photos = Bilder på forsiden
setting-essays_per_page = Essays per side
setting-hero_eyebrow = Forside: liten etikett over tittelen (tom: «{ hero-eyebrow }», på hvert språk)
setting-hero_title = Forside: tittel (tom: nettstedets tittel; | starter en ny linje)
setting-tagline = Bunntekst: slagord under nettstedets tittel
setting-show_exif = Vis EXIF-data
setting-protect_images = Beskytt bildene (hindrer lagring med høyreklikk og draing)
