# Default theme: interface texts in Greek (Fluent, https://projectfluent.org). See docs/I18N.md.
# Terminology: docs/GLOSSARY.md.
# A key missing in a language falls back to the default language of the site, then to English.

skip-to-content = Μετάβαση στο περιεχόμενο
nav-main = Κύρια πλοήγηση
nav-main-mobile = Κύρια πλοήγηση (κινητό)
nav-menu = Μενού
nav-languages = Γλώσσες
photos = Φωτογραφίες
photo-count = { $count ->
    [one] { $count } φωτογραφία
   *[other] { $count } φωτογραφίες
}
albums = Άλμπουμ
sub-albums = Υπο-άλμπουμ
essays = Δοκίμια
atom-feed = Ροή Atom

page-not-found = Η σελίδα δεν βρέθηκε
# 404 page: `|` in the title starts a new line.
not-found-title = Λίγο|εκτός κάδρου.
page-not-found-text = Η σελίδα που αναζητάτε μπορεί να έχει μετακινηθεί ή να μην υπάρχει πια. Υπάρχουν όμως πολλά ακόμη να ανακαλύψετε.
back-home = Επιστροφή στην αρχική
browse-albums = Περιηγηθείτε στα άλμπουμ

featured = Προτεινόμενα
latest-photos = Πρόσφατες φωτογραφίες
all-photos = Όλες οι φωτογραφίες
all-albums = Όλα τα άλμπουμ
all-essays = Όλα τα δοκίμια
no-public-content = Αυτός ο ιστότοπος δεν έχει ακόμη δημόσιο περιεχόμενο.
no-photos = Δεν υπάρχουν ακόμη φωτογραφίες.
no-albums = Δεν υπάρχουν ακόμη άλμπουμ.
no-essays = Δεν υπάρχουν ακόμη δοκίμια.
album-empty = Αυτό το άλμπουμ είναι κενό.

# Home and page headings (small labels above titles, links with an arrow icon).
hero-eyebrow = Ένα φωτογραφικό ημερολόγιο
explore-photos = Εξερευνήστε τις φωτογραφίες
see-all = Προβολή όλων
collections = Συλλογές
explore-albums = Εξερευνήστε τα άλμπουμ
journal = Ημερολόγιο
latest-essays = Από το ημερολόγιο
featured-eyebrow = Μια επιλογή
set-eyebrow = Μια φωτογραφική συλλογή
album-eyebrow = Ένα άλμπουμ
back-to-albums = Όλα τα άλμπουμ
back-to-photos = Όλες οι φωτογραφίες
tag = Ετικέτα
category = Κατηγορία
# $number: the count written with two digits ("02").
collection-count = { $count ->
    [one] { $number } συλλογή
   *[other] { $number } συλλογές
}

breadcrumb = Διαδρομή πλοήγησης
pagination = Σελιδοποίηση
previous = Προηγούμενη
next = Επόμενη

photo = Φωτογραφία
photo-previous = Προηγούμενη
photo-next = Επόμενη
in-the-album = Στο άλμπουμ
view-full = Προβολή σε πλήρες μέγεθος
close = Κλείσιμο
in-albums = Σε άλμπουμ
technical-data = Στοιχεία λήψης
exif-camera = Μηχανή
exif-lens = Φακός
exif-focal-length = Εστιακή απόσταση
exif-aperture = Διάφραγμα
exif-exposure = Ταχύτητα κλείστρου
exif-iso = ISO
download = Λήψη
download-original = Λήψη πρωτοτύπου
download-size = ({ $width } × { $height } px)
all-rights-reserved = Με επιφύλαξη παντός δικαιώματος

# Texts the server writes itself: page and feed titles (`site/mod.rs`, `site/seo.rs`).
default-site-title = Φωτογραφίες
title-page = { $title } — σελίδα { $page }
essay = Δοκίμιο
feed-essays = { $site } — δοκίμια

# Labels of the theme settings, in the administration (Site → Themes).
setting-header_brand = Κεφαλίδα και υποσέλιδο: τίτλος, λογότυπο ή και τα δύο (λογότυπο: Ιστότοπος → Δημοσίευση)
    .title = Τίτλος
    .logo = Λογότυπο
    .logo_title = Λογότυπο και τίτλος
setting-layout = Διάταξη πλέγματος
    .masonry = Μωσαϊκό
    .grid = Πλέγμα
setting-photos_per_page = Φωτογραφίες ανά σελίδα
setting-home_photos = Φωτογραφίες στην αρχική σελίδα
setting-essays_per_page = Δοκίμια ανά σελίδα
setting-hero_eyebrow = Αρχική: μικρή ετικέτα πάνω από τον τίτλο (κενό: «{ hero-eyebrow }», σε κάθε γλώσσα)
setting-hero_title = Αρχική: τίτλος (κενό: ο τίτλος του ιστότοπου· | ξεκινά νέα γραμμή)
setting-tagline = Υποσέλιδο: σύνθημα κάτω από τον τίτλο του ιστότοπου
setting-show_exif = Εμφάνιση δεδομένων EXIF
setting-protect_images = Προστασία εικόνων (χωρίς αποθήκευση με δεξί κλικ ή σύρσιμο)
