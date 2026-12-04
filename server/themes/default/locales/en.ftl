# Default theme: interface texts (Fluent, https://projectfluent.org). See docs/I18N.md.
# A key missing in a language falls back to the default language of the site, then to English.

skip-to-content = Skip to content
nav-main = Main navigation
nav-main-mobile = Main navigation (mobile)
nav-menu = Menu
nav-languages = Languages
photos = Photos
photo-count = { $count ->
    [one] { $count } photo
   *[other] { $count } photos
}
albums = Albums
sub-albums = Sub-albums
essays = Essays
atom-feed = Atom feed

page-not-found = Page not found
# 404 page: `|` in the title starts a new line.
not-found-title = A little out|of frame.
page-not-found-text = The page you’re looking for may have moved or no longer exists. There’s still plenty to explore.
back-home = Back to home
browse-albums = Browse albums

featured = Featured
latest-photos = Latest photos
all-photos = All photos
all-albums = All albums
all-essays = All essays
no-public-content = This site has no public content yet.
no-photos = No photos yet.
no-albums = No albums yet.
no-essays = No essays yet.
album-empty = This album is empty.

# Home and page headings (small labels above titles, links with an arrow icon).
hero-eyebrow = A photographic journal
explore-photos = Explore the photographs
see-all = See all
collections = Collections
explore-albums = Explore the albums
journal = Journal
latest-essays = From the journal
featured-eyebrow = A selection
set-eyebrow = A photographic collection
album-eyebrow = An album
back-to-albums = All albums
back-to-photos = All photos
tag = Tag
category = Category
# $number: the count written with two digits ("02").
collection-count = { $count ->
    [one] { $number } collection
   *[other] { $number } collections
}

breadcrumb = Breadcrumb
pagination = Pagination
# Pages of a list (pagination).
previous = Previous
next = Next

photo = Photo
# Previous / next photo of the album (photo page, full view); `previous` / `next` above are the pages of a list.
photo-previous = Previous
photo-next = Next
in-the-album = In the album
view-full = View full size
close = Close
in-albums = In albums
technical-data = Technical data
exif-camera = Camera
exif-lens = Lens
exif-focal-length = Focal length
exif-aperture = Aperture
exif-exposure = Exposure
exif-iso = ISO
download = Download
download-original = Download the original
download-size = ({ $width } × { $height } px)
all-rights-reserved = All rights reserved

# Texts the server writes itself: page and feed titles (`site/mod.rs`, `site/seo.rs`).
default-site-title = Photographs
title-page = { $title } — page { $page }
essay = Essay
feed-essays = { $site } — essays

# Labels of the theme settings (settings.schema.json), shown in the administration in its own language
# (Site → Themes; docs/THEMES.md, "Settings"): `setting-<key>`, the options of a select as attributes.
setting-header_brand = Header and footer: title, logo, or both (logo: Site → Site publication)
    .title = Title
    .logo = Logo
    .logo_title = Logo and title
setting-layout = Grid layout
    .masonry = Masonry
    .grid = Grid
setting-photos_per_page = Photos per page
setting-home_photos = Photos on the home page
setting-essays_per_page = Essays per page
setting-hero_eyebrow = Home: small label above the title (empty: “{ hero-eyebrow }”, in each language)
setting-hero_title = Home: title (empty: the site title; | starts a new line)
setting-tagline = Footer: tagline under the site title
setting-show_exif = Show EXIF data
setting-protect_images = Protect images (no right-click saving nor dragging)
