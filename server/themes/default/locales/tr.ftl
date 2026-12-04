# Default theme: interface texts in Turkish (Fluent, https://projectfluent.org). See docs/I18N.md.
# Terminology: docs/GLOSSARY.md.
# A key missing in a language falls back to the default language of the site, then to English.

skip-to-content = İçeriğe atla
nav-main = Ana gezinme
nav-main-mobile = Ana gezinme (mobil)
nav-menu = Menü
nav-languages = Diller
photos = Fotoğraflar
photo-count = { $count ->
    [one] { $count } fotoğraf
   *[other] { $count } fotoğraf
}
albums = Albümler
sub-albums = Alt albümler
essays = Denemeler
atom-feed = Atom beslemesi

page-not-found = Sayfa bulunamadı
# 404 page: `|` in the title starts a new line.
not-found-title = Biraz|kadraj dışında.
page-not-found-text = Aradığınız sayfa taşınmış ya da artık mevcut olmayabilir. Yine de keşfedilecek çok şey var.
back-home = Ana sayfaya dön
browse-albums = Albümlere göz atın

featured = Öne çıkanlar
latest-photos = Son fotoğraflar
all-photos = Tüm fotoğraflar
all-albums = Tüm albümler
all-essays = Tüm denemeler
no-public-content = Bu sitede henüz herkese açık içerik yok.
no-photos = Henüz fotoğraf yok.
no-albums = Henüz albüm yok.
no-essays = Henüz deneme yok.
album-empty = Bu albüm boş.

# Home and page headings (small labels above titles, links with an arrow icon).
hero-eyebrow = Bir fotoğraf günlüğü
explore-photos = Fotoğrafları keşfedin
see-all = Tümünü gör
collections = Koleksiyonlar
explore-albums = Albümleri keşfedin
journal = Günlük
latest-essays = Günlükten
featured-eyebrow = Bir seçki
set-eyebrow = Bir fotoğraf koleksiyonu
album-eyebrow = Bir albüm
back-to-albums = Tüm albümler
back-to-photos = Tüm fotoğraflar
tag = Etiket
category = Kategori
# $number: the count written with two digits ("02").
collection-count = { $count ->
    [one] { $number } koleksiyon
   *[other] { $number } koleksiyon
}

breadcrumb = Sayfa yolu
pagination = Sayfalama
previous = Önceki
next = Sonraki

photo = Fotoğraf
photo-previous = Önceki
photo-next = Sonraki
in-the-album = Albümde
view-full = Tam boyutta görüntüle
close = Kapat
in-albums = Albümlerde
technical-data = Çekim bilgileri
exif-camera = Fotoğraf makinesi
exif-lens = Objektif
exif-focal-length = Odak uzaklığı
exif-aperture = Diyafram
exif-exposure = Enstantane
exif-iso = ISO
download = İndir
download-original = Orijinali indir
download-size = ({ $width } × { $height } px)
all-rights-reserved = Tüm hakları saklıdır

# Texts the server writes itself: page and feed titles (`site/mod.rs`, `site/seo.rs`).
default-site-title = Fotoğraflar
title-page = { $title } — sayfa { $page }
essay = Deneme
feed-essays = { $site } — denemeler

# Labels of the theme settings, in the administration (Site → Themes).
setting-header_brand = Üst ve alt bilgi: başlık, logo veya ikisi (logo: Site → Site yayını)
    .title = Başlık
    .logo = Logo
    .logo_title = Logo ve başlık
setting-layout = Izgara düzeni
    .masonry = Mozaik
    .grid = Izgara
setting-photos_per_page = Sayfa başına fotoğraf
setting-home_photos = Ana sayfadaki fotoğraflar
setting-essays_per_page = Sayfa başına deneme
setting-hero_eyebrow = Ana sayfa: başlığın üstündeki küçük etiket (boş: “{ hero-eyebrow }”, her dilde)
setting-hero_title = Ana sayfa: başlık (boş: sitenin başlığı; | yeni bir satır başlatır)
setting-tagline = Alt bilgi: site başlığının altındaki slogan
setting-show_exif = EXIF verilerini göster
setting-protect_images = Görselleri koru (sağ tıklayarak kaydetme ve sürükleme yok)
