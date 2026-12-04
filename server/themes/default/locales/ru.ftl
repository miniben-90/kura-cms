# Default theme: interface texts in Russian (Fluent, https://projectfluent.org). See docs/I18N.md.
# Terminology: docs/GLOSSARY.md.
# A key missing in a language falls back to the default language of the site, then to English.

skip-to-content = Перейти к содержимому
nav-main = Основная навигация
nav-main-mobile = Основная навигация (мобильная версия)
nav-menu = Меню
nav-languages = Языки
photos = Фотографии
photo-count = { $count ->
    [one] { $count } фотография
    [few] { $count } фотографии
    [many] { $count } фотографий
   *[other] { $count } фотографии
}
albums = Альбомы
sub-albums = Вложенные альбомы
essays = Эссе
atom-feed = Лента Atom

page-not-found = Страница не найдена
# 404 page: `|` in the title starts a new line.
not-found-title = Немного|за кадром.
page-not-found-text = Возможно, страница, которую вы ищете, была перемещена или больше не существует. Здесь ещё много интересного.
back-home = На главную
browse-albums = Смотреть альбомы

featured = Избранное
latest-photos = Последние фотографии
all-photos = Все фотографии
all-albums = Все альбомы
all-essays = Все эссе
no-public-content = На этом сайте пока нет общедоступных материалов.
no-photos = Пока нет фотографий.
no-albums = Пока нет альбомов.
no-essays = Пока нет эссе.
album-empty = Этот альбом пуст.

# Home and page headings (small labels above titles, links with an arrow icon).
hero-eyebrow = Фотодневник
explore-photos = Смотреть фотографии
see-all = Смотреть все
collections = Коллекции
explore-albums = Смотреть альбомы
journal = Дневник
latest-essays = Из дневника
featured-eyebrow = Подборка
set-eyebrow = Фотоколлекция
album-eyebrow = Альбом
back-to-albums = Все альбомы
back-to-photos = Все фотографии
tag = Тег
category = Категория
# $number: the count written with two digits ("02").
collection-count = { $count ->
    [one] { $number } коллекция
    [few] { $number } коллекции
    [many] { $number } коллекций
   *[other] { $number } коллекции
}

breadcrumb = Навигационная цепочка
pagination = Постраничная навигация
previous = Предыдущая
next = Следующая

photo = Фотография
photo-previous = Предыдущая
photo-next = Следующая
in-the-album = В альбоме
view-full = Открыть в полном размере
close = Закрыть
in-albums = В альбомах
technical-data = Параметры съёмки
exif-camera = Камера
exif-lens = Объектив
exif-focal-length = Фокусное расстояние
exif-aperture = Диафрагма
exif-exposure = Выдержка
exif-iso = ISO
download = Скачать
download-original = Скачать оригинал
download-size = ({ $width } × { $height } px)
all-rights-reserved = Все права защищены

# Texts the server writes itself: page and feed titles (`site/mod.rs`, `site/seo.rs`).
default-site-title = Фотографии
title-page = { $title } — страница { $page }
essay = Эссе
feed-essays = { $site } — эссе

# Labels of the theme settings, in the administration (Site → Themes).
setting-header_brand = Шапка и подвал: название, логотип или оба (логотип: Сайт → Публикация сайта)
    .title = Название
    .logo = Логотип
    .logo_title = Логотип и название
setting-layout = Раскладка сетки
    .masonry = Мозаика
    .grid = Сетка
setting-photos_per_page = Фотографий на странице
setting-home_photos = Фотографий на главной странице
setting-essays_per_page = Эссе на странице
setting-hero_eyebrow = Главная: небольшая надпись над заголовком (пусто: «{ hero-eyebrow }», на каждом языке)
setting-hero_title = Главная: заголовок (пусто: название сайта; | начинает новую строку)
setting-tagline = Подвал: девиз под названием сайта
setting-show_exif = Показывать данные EXIF
setting-protect_images = Защищать изображения (без сохранения правой кнопкой и перетаскивания)
