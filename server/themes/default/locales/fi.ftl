# Default theme: interface texts in Finnish (Fluent, https://projectfluent.org). See docs/I18N.md.
# Terminology: docs/GLOSSARY.md.
# A key missing in a language falls back to the default language of the site, then to English.

skip-to-content = Siirry sisältöön
nav-main = Päävalikko
nav-main-mobile = Päävalikko (mobiili)
nav-menu = Valikko
nav-languages = Kielet
photos = Kuvat
photo-count = { $count ->
    [one] { $count } kuva
   *[other] { $count } kuvaa
}
albums = Albumit
sub-albums = Ala-albumit
essays = Esseet
atom-feed = Atom-syöte

page-not-found = Sivua ei löytynyt
# 404 page: `|` in the title starts a new line.
not-found-title = Hieman|kuvan ulkopuolella.
page-not-found-text = Sivu on ehkä siirretty tai poistettu. Katsottavaa riittää silti.
back-home = Takaisin etusivulle
browse-albums = Selaa albumeita

featured = Nostot
latest-photos = Uusimmat kuvat
all-photos = Kaikki kuvat
all-albums = Kaikki albumit
all-essays = Kaikki esseet
no-public-content = Sivustolla ei ole vielä julkista sisältöä.
no-photos = Ei vielä kuvia.
no-albums = Ei vielä albumeita.
no-essays = Ei vielä esseitä.
album-empty = Tämä albumi on tyhjä.

# Home and page headings (small labels above titles, links with an arrow icon).
hero-eyebrow = Valokuvapäiväkirja
explore-photos = Tutustu valokuviin
see-all = Näytä kaikki
collections = Kokoelmat
explore-albums = Tutustu albumeihin
journal = Päiväkirja
latest-essays = Päiväkirjasta
featured-eyebrow = Valikoima
set-eyebrow = Valokuvakokoelma
album-eyebrow = Albumi
back-to-albums = Kaikki albumit
back-to-photos = Kaikki kuvat
tag = Tunniste
category = Luokka
# $number: the count written with two digits ("02").
collection-count = { $count ->
    [one] { $number } kokoelma
   *[other] { $number } kokoelmaa
}

breadcrumb = Murupolku
pagination = Sivutus
previous = Edellinen
next = Seuraava

photo = Kuva
photo-previous = Edellinen
photo-next = Seuraava
in-the-album = Albumissa
view-full = Näytä täysikokoisena
close = Sulje
in-albums = Albumeissa
technical-data = Kuvaustiedot
exif-camera = Kamera
exif-lens = Objektiivi
exif-focal-length = Polttoväli
exif-aperture = Aukko
exif-exposure = Valotusaika
exif-iso = ISO
download = Lataa
download-original = Lataa alkuperäinen
download-size = ({ $width } × { $height } px)
all-rights-reserved = Kaikki oikeudet pidätetään

# Texts the server writes itself: page and feed titles (`site/mod.rs`, `site/seo.rs`).
default-site-title = Valokuvat
title-page = { $title } — sivu { $page }
essay = Essee
feed-essays = { $site } — esseet

# Labels of the theme settings, in the administration (Site → Themes).
setting-header_brand = Ylä- ja alatunniste: otsikko, logo tai molemmat (logo: Sivusto → Julkaisu)
    .title = Otsikko
    .logo = Logo
    .logo_title = Logo ja otsikko
setting-layout = Ruudukon asettelu
    .masonry = Mosaiikki
    .grid = Ruudukko
setting-photos_per_page = Kuvia sivulla
setting-home_photos = Kuvia etusivulla
setting-essays_per_page = Esseitä sivulla
setting-hero_eyebrow = Etusivu: pieni teksti otsikon yläpuolella (tyhjä: ”{ hero-eyebrow }”, kullakin kielellä)
setting-hero_title = Etusivu: otsikko (tyhjä: sivuston otsikko; | aloittaa uuden rivin)
setting-tagline = Alatunniste: iskulause sivuston otsikon alla
setting-show_exif = Näytä EXIF-tiedot
setting-protect_images = Suojaa kuvat (ei tallennusta hiiren oikealla painikkeella eikä raahausta)
