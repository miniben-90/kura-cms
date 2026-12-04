# Default theme: interface texts in Traditional Chinese (Fluent, https://projectfluent.org). See docs/I18N.md.
# Terminology: docs/GLOSSARY.md.
# A key missing in a language falls back to the default language of the site, then to English.

skip-to-content = 跳至內容
nav-main = 主導覽
nav-main-mobile = 主導覽（行動版）
nav-menu = 選單
nav-languages = 語言
photos = 照片
photo-count = { $count } 張照片
albums = 相簿
sub-albums = 子相簿
essays = 隨筆
atom-feed = Atom 訂閱源

page-not-found = 找不到頁面
# 404 page: `|` in the title starts a new line.
not-found-title = 有點|出畫了。
page-not-found-text = 您要找的頁面可能已移動或不再存在。這裡還有許多值得探索的內容。
back-home = 返回首頁
browse-albums = 瀏覽相簿

featured = 精選
latest-photos = 最新照片
all-photos = 全部照片
all-albums = 全部相簿
all-essays = 全部隨筆
no-public-content = 本站尚無公開內容。
no-photos = 尚無照片。
no-albums = 尚無相簿。
no-essays = 尚無隨筆。
album-empty = 此相簿是空的。

# Home and page headings (small labels above titles, links with an arrow icon).
hero-eyebrow = 攝影手記
explore-photos = 探索攝影作品
see-all = 查看全部
collections = 合集
explore-albums = 探索相簿
journal = 手記
latest-essays = 來自手記
featured-eyebrow = 選集
set-eyebrow = 攝影合集
album-eyebrow = 相簿
back-to-albums = 全部相簿
back-to-photos = 全部照片
tag = 標籤
category = 分類
# $number: the count written with two digits ("02").
collection-count = { $number } 個合集

breadcrumb = 導覽路徑
pagination = 分頁
previous = 上一頁
next = 下一頁

photo = 照片
photo-previous = 上一張
photo-next = 下一張
in-the-album = 相簿內瀏覽
view-full = 檢視大圖
close = 關閉
in-albums = 收錄相簿
technical-data = 拍攝參數
exif-camera = 相機
exif-lens = 鏡頭
exif-focal-length = 焦距
exif-aperture = 光圈
exif-exposure = 快門速度
exif-iso = ISO
download = 下載
download-original = 下載原圖
download-size = ({ $width } × { $height } px)
all-rights-reserved = 版權所有

# Texts the server writes itself: page and feed titles (`site/mod.rs`, `site/seo.rs`).
default-site-title = 攝影作品
title-page = { $title } — 第 { $page } 頁
essay = 隨筆
feed-essays = { $site } — 隨筆

# Labels of the theme settings, in the administration (Site → Themes).
setting-header_brand = 頁首和頁尾：標題、標誌或兩者（標誌：網站 → 網站發布）
    .title = 標題
    .logo = 標誌
    .logo_title = 標誌和標題
setting-layout = 網格版面
    .masonry = 瀑布流
    .grid = 網格
setting-photos_per_page = 每頁照片數
setting-home_photos = 首頁照片數
setting-essays_per_page = 每頁隨筆數
setting-hero_eyebrow = 首頁：標題上方的小標籤（留空：「{ hero-eyebrow }」，依各語言顯示）
setting-hero_title = 首頁：標題（留空：網站標題；| 表示換行）
setting-tagline = 頁尾：網站標題下方的標語
setting-show_exif = 顯示 EXIF 資料
setting-protect_images = 保護圖片（禁止右鍵儲存與拖曳）
