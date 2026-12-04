# Default theme: interface texts in Danish (Fluent, https://projectfluent.org). See docs/I18N.md.
# Terminology: docs/GLOSSARY.md.
# A key missing in a language falls back to the default language of the site, then to English.

skip-to-content = Gå til indhold
nav-main = Hovednavigation
nav-main-mobile = Hovednavigation (mobil)
nav-menu = Menu
nav-languages = Sprog
photos = Fotos
photo-count = { $count ->
    [one] { $count } foto
   *[other] { $count } fotos
}
albums = Albummer
sub-albums = Underalbummer
essays = Essays
atom-feed = Atom-feed

page-not-found = Siden blev ikke fundet
# 404 page: `|` in the title starts a new line.
not-found-title = Lidt|uden for billedet.
page-not-found-text = Den side, du leder efter, er måske flyttet eller findes ikke længere. Der er stadig masser at opdage.
back-home = Tilbage til forsiden
browse-albums = Gennemse albummerne

featured = Udvalgte
latest-photos = Seneste fotos
all-photos = Alle fotos
all-albums = Alle albummer
all-essays = Alle essays
no-public-content = Dette websted har endnu intet offentligt indhold.
no-photos = Ingen fotos endnu.
no-albums = Ingen albummer endnu.
no-essays = Ingen essays endnu.
album-empty = Dette album er tomt.

# Home and page headings (small labels above titles, links with an arrow icon).
hero-eyebrow = En fotografisk dagbog
explore-photos = Udforsk fotografierne
see-all = Se alle
collections = Samlinger
explore-albums = Udforsk albummerne
journal = Dagbog
latest-essays = Fra dagbogen
featured-eyebrow = Et udvalg
set-eyebrow = En fotografisk samling
album-eyebrow = Et album
back-to-albums = Alle albummer
back-to-photos = Alle fotos
tag = Emneord
category = Kategori
# $number: the count written with two digits ("02").
collection-count = { $count ->
    [one] { $number } samling
   *[other] { $number } samlinger
}

breadcrumb = Brødkrummesti
pagination = Sideinddeling
previous = Forrige
next = Næste

photo = Foto
photo-previous = Forrige
photo-next = Næste
in-the-album = I albummet
view-full = Vis i fuld størrelse
close = Luk
in-albums = I albummer
technical-data = Tekniske data
exif-camera = Kamera
exif-lens = Objektiv
exif-focal-length = Brændvidde
exif-aperture = Blænde
exif-exposure = Lukkertid
exif-iso = ISO
download = Download
download-original = Download originalen
download-size = ({ $width } × { $height } px)
all-rights-reserved = Alle rettigheder forbeholdes

# Texts the server writes itself: page and feed titles (`site/mod.rs`, `site/seo.rs`).
default-site-title = Fotografier
title-page = { $title } — side { $page }
essay = Essay
feed-essays = { $site } — essays

# Labels of the theme settings, in the administration (Site → Themes).
setting-header_brand = Sidehoved og sidefod: titel, logo eller begge (logo: Websted → Udgivelse)
    .title = Titel
    .logo = Logo
    .logo_title = Logo og titel
setting-layout = Gitterlayout
    .masonry = Mosaik
    .grid = Gitter
setting-photos_per_page = Fotos pr. side
setting-home_photos = Fotos på forsiden
setting-essays_per_page = Essays pr. side
setting-hero_eyebrow = Forside: lille etiket over titlen (tom: »{ hero-eyebrow }«, på hvert sprog)
setting-hero_title = Forside: titel (tom: webstedets titel; | starter en ny linje)
setting-tagline = Sidefod: slogan under webstedets titel
setting-show_exif = Vis EXIF-data
setting-protect_images = Beskyt billederne (ingen gemning med højreklik, ingen trækken)
