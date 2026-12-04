# Default theme: interface texts in Polish (Fluent, https://projectfluent.org). See docs/I18N.md.
# Terminology: docs/GLOSSARY.md.
# A key missing in a language falls back to the default language of the site, then to English.

skip-to-content = Przejdź do treści
nav-main = Nawigacja główna
nav-main-mobile = Nawigacja główna (wersja mobilna)
nav-menu = Menu
nav-languages = Języki
photos = Zdjęcia
photo-count = { $count ->
    [one] { $count } zdjęcie
    [few] { $count } zdjęcia
    [many] { $count } zdjęć
   *[other] { $count } zdjęcia
}
albums = Albumy
sub-albums = Podalbumy
essays = Eseje
atom-feed = Kanał Atom

page-not-found = Nie znaleziono strony
# 404 page: `|` in the title starts a new line.
not-found-title = Trochę|poza kadrem.
page-not-found-text = Szukana strona mogła zostać przeniesiona lub już nie istnieje. Wciąż jest tu wiele do odkrycia.
back-home = Wróć na stronę główną
browse-albums = Przeglądaj albumy

featured = Wyróżnione
latest-photos = Najnowsze zdjęcia
all-photos = Wszystkie zdjęcia
all-albums = Wszystkie albumy
all-essays = Wszystkie eseje
no-public-content = Ta witryna nie ma jeszcze publicznych treści.
no-photos = Nie ma jeszcze zdjęć.
no-albums = Nie ma jeszcze albumów.
no-essays = Nie ma jeszcze esejów.
album-empty = Ten album jest pusty.

# Home and page headings (small labels above titles, links with an arrow icon).
hero-eyebrow = Dziennik fotograficzny
explore-photos = Odkrywaj fotografie
see-all = Zobacz wszystkie
collections = Kolekcje
explore-albums = Odkrywaj albumy
journal = Dziennik
latest-essays = Z dziennika
featured-eyebrow = Wybór
set-eyebrow = Kolekcja fotograficzna
album-eyebrow = Album
back-to-albums = Wszystkie albumy
back-to-photos = Wszystkie zdjęcia
tag = Tag
category = Kategoria
# $number: the count written with two digits ("02").
collection-count = { $count ->
    [one] { $number } kolekcja
    [few] { $number } kolekcje
    [many] { $number } kolekcji
   *[other] { $number } kolekcji
}

breadcrumb = Ścieżka nawigacji
pagination = Paginacja
previous = Poprzednia
next = Następna

photo = Zdjęcie
photo-previous = Poprzednie
photo-next = Następne
in-the-album = W albumie
view-full = Pokaż w pełnym rozmiarze
close = Zamknij
in-albums = W albumach
technical-data = Dane techniczne
exif-camera = Aparat
exif-lens = Obiektyw
exif-focal-length = Ogniskowa
exif-aperture = Przysłona
exif-exposure = Czas naświetlania
exif-iso = ISO
download = Pobierz
download-original = Pobierz oryginał
download-size = ({ $width } × { $height } px)
all-rights-reserved = Wszelkie prawa zastrzeżone

# Texts the server writes itself: page and feed titles (`site/mod.rs`, `site/seo.rs`).
default-site-title = Fotografie
title-page = { $title } — strona { $page }
essay = Esej
feed-essays = { $site } — eseje

# Labels of the theme settings, in the administration (Site → Themes).
setting-header_brand = Nagłówek i stopka: tytuł, logo lub oba (logo: Witryna → Publikacja witryny)
    .title = Tytuł
    .logo = Logo
    .logo_title = Logo i tytuł
setting-layout = Układ siatki
    .masonry = Mozaika
    .grid = Siatka
setting-photos_per_page = Zdjęcia na stronę
setting-home_photos = Zdjęcia na stronie głównej
setting-essays_per_page = Eseje na stronę
setting-hero_eyebrow = Strona główna: mały napis nad tytułem (puste: „{ hero-eyebrow }”, w każdym języku)
setting-hero_title = Strona główna: tytuł (puste: tytuł witryny; | zaczyna nowy wiersz)
setting-tagline = Stopka: hasło pod tytułem witryny
setting-show_exif = Pokaż dane EXIF
setting-protect_images = Chroń obrazy (bez zapisywania prawym przyciskiem i przeciągania)
