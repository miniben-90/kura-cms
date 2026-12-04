# Default theme: interface texts in Italian (Fluent, https://projectfluent.org). See docs/I18N.md.
# Terminology: docs/GLOSSARY.md.
# A key missing in a language falls back to the default language of the site, then to English.

skip-to-content = Vai al contenuto
nav-main = Navigazione principale
nav-main-mobile = Navigazione principale (mobile)
nav-menu = Menu
nav-languages = Lingue
photos = Foto
photo-count = { $count ->
    [one] { $count } foto
   *[other] { $count } foto
}
albums = Album
sub-albums = Sottoalbum
essays = Saggi
atom-feed = Feed Atom

page-not-found = Pagina non trovata
# 404 page: `|` in the title starts a new line.
not-found-title = Un po’|fuori campo.
page-not-found-text = La pagina che cerchi potrebbe essere stata spostata o non esistere più. C’è ancora molto da scoprire.
back-home = Torna alla home
browse-albums = Sfoglia gli album

featured = In evidenza
latest-photos = Ultime foto
all-photos = Tutte le foto
all-albums = Tutti gli album
all-essays = Tutti i saggi
no-public-content = Questo sito non ha ancora contenuti pubblici.
no-photos = Ancora nessuna foto.
no-albums = Ancora nessun album.
no-essays = Ancora nessun saggio.
album-empty = Questo album è vuoto.

# Home and page headings (small labels above titles, links with an arrow icon).
hero-eyebrow = Un diario fotografico
explore-photos = Esplora le fotografie
see-all = Vedi tutto
collections = Raccolte
explore-albums = Esplora gli album
journal = Diario
latest-essays = Dal diario
featured-eyebrow = Una selezione
set-eyebrow = Una raccolta fotografica
album-eyebrow = Un album
back-to-albums = Tutti gli album
back-to-photos = Tutte le foto
tag = Tag
category = Categoria
# $number: the count written with two digits ("02").
collection-count = { $count ->
    [one] { $number } raccolta
   *[other] { $number } raccolte
}

breadcrumb = Percorso di navigazione
pagination = Paginazione
previous = Precedente
next = Successiva

photo = Foto
photo-previous = Precedente
photo-next = Successiva
in-the-album = Nell’album
view-full = Visualizza a dimensione intera
close = Chiudi
in-albums = Negli album
technical-data = Dati di scatto
exif-camera = Fotocamera
exif-lens = Obiettivo
exif-focal-length = Lunghezza focale
exif-aperture = Diaframma
exif-exposure = Tempo di posa
exif-iso = ISO
download = Scarica
download-original = Scarica l’originale
download-size = ({ $width } × { $height } px)
all-rights-reserved = Tutti i diritti riservati

# Texts the server writes itself: page and feed titles (`site/mod.rs`, `site/seo.rs`).
default-site-title = Fotografie
title-page = { $title } — pagina { $page }
essay = Saggio
feed-essays = { $site } — saggi

# Labels of the theme settings, in the administration (Site → Themes).
setting-header_brand = Intestazione e piè di pagina: titolo, logo o entrambi (logo: Sito → Pubblicazione del sito)
    .title = Titolo
    .logo = Logo
    .logo_title = Logo e titolo
setting-layout = Disposizione della griglia
    .masonry = Mosaico
    .grid = Griglia
setting-photos_per_page = Foto per pagina
setting-home_photos = Foto nella pagina iniziale
setting-essays_per_page = Saggi per pagina
setting-hero_eyebrow = Pagina iniziale: piccola etichetta sopra il titolo (vuota: «{ hero-eyebrow }», in ogni lingua)
setting-hero_title = Pagina iniziale: titolo (vuoto: il titolo del sito; | va a capo)
setting-tagline = Piè di pagina: motto sotto il titolo del sito
setting-show_exif = Mostra i dati EXIF
setting-protect_images = Proteggi le immagini (niente salvataggio con il tasto destro né trascinamento)
