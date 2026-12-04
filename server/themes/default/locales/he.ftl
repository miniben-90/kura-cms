# Default theme: interface texts in Hebrew (Fluent, https://projectfluent.org). See docs/I18N.md.
# Terminology: docs/GLOSSARY.md.
# A key missing in a language falls back to the default language of the site, then to English.

skip-to-content = דילוג לתוכן
nav-main = ניווט ראשי
nav-main-mobile = ניווט ראשי (נייד)
nav-menu = תפריט
nav-languages = שפות
photos = תמונות
photo-count = { $count ->
    [one] תמונה אחת
    [two] שתי תמונות
   *[other] { $count } תמונות
}
albums = אלבומים
sub-albums = תת־אלבומים
essays = מאמרים
atom-feed = פיד Atom

page-not-found = הדף לא נמצא
# 404 page: `|` in the title starts a new line.
not-found-title = קצת|מחוץ לפריים.
page-not-found-text = ייתכן שהדף המבוקש הועבר או שאינו קיים עוד. יש עוד הרבה מה לגלות.
back-home = חזרה לדף הבית
browse-albums = עיון באלבומים

featured = נבחרים
latest-photos = תמונות אחרונות
all-photos = כל התמונות
all-albums = כל האלבומים
all-essays = כל המאמרים
no-public-content = עדיין אין באתר תוכן ציבורי.
no-photos = עדיין אין תמונות.
no-albums = עדיין אין אלבומים.
no-essays = עדיין אין מאמרים.
album-empty = האלבום ריק.

# Home and page headings (small labels above titles, links with an arrow icon).
hero-eyebrow = יומן צילומי
explore-photos = לגלות את הצילומים
see-all = הצגת הכול
collections = אוספים
explore-albums = לגלות את האלבומים
journal = יומן
latest-essays = מתוך היומן
featured-eyebrow = מבחר
set-eyebrow = אוסף צילומים
album-eyebrow = אלבום
back-to-albums = כל האלבומים
back-to-photos = כל התמונות
tag = תגית
category = קטגוריה
# $number: the count written with two digits ("02").
collection-count = { $count ->
    [one] אוסף אחד
    [two] שני אוספים
   *[other] { $number } אוספים
}

breadcrumb = פירורי לחם
pagination = עימוד
previous = הקודם
next = הבא

photo = תמונה
photo-previous = הקודמת
photo-next = הבאה
in-the-album = באלבום
view-full = הצגה בגודל מלא
close = סגירה
in-albums = באלבומים
technical-data = נתוני צילום
exif-camera = מצלמה
exif-lens = עדשה
exif-focal-length = אורך מוקד
exif-aperture = צמצם
exif-exposure = מהירות תריס
exif-iso = ISO
download = הורדה
download-original = הורדת המקור
# Invisible U+2066 … U+2069 around the size: it stays left to right ("683 × 1024 px") inside right-to-left text.
download-size = (⁦{ $width } × { $height } px⁩)
all-rights-reserved = כל הזכויות שמורות

# Texts the server writes itself: page and feed titles (`site/mod.rs`, `site/seo.rs`).
default-site-title = צילומים
title-page = { $title } — עמוד { $page }
essay = מאמר
feed-essays = { $site } — מאמרים

# Labels of the theme settings, in the administration (Site → Themes).
setting-header_brand = כותרת עליונה ותחתונה: שם, לוגו או שניהם (לוגו: אתר ← פרסום האתר)
    .title = שם
    .logo = לוגו
    .logo_title = לוגו ושם
setting-layout = פריסת רשת
    .masonry = פסיפס
    .grid = רשת
setting-photos_per_page = תמונות בכל עמוד
setting-home_photos = תמונות בעמוד הבית
setting-essays_per_page = מאמרים בכל עמוד
setting-hero_eyebrow = עמוד הבית: תווית קטנה מעל הכותרת (ריק: „{ hero-eyebrow }”, בכל שפה)
setting-hero_title = עמוד הבית: כותרת (ריק: שם האתר; | מתחיל שורה חדשה)
setting-tagline = כותרת תחתונה: סלוגן מתחת לשם האתר
setting-show_exif = הצגת נתוני EXIF
setting-protect_images = הגנה על התמונות (ללא שמירה בלחיצה ימנית וללא גרירה)
