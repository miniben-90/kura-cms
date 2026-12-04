# Translation glossary: default theme

A multilingual glossary for teams who translate the **default theme** of kura-cms, a CMS that photographers and designers use
to publish photos, albums, collections and essays. It does not cover the backoffice.

- **Source**: `server/themes/default/locales/en.ftl` (English, Fluent format). **Reference**: `fr.ftl`, an existing translation that was reviewed.
- **Targets**: all languages the site can enable (`i18n::autonym` in `server/api/src/i18n.rs`).
- **How it works**: [I18N.md](I18N.md), section "Themes". Message keys: [THEMES.md](THEMES.md).
- **Status (01/12/2026)**: a catalog exists for every language below (`server/themes/default/locales/`), written from this glossary;
  a review by native speakers is still welcome. The test `theme::messages::tests::bundled_default_catalogs_match_english` checks
  every catalog (syntax, keys, variables, the `|` of the 404 title).

Each concept has an ID (`C01`…). Please use these terms in every message where the concept appears. If you change a term,
change it in this glossary **and** in every key that uses it.

## 1. Rules for every language

1. **Fluent syntax.** Translate only the text to the right of `=`. Never translate keys or variables (`{ $count }`, `{ $number }`,
   `{ $title }`, `{ $page }`, `{ $site }`, `{ $width }`, `{ $height }`). Selector variants (`[one]`, `[few]`…) must be
   [CLDR plural categories](https://www.unicode.org/cldr/charts/latest/supplemental/language_plural_rules.html) for your language.
   Always keep a default `*[other]` variant.
2. **`|` in `not-found-title`** marks a line break. Keep exactly one `|`.
3. **Small labels written in capitals** ("eyebrows", such as `hero-eyebrow`, `tag`, `technical-data`, `exif-*`, `journal`): the CSS
   turns them into capitals. Write them in normal sentence case. The page carries `lang`, so browsers apply the right rules for
   Turkish `i → İ` and Greek accents.
4. **Sentence case** in headings and buttons ("All photos", not "All Photos"), unless your language requires capitals (German nouns).
5. **Typographic characters**: use `’` (U+2019), not `'`; `—` (em dash) and `×` (multiplication sign) stay as they are in the source.
   Use your language's quotation marks (see section 5).
6. **Never translate**: `Atom`, `ISO`, `px`, `EXIF`, and the product name `kura`.
7. **Space is limited.** Navigation labels, buttons and EXIF labels sit in narrow columns. Pick the shortest correct term.
8. **Address the visitor** the way section 5 recommends, and do it the same way everywhere. Only three messages address the visitor
   (`page-not-found-text`, `explore-*`, `browse-albums`).
9. **The 404 title is a pun.** "A little out|of frame" plays on photographic framing (C15). Make a similar pun in your language
   instead of translating word for word. Section 4 has suggestions.

## 2. Concepts

| ID | English term | Part of speech | Definition in kura | Keys | Notes |
|---|---|---|---|---|---|
| C01 | photo | n. | A single published image. | `photo`, `photos`, `photo-count`, `*-photos` | Everyday word. Used for labels and counts. |
| C02 | photograph | n. | Same object as C01, in a more literary register. | `default-site-title`, `explore-photos` | If your language has no separate word, use C01. `default-site-title` is the page title when the site has no title: it should read like a portfolio heading. |
| C03 | photographic | adj. | Relating to photography. | `hero-eyebrow`, `set-eyebrow` | A compound noun is fine (de *Fotojournal*, fi *valokuvapäiväkirja*). |
| C04 | album | n. | An ordered group of photos chosen by the author. | `albums`, `album-*`, `*-albums`, `in-the-album` | |
| C05 | sub-album | n. | An album inside a collection (C06). | `sub-albums` | |
| C06 | collection | n. | A group of **albums**. In the code and in Koken it is called a "set". | `collections`, `collection-count`, `set-eyebrow` | Never translate as "set", "series" or "album": the visitor sees albums and collections next to each other. |
| C07 | essay | n. | A long text written by the author, often illustrated. It is published in the Journal (C08). | `essays`, `essay`, `*-essays`, `feed-essays` | Do not use a word that means a photo shoot (see pt). "Article" is an acceptable fallback. |
| C08 | journal | n. | The section that lists essays (the site's blog). | `journal`, `latest-essays`, `hero-eyebrow` | A personal logbook. It is neither a newspaper nor a magazine. Avoid words that mean "TV news" (nl *journaal*) or "magazine" (ru *журнал*). |
| C09 | tag | n. | A keyword attached to photos (IPTC/Lightroom keywords). | `tag` | Shown above the tag name on its page. |
| C10 | category | n. | A category of essays or photos. | `category` | |
| C11 | featured | adj./n. | Photos the author chose to highlight. | `featured` | Section heading. Not "favourites" and not "recommended for you". |
| C12 | selection | n. | A curated choice. Small label above "Featured". | `featured-eyebrow` | |
| C13 | latest | adj. | Most recently published. | `latest-photos`, `latest-essays` | `latest-essays` is "From the journal": rephrase it freely. |
| C14 | original | n. | The full-resolution file the photographer uploaded. | `download-original` | It is a file to download, not "the original artwork". |
| C15 | frame | n. | Photographic framing (what the camera includes). | `not-found-title` | Only appears in the 404 pun. |
| N01 | home page | n. | The site's start page. | `back-home` | |
| N02 | main navigation | n. | Screen reader label of the site menu. | `nav-main`, `nav-main-mobile` | Not visible on screen, but read aloud. Use the term your platform's accessibility guidelines use. |
| N03 | menu | n. | Button that opens the navigation on mobile. | `nav-menu` | |
| N04 | languages | n. pl. | Label of the language switcher. | `nav-languages` | |
| N05 | skip to content | phrase | Link for keyboard users that jumps over the navigation. | `skip-to-content` | Use the standard wording of your language (WCAG). |
| N06 | breadcrumb | n. | Screen reader label of the trail "Home › Albums › …". | `breadcrumb` | Use the accessibility term, not a literal "bread crumbs" if your language does not use it. |
| N07 | pagination | n. | Screen reader label of the page links. | `pagination` | |
| N08 | page | n. | A page of a list, numbered. | `title-page` | Number order: ja/zh/ko put it differently (see section 4). |
| N09 | previous | adj. | Link to the previous **page** of a list (`previous`) or the previous **photo** of an album (`photo-previous`). | `previous`, `photo-previous` | Two keys: make each agree with its noun ("page" or "photo"). The tables give the page form, then the photo form when it differs. |
| N10 | next | adj. | Link to the next page (`next`) or photo (`photo-next`). | `next`, `photo-next` | Same as N09. |
| N11 | Atom feed | n. | Subscription feed of the essays. | `atom-feed`, `feed-essays` | "Atom" is a format name. Never translate it. |
| A01 | explore | v. | To discover content by browsing. | `explore-photos`, `explore-albums` | Inviting tone, not scientific ("investigate"). |
| A02 | browse | v. | To look through a list. | `browse-albums` | |
| A03 | see all | phrase | Link to the full list of a section. | `see-all`, `all-*`, `back-to-*` | `all-photos`, `all-albums` and `back-to-*` are links too: keep the same word for "all". |
| A04 | view full size | phrase | Opens the photo enlarged in a lightbox (overlay). | `view-full` | The photo is enlarged on screen. It is **not** the original file (C14) and not a download. |
| A05 | close | v. | Closes the lightbox. | `close` | Button label (icon + screen reader). Use the infinitive or a noun, as your platform does. |
| A06 | download | v. | Downloads a file. | `download`, `download-original` | |
| A07 | back to home | phrase | Link on the 404 page. | `back-home` | |
| E01 | technical data | n. | The photo's capture settings (EXIF). | `technical-data` | Photographers often say "shooting data". |
| E02 | camera | n. | Make and model of the camera. | `exif-camera` | A still camera. Not a video camera, not a webcam. |
| E03 | lens | n. | The interchangeable lens. | `exif-lens` | Use the photographic term (de *Objektiv*), not the optical one (*Linse*). |
| E04 | focal length | n. | Example value: `35 mm`. | `exif-focal-length` | |
| E05 | aperture | n. | Example value: `f/2.8`. | `exif-aperture` | |
| E06 | exposure (time) | n. | Example value: `1/250 s`. This is the **shutter speed**. | `exif-exposure` | Use the term photographers use for shutter speed, not "exposure" in the sense of brightness. |
| E07 | ISO | n. | Example value: `400`. | `exif-iso` | Keep "ISO". |
| E08 | pixel | n. | Unit in `download-size`. | `download-size` | Keep "px". |
| M01 | page not found | phrase | Title of the 404 page. | `page-not-found` | |
| M02 | all rights reserved | phrase | Copyright notice in the footer. | `all-rights-reserved` | A fixed legal phrase: use the standard wording, never a paraphrase. |

## 3. Equivalents

Notation: `singular / plural` when the plural is a heading. In the tables, *italics* mark an acceptable alternative.

### 3.1 English variants

`en.ftl` is the base for every English variant and is written in US English. `en-US` needs no file. Create an `en-GB.ftl` only
for keys that differ in British English, such as *colour*, *catalogue* or *favourite*. The current catalog has no such word,
so no `en-GB.ftl` file is needed today.

### 3.2 Romance languages

| ID | ca | es | fr (existing) | it | pt (= pt-BR) | pt-PT (if different) |
|---|---|---|---|---|---|---|
| C01 | foto / fotos | foto / fotos | photo / photos | foto / foto | foto / fotos | |
| C02 | fotografies | fotografías | photographies | fotografie | fotografias | |
| C03 | fotogràfic | fotográfico | photographique | fotografico | fotográfico | |
| C04 | àlbum / àlbums | álbum / álbumes | album / albums | album / album | álbum / álbuns | |
| C05 | subàlbums | subálbumes | sous-albums | sottoalbum | subálbuns | |
| C06 | col·lecció / col·leccions | colección / colecciones | collection / collections | raccolta / raccolte | coleção / coleções | |
| C07 | assaig / assajos | ensayo / ensayos | essai / essais | saggio / saggi | artigo / artigos ⚠ | |
| C08 | diari | diario | journal | diario | diário | |
| C09 | etiqueta | etiqueta | mot-clé | tag | tag *(marcador)* | etiqueta |
| C10 | categoria | categoría | catégorie | categoria | categoria | |
| C11 | destacats | destacados | à la une | in evidenza | destaques | |
| C12 | selecció | selección | sélection | selezione | seleção | |
| C13 | darrers / darreres | últimos / últimas | derniers / dernières | ultimi / ultime | últimos / últimas | |
| C14 | original | original | original | originale | original | |
| C15 | enquadrament *(quadre)* | encuadre *(cuadro)* | cadre | inquadratura *(campo)* | enquadramento *(quadro)* | |
| N01 | inici | inicio | accueil | home *(pagina iniziale)* | início *(página inicial)* | |
| N02 | navegació principal | navegación principal | navigation principale | navigazione principale | navegação principal | |
| N03 | menú | menú | menu | menu | menu | |
| N04 | idiomes | idiomas | langues | lingue | idiomas | |
| N05 | Vés al contingut | Saltar al contenido | Aller au contenu | Vai al contenuto | Pular para o conteúdo | Saltar para o conteúdo |
| N06 | ruta de navegació | ruta de navegación | fil d’Ariane | percorso di navigazione | trilha de navegação | navegação estrutural |
| N07 | paginació | paginación | pagination | paginazione | paginação | |
| N08 | pàgina | página | page | pagina | página | |
| N09 | Anterior | Anterior | Précédente | Precedente | Anterior | |
| N10 | Següent | Siguiente | Suivante | Successiva | Próxima | Seguinte |
| N11 | canal Atom | canal Atom | flux Atom | feed Atom | feed Atom | |
| A01 | Explora | Explorar | Explorer | Esplora | Explorar | |
| A02 | Navega per | Recorrer *(Ver)* | Parcourir | Sfoglia | Navegar por *(Ver)* | |
| A03 | Mostra-ho tot | Ver todo | Tout voir | Vedi tutto | Ver tudo | |
| A04 | Mostra a mida completa | Ver a tamaño completo | Voir en grand | Visualizza a dimensione intera | Ver em tamanho grande | |
| A05 | Tanca | Cerrar | Fermer | Chiudi | Fechar | |
| A06 | Baixa | Descargar | Télécharger | Scarica | Baixar | Transferir |
| A07 | Torna a l’inici | Volver al inicio | Retour à l’accueil | Torna alla home | Voltar para o início | Voltar ao início |
| E01 | Dades tècniques | Datos técnicos | Données techniques | Dati di scatto | Dados técnicos | |
| E02 | Càmera | Cámara | Appareil | Fotocamera | Câmera | Câmara |
| E03 | Objectiu | Objetivo | Objectif | Obiettivo | Lente *(objetiva)* | Objetiva |
| E04 | Distància focal | Distancia focal | Focale | Lunghezza focale | Distância focal | |
| E05 | Obertura | Apertura *(diafragma)* | Ouverture | Diaframma *(apertura)* | Abertura | |
| E06 | Velocitat d’obturació | Velocidad de obturación | Temps de pose | Tempo di posa | Velocidade do obturador | |
| M01 | No s’ha trobat la pàgina | Página no encontrada | Page introuvable | Pagina non trovata | Página não encontrada | |
| M02 | Tots els drets reservats | Todos los derechos reservados | Tous droits réservés | Tutti i diritti riservati | Todos os direitos reservados | |

### 3.3 Germanic languages

| ID | da | de | nb | nl | sv |
|---|---|---|---|---|---|
| C01 | foto / fotos | Foto / Fotos | bilde / bilder | foto / foto’s | foto / foton |
| C02 | fotografier | Fotografien | fotografier | foto’s | fotografier |
| C03 | fotografisk | fotografisch *(Foto-)* | fotografisk | fotografisch | fotografisk |
| C04 | album / albummer | Album / Alben | album / album | album / albums | album / album |
| C05 | underalbummer | Unteralben | underalbum | subalbums | underalbum |
| C06 | samling / samlinger | Sammlung / Sammlungen | samling / samlinger | collectie / collecties | samling / samlingar |
| C07 | essay / essays | Essay / Essays | essay / essays | essay / essays | essä / essäer |
| C08 | dagbog | Journal | dagbok | dagboek | dagbok |
| C09 | emneord | Schlagwort | stikkord | tag | tagg |
| C10 | kategori | Kategorie | kategori | categorie | kategori |
| C11 | udvalgte | Highlights *(Ausgewählt)* | utvalgte | uitgelicht | utvalda |
| C12 | udvalg | Auswahl | utvalg | selectie | urval |
| C13 | seneste | neueste | siste | nieuwste | senaste |
| C14 | original | Original | original | origineel | original |
| C15 | billedudsnit *(billedet)* | Rahmen *(Bildausschnitt)* | bildeutsnitt *(bildet)* | beeld *(kader)* | bild *(bildutsnitt)* |
| N01 | forside | Startseite | forside | startpagina *(home)* | startsida |
| N02 | hovednavigation | Hauptnavigation | hovednavigasjon | hoofdnavigatie | huvudnavigering |
| N03 | menu | Menü | meny | menu | meny |
| N04 | sprog | Sprachen | språk | talen | språk |
| N05 | Gå til indhold | Zum Inhalt springen | Gå til innhold | Naar inhoud springen | Hoppa till innehållet |
| N06 | brødkrummesti | Brotkrümelnavigation | brødsmulesti | kruimelpad | brödsmulor |
| N07 | sideinddeling | Seitennavigation | sidenavigasjon | paginering | sidnumrering |
| N08 | side | Seite | side | pagina | sida |
| N09 | Forrige | Vorherige · Vorheriges | Forrige | Vorige | Föregående |
| N10 | Næste | Nächste · Nächstes | Neste | Volgende | Nästa |
| N11 | Atom-feed | Atom-Feed | Atom-strøm | Atom-feed | Atom-flöde |
| A01 | Udforsk | Entdecken | Utforsk | Ontdek | Utforska |
| A02 | Gennemse | Durchstöbern | Bla gjennom | Bladeren door | Bläddra bland |
| A03 | Se alle | Alle ansehen | Se alle | Alles bekijken | Visa alla |
| A04 | Vis i fuld størrelse | In voller Größe anzeigen | Vis i full størrelse | Op volledig formaat bekijken | Visa i full storlek |
| A05 | Luk | Schließen | Lukk | Sluiten | Stäng |
| A06 | Download *(Hent)* | Herunterladen | Last ned | Downloaden | Ladda ner |
| A07 | Tilbage til forsiden | Zur Startseite | Tilbake til forsiden | Terug naar de startpagina | Tillbaka till startsidan |
| E01 | Tekniske data | Aufnahmedaten | Tekniske data | Opnamegegevens | Tekniska uppgifter |
| E02 | Kamera | Kamera | Kamera | Camera | Kamera |
| E03 | Objektiv | Objektiv | Objektiv | Objectief | Objektiv |
| E04 | Brændvidde | Brennweite | Brennvidde | Brandpuntsafstand | Brännvidd |
| E05 | Blænde | Blende | Blender | Diafragma | Bländare |
| E06 | Lukkertid | Belichtungszeit | Lukkertid | Sluitertijd | Slutartid |
| M01 | Siden blev ikke fundet | Seite nicht gefunden | Fant ikke siden | Pagina niet gevonden | Sidan hittades inte |
| M02 | Alle rettigheder forbeholdes | Alle Rechte vorbehalten | Alle rettigheter reservert | Alle rechten voorbehouden | Alla rättigheter förbehållna |

### 3.4 Central and Eastern Europe, Greek, Finnish, Turkish

| ID | cs | el | fi | pl | ru | tr | uk |
|---|---|---|---|---|---|---|---|
| C01 | fotografie / fotografie | φωτογραφία / φωτογραφίες | kuva / kuvat | zdjęcie / zdjęcia | фотография / фотографии | fotoğraf / fotoğraflar | фотографія / фотографії |
| C02 | fotografie | φωτογραφίες | valokuvat | fotografie | фотографии | fotoğraflar | фотографії |
| C03 | fotografický | φωτογραφικός | valokuva- | fotograficzny | фото- *(фотодневник)* | fotoğraf | фото- *(фотощоденник)* |
| C04 | album / alba | άλμπουμ / άλμπουμ | albumi / albumit | album / albumy | альбом / альбомы | albüm / albümler | альбом / альбоми |
| C05 | podalba | υπο-άλμπουμ | ala-albumit | podalbumy | вложенные альбомы | alt albümler | вкладені альбоми |
| C06 | kolekce / kolekce | συλλογή / συλλογές | kokoelma / kokoelmat | kolekcja / kolekcje | коллекция / коллекции | koleksiyon / koleksiyonlar | колекція / колекції |
| C07 | esej / eseje | δοκίμιο / δοκίμια | essee / esseet | esej / eseje | эссе / эссе | deneme / denemeler | есей / есеї |
| C08 | deník | ημερολόγιο | päiväkirja | dziennik | дневник | günlük | щоденник |
| C09 | štítek | ετικέτα | tunniste | tag | тег | etiket | тег |
| C10 | kategorie | κατηγορία | luokka | kategoria | категория | kategori | категорія |
| C11 | vybrané | προτεινόμενα | nostot | wyróżnione | избранное | öne çıkanlar | вибране |
| C12 | výběr | επιλογή | valikoima | wybór | подборка | seçki | добірка |
| C13 | nejnovější | πρόσφατες | uusimmat | najnowsze | последние | son | останні |
| C14 | originál | πρωτότυπο | alkuperäinen | oryginał | оригинал | orijinal | оригінал |
| C15 | záběr | κάδρο | rajaus *(kuva)* | kadr | кадр | kadraj | кадр |
| N01 | úvodní stránka | αρχική σελίδα | etusivu | strona główna | главная страница | ana sayfa | головна сторінка |
| N02 | hlavní navigace | κύρια πλοήγηση | päävalikko | nawigacja główna | основная навигация | ana gezinme | основна навігація |
| N03 | menu | μενού | valikko | menu | меню | menü | меню |
| N04 | jazyky | γλώσσες | kielet | języki | языки | diller | мови |
| N05 | Přejít k obsahu | Μετάβαση στο περιεχόμενο | Siirry sisältöön | Przejdź do treści | Перейти к содержимому | İçeriğe atla | Перейти до вмісту |
| N06 | drobečková navigace | διαδρομή πλοήγησης | murupolku | ścieżka nawigacji | навигационная цепочка | sayfa yolu | навігаційний ланцюжок |
| N07 | stránkování | σελιδοποίηση | sivutus | paginacja | постраничная навигация | sayfalama | пагінація |
| N08 | strana | σελίδα | sivu | strona | страница | sayfa | сторінка |
| N09 | Předchozí | Προηγούμενη | Edellinen | Poprzednia · Poprzednie | Предыдущая | Önceki | Попередня |
| N10 | Další | Επόμενη | Seuraava | Następna · Następne | Следующая | Sonraki | Наступна |
| N11 | kanál Atom | ροή Atom | Atom-syöte | kanał Atom | лента Atom | Atom beslemesi | стрічка Atom |
| A01 | Prozkoumat | Εξερευνήστε | Tutustu | Odkrywaj | Смотреть | Keşfedin | Переглянути |
| A02 | Procházet | Περιηγηθείτε | Selaa | Przeglądaj | Просмотреть | Göz atın | Переглянути |
| A03 | Zobrazit vše | Προβολή όλων | Näytä kaikki | Zobacz wszystkie | Смотреть все | Tümünü gör | Переглянути все |
| A04 | Zobrazit v plné velikosti | Προβολή σε πλήρες μέγεθος | Näytä täysikokoisena | Pokaż w pełnym rozmiarze | Открыть в полном размере | Tam boyutta görüntüle | Відкрити в повному розмірі |
| A05 | Zavřít | Κλείσιμο | Sulje | Zamknij | Закрыть | Kapat | Закрити |
| A06 | Stáhnout | Λήψη | Lataa | Pobierz | Скачать | İndir | Завантажити |
| A07 | Zpět na úvodní stránku | Επιστροφή στην αρχική | Takaisin etusivulle | Wróć na stronę główną | На главную | Ana sayfaya dön | На головну |
| E01 | Technické údaje | Στοιχεία λήψης | Kuvaustiedot | Dane techniczne | Параметры съёмки | Çekim bilgileri | Параметри зйомки |
| E02 | Fotoaparát | Μηχανή | Kamera | Aparat | Камера | Fotoğraf makinesi | Камера |
| E03 | Objektiv | Φακός | Objektiivi | Obiektyw | Объектив | Objektif | Об’єктив |
| E04 | Ohnisková vzdálenost | Εστιακή απόσταση | Polttoväli | Ogniskowa | Фокусное расстояние | Odak uzaklığı | Фокусна відстань |
| E05 | Clona | Διάφραγμα | Aukko | Przysłona | Диафрагма | Diyafram | Діафрагма |
| E06 | Expoziční čas | Ταχύτητα κλείστρου | Valotusaika | Czas naświetlania | Выдержка | Enstantane | Витримка |
| M01 | Stránka nenalezena | Η σελίδα δεν βρέθηκε | Sivua ei löytynyt | Nie znaleziono strony | Страница не найдена | Sayfa bulunamadı | Сторінку не знайдено |
| M02 | Všechna práva vyhrazena | Με επιφύλαξη παντός δικαιώματος | Kaikki oikeudet pidätetään | Wszelkie prawa zastrzeżone | Все права защищены | Tüm hakları saklıdır | Усі права захищено |

### 3.5 Right-to-left languages and CJK

| ID | ar | he | ja | ko | zh-Hans | zh-Hant |
|---|---|---|---|---|---|---|
| C01 | صورة / صور | תמונה / תמונות | 写真 | 사진 | 照片 | 照片 |
| C02 | صور فوتوغرافية | צילומים | 写真作品 | 사진 작품 | 摄影作品 | 攝影作品 |
| C03 | فوتوغرافي | צילומי | 写真の | 사진 | 摄影 | 攝影 |
| C04 | ألبوم / ألبومات | אלבום / אלבומים | アルバム | 앨범 | 相册 | 相簿 |
| C05 | ألبومات فرعية | תת־אלבומים | サブアルバム | 하위 앨범 | 子相册 | 子相簿 |
| C06 | مجموعة / مجموعات | אוסף / אוספים | コレクション | 컬렉션 | 合集 | 合集 |
| C07 | مقالة / مقالات | מאמר / מאמרים | エッセイ | 에세이 | 随笔 | 隨筆 |
| C08 | يوميات | יומן | ジャーナル | 저널 | 手记 | 手記 |
| C09 | وسم | תגית | タグ | 태그 | 标签 | 標籤 |
| C10 | تصنيف | קטגוריה | カテゴリー | 카테고리 | 分类 | 分類 |
| C11 | مختارات | נבחרים | ピックアップ | 추천 | 精选 | 精選 |
| C12 | تشكيلة مختارة | מבחר | セレクション | 엄선 | 选集 | 選集 |
| C13 | أحدث | אחרונים | 最新 | 최신 | 最新 | 最新 |
| C14 | الأصل | המקור | オリジナル | 원본 | 原图 | 原圖 |
| C15 | الكادر | פריים | フレーム | 프레임 | 画面 | 畫面 |
| N01 | الصفحة الرئيسية | דף הבית | ホーム | 홈 | 首页 | 首頁 |
| N02 | التنقل الرئيسي | ניווט ראשי | メインナビゲーション | 주 메뉴 | 主导航 | 主導覽 |
| N03 | القائمة | תפריט | メニュー | 메뉴 | 菜单 | 選單 |
| N04 | اللغات | שפות | 言語 | 언어 | 语言 | 語言 |
| N05 | انتقل إلى المحتوى | דילוג לתוכן | コンテンツへスキップ | 본문 바로가기 | 跳到内容 | 跳至內容 |
| N06 | مسار التنقل | פירורי לחם | パンくずリスト | 이동 경로 | 面包屑导航 | 導覽路徑 |
| N07 | ترقيم الصفحات | עימוד | ページ送り | 페이지 탐색 | 分页 | 分頁 |
| N08 | صفحة | עמוד | ページ | 페이지 | 页 | 頁 |
| N09 | السابقة | הקודם · הקודמת | 前へ · 前の写真 | 이전 · 이전 사진 | 上一页 · 上一张 | 上一頁 · 上一張 |
| N10 | التالية | הבא · הבאה | 次へ · 次の写真 | 다음 · 다음 사진 | 下一页 · 下一张 | 下一頁 · 下一張 |
| N11 | موجز Atom | פיד Atom | Atom フィード | Atom 피드 | Atom 订阅源 | Atom 訂閱源 |
| A01 | استكشاف | לגלות | 見る | 둘러보기 | 探索 | 探索 |
| A02 | تصفّح | עיון | 一覧を見る | 살펴보기 | 浏览 | 瀏覽 |
| A03 | عرض الكل | הצגת הכול | すべて見る | 모두 보기 | 查看全部 | 查看全部 |
| A04 | عرض بالحجم الكامل | הצגה בגודל מלא | 拡大表示 | 크게 보기 | 查看大图 | 檢視大圖 |
| A05 | إغلاق | סגירה | 閉じる | 닫기 | 关闭 | 關閉 |
| A06 | تنزيل | הורדה | ダウンロード | 다운로드 | 下载 | 下載 |
| A07 | العودة إلى الصفحة الرئيسية | חזרה לדף הבית | ホームに戻る | 홈으로 돌아가기 | 返回首页 | 返回首頁 |
| E01 | بيانات التصوير | נתוני צילום | 撮影データ | 촬영 정보 | 拍摄参数 | 拍攝參數 |
| E02 | الكاميرا | מצלמה | カメラ | 카메라 | 相机 | 相機 |
| E03 | العدسة | עדשה | レンズ | 렌즈 | 镜头 | 鏡頭 |
| E04 | البعد البؤري | אורך מוקד | 焦点距離 | 초점 거리 | 焦距 | 焦距 |
| E05 | فتحة العدسة | צמצם | 絞り | 조리개 | 光圈 | 光圈 |
| E06 | سرعة الغالق | מהירות תריס | シャッタースピード | 셔터 속도 | 快门速度 | 快門速度 |
| M01 | الصفحة غير موجودة | הדף לא נמצא | ページが見つかりません | 페이지를 찾을 수 없습니다 | 找不到页面 | 找不到頁面 |
| M02 | جميع الحقوق محفوظة | כל הזכויות שמורות | 無断転載を禁じます | 모든 권리 보유 | 版权所有 | 版權所有 |

E07 (ISO) and E08 (px) stay unchanged in every language.

## 4. Variable messages

### Counted forms (`photo-count`, `collection-count`)

Use one Fluent variant per CLDR category. `collection-count` shows `{ $number }` (two digits: "02") and chooses the variant with `$count`.

| Language | Categories | `photo-count` (1 / 2 / 5) | `collection-count` (1 / 2 / 5) |
|---|---|---|---|
| ar | zero, one, two, few, many, other | zero: لا صور · one: صورة واحدة · two: صورتان · few (3–10): { $count } صور · many (11–99): { $count } صورة · other: { $count } صورة | same six forms: مجموعة واحدة · مجموعتان · { $number } مجموعات · { $number } مجموعة |
| cs | one, few, many, other | 1 fotografie / 2 fotografie / 5 fotografií | 1 kolekce / 2 kolekce / 5 kolekcí |
| fi | one, other | 1 kuva / 2 kuvaa / 5 kuvaa (partitive) | 1 kokoelma / 2 kokoelmaa |
| fr, pt (pt-BR) | one (0 and 1), many, other | 0 photo, 1 photo, 2 photos · pt: 0 foto, 1 foto, 2 fotos | 0 collection, 2 collections |
| pt-PT | one (1 only), many, other | 0 fotos / 1 foto / 2 fotos | |
| he | one, two, other | תמונה אחת / שתי תמונות / 5 תמונות | אוסף אחד / שני אוספים / 5 אוספים |
| ja, ko, zh | other only | 5 枚の写真 *(5 枚)* / 사진 5장 / 5 张照片 (Hant 5 張照片) | 5 件のコレクション / 컬렉션 5개 / 5 个合集 (Hant 5 個合集) |
| pl | one, few, many, other | 1 zdjęcie / 2 zdjęcia / 5 zdjęć | 1 kolekcja / 2 kolekcje / 5 kolekcji |
| ru | one, few, many, other | 1 фотография / 2 фотографии / 5 фотографий | 1 коллекция / 2 коллекции / 5 коллекций |
| tr | one, other | 1 fotoğraf / 5 fotoğraf (**singular after a number**) | 5 koleksiyon |
| uk | one, few, many, other | 1 фотографія / 2 фотографії / 5 фотографій | 1 колекція / 2 колекції / 5 колекцій |
| other languages | one, other (+ many: ca, es, it) | regular plural | regular plural |

The `many` category of ca, es, fr, it and pt covers only large round numbers ("1 000 000 de photos"). The `*[other]` variant handles it.

### Page title and feed title

- `title-page = { $title } — page { $page }`: keep `{ $title } — `, then the "page N" phrase in your language's order:
  ja `{ $title } — { $page } ページ`, zh-Hans `{ $title } — 第 { $page } 页`, zh-Hant `{ $title } — 第 { $page } 頁`,
  ko `{ $title } — { $page }페이지`, fi `{ $title } — sivu { $page }`, tr `{ $title } — sayfa { $page }`.
- `feed-essays = { $site } — essays`: C07 plural, lowercase if your language allows it.
- `download-size = ({ $width } × { $height } px)`: keep it as is. In ar and he, put the invisible marks U+2066 (before `{ $width }`)
  and U+2069 (after `px`) inside the parentheses; without them the browser shows "(px 683 × 1024)".

### 404 pun (`not-found-title`, C15)

Suggestions that keep the photographic image:
de `Etwas|aus dem Rahmen.` · es `Un poco|fuera de cuadro.` · it `Un po’|fuori campo.` · pt `Um pouco|fora de quadro.` ·
ca `Una mica|fora de quadre.` · nl `Een beetje|buiten beeld.` · sv `Lite|utanför bild.` · da `Lidt|uden for billedet.` ·
nb `Litt|utenfor bildet.` · fi `Hieman|kuvan ulkopuolella.` · pl `Trochę|poza kadrem.` · cs `Trochu|mimo záběr.` ·
ru `Немного|за кадром.` · uk `Трохи|за кадром.` · el `Λίγο|εκτός κάδρου.` · tr `Biraz|kadraj dışında.` ·
ar `خارج الكادر|قليلًا.` · he `קצת|מחוץ לפריים.` · ja `少し|フレームの外。` · ko `살짝|프레임 밖으로.` ·
zh-Hans `有点|出画了。` · zh-Hant `有點|出畫了。`

## 5. Notes by language

| Code | File to create | Addressing the visitor | Typography and style |
|---|---|---|---|
| ar | `ar.ftl` | Neutral. Use verbal nouns for actions (تنزيل, إغلاق). | Right to left. Arabic comma `،`. Western digits are fine (the server formats numbers). |
| ca | `ca.ftl` | *tu* | Middle dot in `l·l` (U+00B7). Apostrophe `’`. Quotes « ». |
| cs | `cs.ftl` | *vy* (lowercase) | Quotes „ “. |
| da | `da.ftl` | *du* | Quotes » «. |
| de | `de.ftl` | *Sie* | Quotes „ “. Hyphenated compounds with foreign words (`Atom-Feed`). Avoid ß in labels shown in capitals; CSS turns it into SS. |
| el | `el.ftl` | formal plural | Quotes « ». The Greek question mark is `;`. Write accents: CSS removes them in capitals. |
| en-GB | (only for differences) | — | British spelling. Base: `en.ftl`. |
| es | `es.ftl` | *tú* | Neutral Spanish (Spain and Latin America). Opening `¿ ¡`. Quotes « ». |
| fi | `fi.ftl` | Avoid direct address (passive or impersonal). | Quotes ” ”. Partitive after numbers. |
| fr | `fr.ftl` (exists) | *vous* | Narrow no-break space (U+202F) before `; : ! ?` and inside « ». Apostrophe `’`. |
| he | `he.ftl` | Gender-neutral: nouns or infinitives for actions, plural imperative for invitations. | Right to left. Maqaf `־` in compounds. |
| it | `it.ftl` | *tu* | Apostrophe `’` (`po’`). Quotes « ». |
| ja | `ja.ftl` | です・ます style | Full-width punctuation `、。`. No spaces between words. |
| ko | `ko.ftl` | 합니다 style for sentences | Normal Korean word spacing. |
| nb | `nb.ftl` | *du* | Quotes « ». |
| nl | `nl.ftl` | *je* | `foto’s` with `’`. Quotes ‘ ’ or “ ”. |
| pl | `pl.ftl` | Impersonal (avoid *ty* or *Pan/Pani*). | Quotes „ ”. |
| pt | `pt.ftl` = **Brazilian Portuguese** | *você* | It is the default `pt` in CLDR. `pt-BR` needs no file. |
| pt-PT | `pt-PT.ftl` = only the keys that differ | Impersonal (avoid *você*). | Overrides `pt.ftl` key by key (pt-PT column in 3.2). |
| ru | `ru.ftl` | *вы* (lowercase) | Quotes « ». Use `ё` in *съёмки*. |
| sv | `sv.ftl` | *du* | Quotes ” ”. |
| tr | `tr.ftl` | *siz* | Singular after a number. Dotted/dotless i: `lang` handles capitals. |
| uk | `uk.ftl` | *ви* (lowercase) | Apostrophe `’` (U+2019) in `об’єктив`, never `'`. Quotes « ». |
| zh-Hans | `zh-Hans.ftl` | No pronoun (or 您). | Full-width punctuation. Simplified characters. |
| zh-Hant | `zh-Hant.ftl` | No pronoun (or 您). | Taiwan vocabulary (選單, 相簿). Traditional characters. **Do not create `zh.ftl`**: both variants would fall back to it. |

Fallback chain (`theme/messages.rs`): page language → base language (`pt-PT` → `pt`, `zh-Hant` → `zh`) → the site's default
language → `en`. A missing key therefore shows the default language, not an error.

## 6. Points outside the catalogs

These points came up while writing the glossary.

1. **Right-to-left layout: done (01/12/2026).** `base.html` sets `dir="rtl"` for ar, he, fa and ur; the theme CSS uses start / end
   where it matters (skip link, lightbox buttons, lists, quotes); direction arrows are mirrored (`.icon--arrow-*`); on the photo page
   the arrow keys and the swipe follow the visual direction (`photo.js`). Checked in a browser (Edge) on an Arabic site.
2. **Previous / next: done (01/12/2026).** `previous` / `next` are the pages of a list; `photo-previous` / `photo-next` the photos of
   an album (photo page and full view), so each agrees with its noun (pl *Poprzednia* / *Poprzednie*, he *הקודם* / *הקודמת*).
3. **`fr.ftl`: fixed (01/12/2026).** `exif-exposure = Temps de pose` (it is a shutter speed), `view-full = Voir en grand` (an
   enlarged photo, not fullscreen).
4. **Bundled fonts** (Inter, Lora) cover Latin only; Greek, Cyrillic, Arabic, Hebrew and CJK use the system fonts (designed that way).
   **Done (01/12/2026)**: for ar, fa, he, ur, ja, ko and zh the theme drops the letter spacing tuned for Latin (it broke the joined
   Arabic letters) and sets the small labels at 12.5 px instead of 11 px. Checked in a browser.
5. **Native review**: through user reports (issues); fix the catalog and this glossary together.
