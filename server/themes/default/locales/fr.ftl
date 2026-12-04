# Default theme: interface texts in French (Fluent). See docs/I18N.md.

skip-to-content = Aller au contenu
nav-main = Navigation principale
nav-main-mobile = Navigation principale (mobile)
nav-menu = Menu
nav-languages = Langues
photos = Photos
photo-count = { $count ->
    [one] { $count } photo
   *[other] { $count } photos
}
albums = Albums
sub-albums = Sous-albums
essays = Essais
atom-feed = Flux Atom

page-not-found = Page introuvable
# 404 page: `|` in the title starts a new line.
not-found-title = Un peu|hors du cadre.
page-not-found-text = La page que vous cherchez a peut-être été déplacée ou n’existe plus. Il reste bien des choses à découvrir.
back-home = Retour à l’accueil
browse-albums = Parcourir les albums

featured = À la une
latest-photos = Dernières photos
all-photos = Toutes les photos
all-albums = Tous les albums
all-essays = Tous les essais
no-public-content = Ce site n’a pas encore de contenu public.
no-photos = Aucune photo pour l’instant.
no-albums = Aucun album pour l’instant.
no-essays = Aucun essai pour l’instant.
album-empty = Cet album est vide.

hero-eyebrow = Un journal photographique
explore-photos = Explorer les photographies
see-all = Tout voir
collections = Collections
explore-albums = Explorer les albums
journal = Journal
latest-essays = Dans le journal
featured-eyebrow = Une sélection
set-eyebrow = Une collection photographique
album-eyebrow = Un album
back-to-albums = Tous les albums
back-to-photos = Toutes les photos
tag = Mot-clé
category = Catégorie
collection-count = { $count ->
    [one] { $number } collection
   *[other] { $number } collections
}

breadcrumb = Fil d’Ariane
pagination = Pagination
previous = Précédente
next = Suivante

photo = Photo
photo-previous = Précédente
photo-next = Suivante
in-the-album = Dans l’album
view-full = Voir en grand
close = Fermer
in-albums = Dans les albums
technical-data = Données techniques
exif-camera = Appareil
exif-lens = Objectif
exif-focal-length = Focale
exif-aperture = Ouverture
exif-exposure = Temps de pose
exif-iso = ISO
download = Télécharger
download-original = Télécharger l’original
download-size = ({ $width } × { $height } px)
all-rights-reserved = Tous droits réservés

# Texts the server writes itself: page and feed titles (`site/mod.rs`, `site/seo.rs`).
default-site-title = Photographies
title-page = { $title } — page { $page }
essay = Essai
feed-essays = { $site } — essais

# Labels of the theme settings, in the administration (Site → Themes).
setting-header_brand = En-tête et pied de page : titre, logo ou les deux (logo : Site → Publication du site)
    .title = Titre
    .logo = Logo
    .logo_title = Logo et titre
setting-layout = Disposition de la grille
    .masonry = Mosaïque
    .grid = Grille
setting-photos_per_page = Photos par page
setting-home_photos = Photos sur la page d’accueil
setting-essays_per_page = Essais par page
setting-hero_eyebrow = Accueil : petit libellé au-dessus du titre (vide : « { hero-eyebrow } », dans chaque langue)
setting-hero_title = Accueil : titre (vide : le titre du site ; | passe à la ligne)
setting-tagline = Pied de page : phrase sous le titre du site
setting-show_exif = Afficher les données EXIF
setting-protect_images = Protéger les images (ni enregistrement par clic droit ni glisser-déposer)
