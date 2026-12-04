# Default theme: interface texts in Spanish (Fluent, https://projectfluent.org). See docs/I18N.md.
# Terminology: docs/GLOSSARY.md.
# A key missing in a language falls back to the default language of the site, then to English.

skip-to-content = Saltar al contenido
nav-main = Navegación principal
nav-main-mobile = Navegación principal (móvil)
nav-menu = Menú
nav-languages = Idiomas
photos = Fotos
photo-count = { $count ->
    [one] { $count } foto
   *[other] { $count } fotos
}
albums = Álbumes
sub-albums = Subálbumes
essays = Ensayos
atom-feed = Canal Atom

page-not-found = Página no encontrada
# 404 page: `|` in the title starts a new line.
not-found-title = Un poco|fuera de cuadro.
page-not-found-text = Es posible que la página que buscas se haya movido o ya no exista. Aún queda mucho por descubrir.
back-home = Volver al inicio
browse-albums = Ver los álbumes

featured = Destacados
latest-photos = Últimas fotos
all-photos = Todas las fotos
all-albums = Todos los álbumes
all-essays = Todos los ensayos
no-public-content = Este sitio aún no tiene contenido público.
no-photos = Aún no hay fotos.
no-albums = Aún no hay álbumes.
no-essays = Aún no hay ensayos.
album-empty = Este álbum está vacío.

# Home and page headings (small labels above titles, links with an arrow icon).
hero-eyebrow = Un diario fotográfico
explore-photos = Explorar las fotografías
see-all = Ver todo
collections = Colecciones
explore-albums = Explorar los álbumes
journal = Diario
latest-essays = Del diario
featured-eyebrow = Una selección
set-eyebrow = Una colección fotográfica
album-eyebrow = Un álbum
back-to-albums = Todos los álbumes
back-to-photos = Todas las fotos
tag = Etiqueta
category = Categoría
# $number: the count written with two digits ("02").
collection-count = { $count ->
    [one] { $number } colección
   *[other] { $number } colecciones
}

breadcrumb = Ruta de navegación
pagination = Paginación
previous = Anterior
next = Siguiente

photo = Foto
photo-previous = Anterior
photo-next = Siguiente
in-the-album = En el álbum
view-full = Ver a tamaño completo
close = Cerrar
in-albums = En los álbumes
technical-data = Datos técnicos
exif-camera = Cámara
exif-lens = Objetivo
exif-focal-length = Distancia focal
exif-aperture = Apertura
exif-exposure = Velocidad de obturación
exif-iso = ISO
download = Descargar
download-original = Descargar el original
download-size = ({ $width } × { $height } px)
all-rights-reserved = Todos los derechos reservados

# Texts the server writes itself: page and feed titles (`site/mod.rs`, `site/seo.rs`).
default-site-title = Fotografías
title-page = { $title } — página { $page }
essay = Ensayo
feed-essays = { $site } — ensayos

# Labels of the theme settings, in the administration (Site → Themes).
setting-header_brand = Encabezado y pie: título, logotipo o ambos (logotipo: Sitio → Publicación del sitio)
    .title = Título
    .logo = Logotipo
    .logo_title = Logotipo y título
setting-layout = Disposición de la cuadrícula
    .masonry = Mosaico
    .grid = Cuadrícula
setting-photos_per_page = Fotos por página
setting-home_photos = Fotos en la página de inicio
setting-essays_per_page = Ensayos por página
setting-hero_eyebrow = Inicio: pequeña etiqueta sobre el título (vacía: «{ hero-eyebrow }», en cada idioma)
setting-hero_title = Inicio: título (vacío: el título del sitio; | empieza una línea nueva)
setting-tagline = Pie de página: lema bajo el título del sitio
setting-show_exif = Mostrar los datos EXIF
setting-protect_images = Proteger las imágenes (sin guardar con clic derecho ni arrastrar)
