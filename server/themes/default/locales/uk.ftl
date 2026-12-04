# Default theme: interface texts in Ukrainian (Fluent, https://projectfluent.org). See docs/I18N.md.
# Terminology: docs/GLOSSARY.md.
# A key missing in a language falls back to the default language of the site, then to English.

skip-to-content = Перейти до вмісту
nav-main = Основна навігація
nav-main-mobile = Основна навігація (мобільна версія)
nav-menu = Меню
nav-languages = Мови
photos = Фотографії
photo-count = { $count ->
    [one] { $count } фотографія
    [few] { $count } фотографії
    [many] { $count } фотографій
   *[other] { $count } фотографії
}
albums = Альбоми
sub-albums = Вкладені альбоми
essays = Есеї
atom-feed = Стрічка Atom

page-not-found = Сторінку не знайдено
# 404 page: `|` in the title starts a new line.
not-found-title = Трохи|за кадром.
page-not-found-text = Можливо, сторінку, яку ви шукаєте, переміщено або вона більше не існує. Тут ще багато цікавого.
back-home = На головну
browse-albums = Переглянути альбоми

featured = Вибране
latest-photos = Останні фотографії
all-photos = Усі фотографії
all-albums = Усі альбоми
all-essays = Усі есеї
no-public-content = На цьому сайті ще немає загальнодоступних матеріалів.
no-photos = Ще немає фотографій.
no-albums = Ще немає альбомів.
no-essays = Ще немає есеїв.
album-empty = Цей альбом порожній.

# Home and page headings (small labels above titles, links with an arrow icon).
hero-eyebrow = Фотощоденник
explore-photos = Переглянути фотографії
see-all = Переглянути все
collections = Колекції
explore-albums = Переглянути альбоми
journal = Щоденник
latest-essays = Зі щоденника
featured-eyebrow = Добірка
set-eyebrow = Фотоколекція
album-eyebrow = Альбом
back-to-albums = Усі альбоми
back-to-photos = Усі фотографії
tag = Тег
category = Категорія
# $number: the count written with two digits ("02").
collection-count = { $count ->
    [one] { $number } колекція
    [few] { $number } колекції
    [many] { $number } колекцій
   *[other] { $number } колекції
}

breadcrumb = Навігаційний ланцюжок
pagination = Пагінація
previous = Попередня
next = Наступна

photo = Фотографія
photo-previous = Попередня
photo-next = Наступна
in-the-album = В альбомі
view-full = Відкрити в повному розмірі
close = Закрити
in-albums = В альбомах
technical-data = Параметри зйомки
exif-camera = Камера
exif-lens = Об’єктив
exif-focal-length = Фокусна відстань
exif-aperture = Діафрагма
exif-exposure = Витримка
exif-iso = ISO
download = Завантажити
download-original = Завантажити оригінал
download-size = ({ $width } × { $height } px)
all-rights-reserved = Усі права захищено

# Texts the server writes itself: page and feed titles (`site/mod.rs`, `site/seo.rs`).
default-site-title = Фотографії
title-page = { $title } — сторінка { $page }
essay = Есей
feed-essays = { $site } — есеї

# Labels of the theme settings, in the administration (Site → Themes).
setting-header_brand = Шапка й нижній колонтитул: назва, логотип або обидва (логотип: Сайт → Публікація сайту)
    .title = Назва
    .logo = Логотип
    .logo_title = Логотип і назва
setting-layout = Розкладка сітки
    .masonry = Мозаїка
    .grid = Сітка
setting-photos_per_page = Фотографій на сторінці
setting-home_photos = Фотографій на головній сторінці
setting-essays_per_page = Есеїв на сторінці
setting-hero_eyebrow = Головна: невеликий напис над заголовком (порожньо: «{ hero-eyebrow }», кожною мовою)
setting-hero_title = Головна: заголовок (порожньо: назва сайту; | починає новий рядок)
setting-tagline = Нижній колонтитул: гасло під назвою сайту
setting-show_exif = Показувати дані EXIF
setting-protect_images = Захищати зображення (без збереження правою кнопкою та перетягування)
