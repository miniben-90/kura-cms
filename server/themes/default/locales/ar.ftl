# Default theme: interface texts in Arabic (Fluent, https://projectfluent.org). See docs/I18N.md.
# Terminology: docs/GLOSSARY.md.
# A key missing in a language falls back to the default language of the site, then to English.

skip-to-content = انتقل إلى المحتوى
nav-main = التنقل الرئيسي
nav-main-mobile = التنقل الرئيسي (الجوال)
nav-menu = القائمة
nav-languages = اللغات
photos = الصور
photo-count = { $count ->
    [zero] لا صور
    [one] صورة واحدة
    [two] صورتان
    [few] { $count } صور
    [many] { $count } صورة
   *[other] { $count } صورة
}
albums = الألبومات
sub-albums = ألبومات فرعية
essays = المقالات
atom-feed = موجز Atom

page-not-found = الصفحة غير موجودة
# 404 page: `|` in the title starts a new line.
not-found-title = خارج الكادر|قليلًا.
page-not-found-text = ربما نُقلت الصفحة المطلوبة أو لم تعد موجودة. لا يزال هناك الكثير لاستكشافه.
back-home = العودة إلى الصفحة الرئيسية
browse-albums = تصفّح الألبومات

featured = مختارات
latest-photos = أحدث الصور
all-photos = كل الصور
all-albums = كل الألبومات
all-essays = كل المقالات
no-public-content = لا يحتوي هذا الموقع على محتوى عام بعد.
no-photos = لا توجد صور بعد.
no-albums = لا توجد ألبومات بعد.
no-essays = لا توجد مقالات بعد.
album-empty = هذا الألبوم فارغ.

# Home and page headings (small labels above titles, links with an arrow icon).
hero-eyebrow = يوميات فوتوغرافية
explore-photos = استكشاف الصور
see-all = عرض الكل
collections = المجموعات
explore-albums = استكشاف الألبومات
journal = اليوميات
latest-essays = من اليوميات
featured-eyebrow = تشكيلة مختارة
set-eyebrow = مجموعة فوتوغرافية
album-eyebrow = ألبوم
back-to-albums = كل الألبومات
back-to-photos = كل الصور
tag = وسم
category = تصنيف
# $number: the count written with two digits ("02").
collection-count = { $count ->
    [zero] لا مجموعات
    [one] مجموعة واحدة
    [two] مجموعتان
    [few] { $number } مجموعات
   *[other] { $number } مجموعة
}

breadcrumb = مسار التنقل
pagination = ترقيم الصفحات
previous = السابقة
next = التالية

photo = صورة
photo-previous = السابقة
photo-next = التالية
in-the-album = في الألبوم
view-full = عرض بالحجم الكامل
close = إغلاق
in-albums = في الألبومات
technical-data = بيانات التصوير
exif-camera = الكاميرا
exif-lens = العدسة
exif-focal-length = البعد البؤري
exif-aperture = فتحة العدسة
exif-exposure = سرعة الغالق
exif-iso = ISO
download = تنزيل
download-original = تنزيل الأصل
# Invisible U+2066 … U+2069 around the size: it stays left to right ("683 × 1024 px") inside right-to-left text.
download-size = (⁦{ $width } × { $height } px⁩)
all-rights-reserved = جميع الحقوق محفوظة

# Texts the server writes itself: page and feed titles (`site/mod.rs`, `site/seo.rs`).
default-site-title = صور فوتوغرافية
title-page = { $title } — الصفحة { $page }
essay = مقالة
feed-essays = { $site } — المقالات

# Labels of the theme settings, in the administration (Site → Themes).
setting-header_brand = الترويسة والتذييل: العنوان أو الشعار أو كلاهما (الشعار: الموقع ← نشر الموقع)
    .title = العنوان
    .logo = الشعار
    .logo_title = الشعار والعنوان
setting-layout = تخطيط الشبكة
    .masonry = فسيفساء
    .grid = شبكة
setting-photos_per_page = عدد الصور في الصفحة
setting-home_photos = عدد الصور في الصفحة الرئيسية
setting-essays_per_page = عدد المقالات في الصفحة
setting-hero_eyebrow = الصفحة الرئيسية: تسمية صغيرة فوق العنوان (فارغ: «{ hero-eyebrow }»، بكل لغة)
setting-hero_title = الصفحة الرئيسية: العنوان (فارغ: عنوان الموقع؛ | يبدأ سطرًا جديدًا)
setting-tagline = التذييل: شعار تحت عنوان الموقع
setting-show_exif = عرض بيانات EXIF
setting-protect_images = حماية الصور (منع الحفظ بالنقر بزر الفأرة الأيمن والسحب)
