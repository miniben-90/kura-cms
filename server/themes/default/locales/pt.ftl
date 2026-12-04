# Default theme: interface texts in Portuguese (Brazil, base of every Portuguese variant) (Fluent, https://projectfluent.org). See docs/I18N.md.
# Terminology: docs/GLOSSARY.md.
# A key missing in a language falls back to the default language of the site, then to English.

skip-to-content = Pular para o conteúdo
nav-main = Navegação principal
nav-main-mobile = Navegação principal (celular)
nav-menu = Menu
nav-languages = Idiomas
photos = Fotos
photo-count = { $count ->
    [one] { $count } foto
   *[other] { $count } fotos
}
albums = Álbuns
sub-albums = Subálbuns
essays = Artigos
atom-feed = Feed Atom

page-not-found = Página não encontrada
# 404 page: `|` in the title starts a new line.
not-found-title = Um pouco|fora de quadro.
page-not-found-text = A página que você procura pode ter sido movida ou não existe mais. Ainda há muito para descobrir.
back-home = Voltar para o início
browse-albums = Ver os álbuns

featured = Destaques
latest-photos = Últimas fotos
all-photos = Todas as fotos
all-albums = Todos os álbuns
all-essays = Todos os artigos
no-public-content = Este site ainda não tem conteúdo público.
no-photos = Nenhuma foto ainda.
no-albums = Nenhum álbum ainda.
no-essays = Nenhum artigo ainda.
album-empty = Este álbum está vazio.

# Home and page headings (small labels above titles, links with an arrow icon).
hero-eyebrow = Um diário fotográfico
explore-photos = Explorar as fotografias
see-all = Ver tudo
collections = Coleções
explore-albums = Explorar os álbuns
journal = Diário
latest-essays = Do diário
featured-eyebrow = Uma seleção
set-eyebrow = Uma coleção fotográfica
album-eyebrow = Um álbum
back-to-albums = Todos os álbuns
back-to-photos = Todas as fotos
tag = Tag
category = Categoria
# $number: the count written with two digits ("02").
collection-count = { $count ->
    [one] { $number } coleção
   *[other] { $number } coleções
}

breadcrumb = Trilha de navegação
pagination = Paginação
previous = Anterior
next = Próxima

photo = Foto
photo-previous = Anterior
photo-next = Próxima
in-the-album = No álbum
view-full = Ver em tamanho grande
close = Fechar
in-albums = Nos álbuns
technical-data = Dados técnicos
exif-camera = Câmera
exif-lens = Lente
exif-focal-length = Distância focal
exif-aperture = Abertura
exif-exposure = Velocidade do obturador
exif-iso = ISO
download = Baixar
download-original = Baixar o original
download-size = ({ $width } × { $height } px)
all-rights-reserved = Todos os direitos reservados

# Texts the server writes itself: page and feed titles (`site/mod.rs`, `site/seo.rs`).
default-site-title = Fotografias
title-page = { $title } — página { $page }
essay = Artigo
feed-essays = { $site } — artigos

# Labels of the theme settings, in the administration (Site → Themes).
setting-header_brand = Cabeçalho e rodapé: título, logotipo ou ambos (logotipo: Site → Publicação do site)
    .title = Título
    .logo = Logotipo
    .logo_title = Logotipo e título
setting-layout = Layout da grade
    .masonry = Mosaico
    .grid = Grade
setting-photos_per_page = Fotos por página
setting-home_photos = Fotos na página inicial
setting-essays_per_page = Artigos por página
setting-hero_eyebrow = Início: pequeno rótulo acima do título (vazio: “{ hero-eyebrow }”, em cada idioma)
setting-hero_title = Início: título (vazio: o título do site; | começa uma nova linha)
setting-tagline = Rodapé: slogan abaixo do título do site
setting-show_exif = Mostrar os dados EXIF
setting-protect_images = Proteger as imagens (sem salvar com o botão direito nem arrastar)
