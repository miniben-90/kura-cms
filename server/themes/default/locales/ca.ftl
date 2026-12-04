# Default theme: interface texts in Catalan (Fluent, https://projectfluent.org). See docs/I18N.md.
# Terminology: docs/GLOSSARY.md.
# A key missing in a language falls back to the default language of the site, then to English.

skip-to-content = Vés al contingut
nav-main = Navegació principal
nav-main-mobile = Navegació principal (mòbil)
nav-menu = Menú
nav-languages = Idiomes
photos = Fotos
photo-count = { $count ->
    [one] { $count } foto
   *[other] { $count } fotos
}
albums = Àlbums
sub-albums = Subàlbums
essays = Assajos
atom-feed = Canal Atom

page-not-found = No s’ha trobat la pàgina
# 404 page: `|` in the title starts a new line.
not-found-title = Una mica|fora de quadre.
page-not-found-text = Potser la pàgina que cerques s’ha mogut o ja no existeix. Encara hi ha molt per descobrir.
back-home = Torna a l’inici
browse-albums = Navega pels àlbums

featured = Destacats
latest-photos = Darreres fotos
all-photos = Totes les fotos
all-albums = Tots els àlbums
all-essays = Tots els assajos
no-public-content = Aquest lloc encara no té contingut públic.
no-photos = Encara no hi ha fotos.
no-albums = Encara no hi ha àlbums.
no-essays = Encara no hi ha assajos.
album-empty = Aquest àlbum és buit.

# Home and page headings (small labels above titles, links with an arrow icon).
hero-eyebrow = Un diari fotogràfic
explore-photos = Explora les fotografies
see-all = Mostra-ho tot
collections = Col·leccions
explore-albums = Explora els àlbums
journal = Diari
latest-essays = Del diari
featured-eyebrow = Una selecció
set-eyebrow = Una col·lecció fotogràfica
album-eyebrow = Un àlbum
back-to-albums = Tots els àlbums
back-to-photos = Totes les fotos
tag = Etiqueta
category = Categoria
# $number: the count written with two digits ("02").
collection-count = { $count ->
    [one] { $number } col·lecció
   *[other] { $number } col·leccions
}

breadcrumb = Ruta de navegació
pagination = Paginació
previous = Anterior
next = Següent

photo = Foto
photo-previous = Anterior
photo-next = Següent
in-the-album = A l’àlbum
view-full = Mostra a mida completa
close = Tanca
in-albums = Als àlbums
technical-data = Dades tècniques
exif-camera = Càmera
exif-lens = Objectiu
exif-focal-length = Distància focal
exif-aperture = Obertura
exif-exposure = Velocitat d’obturació
exif-iso = ISO
download = Baixa
download-original = Baixa l’original
download-size = ({ $width } × { $height } px)
all-rights-reserved = Tots els drets reservats

# Texts the server writes itself: page and feed titles (`site/mod.rs`, `site/seo.rs`).
default-site-title = Fotografies
title-page = { $title } — pàgina { $page }
essay = Assaig
feed-essays = { $site } — assajos

# Labels of the theme settings, in the administration (Site → Themes).
setting-header_brand = Capçalera i peu: títol, logotip o tots dos (logotip: Lloc → Publicació del lloc)
    .title = Títol
    .logo = Logotip
    .logo_title = Logotip i títol
setting-layout = Disposició de la graella
    .masonry = Mosaic
    .grid = Graella
setting-photos_per_page = Fotos per pàgina
setting-home_photos = Fotos a la pàgina d’inici
setting-essays_per_page = Assajos per pàgina
setting-hero_eyebrow = Inici: etiqueta petita sobre el títol (buida: «{ hero-eyebrow }», en cada llengua)
setting-hero_title = Inici: títol (buit: el títol del lloc; | comença una línia nova)
setting-tagline = Peu de pàgina: lema sota el títol del lloc
setting-show_exif = Mostra les dades EXIF
setting-protect_images = Protegeix les imatges (sense desar amb el botó dret ni arrossegar)
