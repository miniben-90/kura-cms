# Default theme: interface texts in Simplified Chinese (Fluent, https://projectfluent.org). See docs/I18N.md.
# Terminology: docs/GLOSSARY.md.
# A key missing in a language falls back to the default language of the site, then to English.

skip-to-content = 跳到内容
nav-main = 主导航
nav-main-mobile = 主导航（移动端）
nav-menu = 菜单
nav-languages = 语言
photos = 照片
photo-count = { $count } 张照片
albums = 相册
sub-albums = 子相册
essays = 随笔
atom-feed = Atom 订阅源

page-not-found = 找不到页面
# 404 page: `|` in the title starts a new line.
not-found-title = 有点|出画了。
page-not-found-text = 您要找的页面可能已移动或不再存在。这里还有很多值得探索的内容。
back-home = 返回首页
browse-albums = 浏览相册

featured = 精选
latest-photos = 最新照片
all-photos = 全部照片
all-albums = 全部相册
all-essays = 全部随笔
no-public-content = 本站暂无公开内容。
no-photos = 暂无照片。
no-albums = 暂无相册。
no-essays = 暂无随笔。
album-empty = 此相册为空。

# Home and page headings (small labels above titles, links with an arrow icon).
hero-eyebrow = 摄影手记
explore-photos = 探索摄影作品
see-all = 查看全部
collections = 合集
explore-albums = 探索相册
journal = 手记
latest-essays = 来自手记
featured-eyebrow = 选集
set-eyebrow = 摄影合集
album-eyebrow = 相册
back-to-albums = 全部相册
back-to-photos = 全部照片
tag = 标签
category = 分类
# $number: the count written with two digits ("02").
collection-count = { $number } 个合集

breadcrumb = 面包屑导航
pagination = 分页
previous = 上一页
next = 下一页

photo = 照片
photo-previous = 上一张
photo-next = 下一张
in-the-album = 相册内浏览
view-full = 查看大图
close = 关闭
in-albums = 收录相册
technical-data = 拍摄参数
exif-camera = 相机
exif-lens = 镜头
exif-focal-length = 焦距
exif-aperture = 光圈
exif-exposure = 快门速度
exif-iso = ISO
download = 下载
download-original = 下载原图
download-size = ({ $width } × { $height } px)
all-rights-reserved = 版权所有

# Texts the server writes itself: page and feed titles (`site/mod.rs`, `site/seo.rs`).
default-site-title = 摄影作品
title-page = { $title } — 第 { $page } 页
essay = 随笔
feed-essays = { $site } — 随笔

# Labels of the theme settings, in the administration (Site → Themes).
setting-header_brand = 页眉和页脚：标题、标志或两者（标志：网站 → 网站发布）
    .title = 标题
    .logo = 标志
    .logo_title = 标志和标题
setting-layout = 网格布局
    .masonry = 瀑布流
    .grid = 网格
setting-photos_per_page = 每页照片数
setting-home_photos = 首页照片数
setting-essays_per_page = 每页随笔数
setting-hero_eyebrow = 首页：标题上方的小标签（留空：“{ hero-eyebrow }”，按各语言显示）
setting-hero_title = 首页：标题（留空：网站标题；| 表示换行）
setting-tagline = 页脚：网站标题下方的标语
setting-show_exif = 显示 EXIF 数据
setting-protect_images = 保护图片（禁止右键保存和拖动）
