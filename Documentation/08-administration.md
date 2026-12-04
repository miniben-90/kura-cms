# 8. Using the administration

This page is for the person who runs the site day to day: adding photos, arranging them into albums, writing texts and choosing
how the site looks. It assumes kura-cms is installed and that you have an account ([Docker](02-install-docker.md) or
[from source](03-install-from-source.md), then `create-admin`).

- [Logging in](#logging-in)
- [The four sections](#the-four-sections)
- [Three ideas to know first](#three-ideas-to-know-first)
- [Library: photos](#library-photos)
- [Library: albums and sets](#library-albums-and-sets)
- [Library: featured, categories, tags, trash](#library-featured-categories-tags-trash)
- [Texts](#texts)
- [Site](#site)
- [Themes](#themes)
- [Settings](#settings)
- [Several languages](#several-languages)
- [On a phone or a tablet](#on-a-phone-or-a-tablet)
- [Keyboard shortcuts](#keyboard-shortcuts)

## Logging in

Open `https://your-site/admin`. You are sent to the login page; enter the e-mail address and password of your account. The session
lasts 14 days by default (`SESSION_TTL_DAYS`); **Log out** is in the account menu, at the top right.

Forgot the password? It is reset on the server, see [Operations, "Accounts"](06-operations.md#accounts). Changing it from the
administration (Settings → Administrator) logs out your other sessions.

## The four sections

The top bar leads to:

| Section | What you do there |
| --- | --- |
| **Library** | Import photos, describe them, arrange them into albums and sets, choose what is featured, empty the trash |
| **Texts** | Write essays (a blog) and pages (About, Contact…) with a visual editor |
| **Site** | Everything visitors see as a whole: name, icon, logo, languages, search engine texts, theme, analytics code, redirects |
| **Settings** | Your account, default values of new photos, image quality, API tokens, system information |

**View the site** (top right) opens the public site in a new tab.

## Three ideas to know first

**Visibility.** Every photo, album and set is one of:

| Visibility | Who sees it |
| --- | --- |
| **Public** | Everyone, search engines included |
| **Unlisted** | Nobody but you, like Private (even someone who has its address gets "page not found"); it is a separate label to sort your work |
| **Private** | Only you, in the administration |

**Everything you import is private** until you decide otherwise (the default can be changed in Settings → Import). An album also
needs its parent sets to be public: a public album inside a private set stays hidden.

**Publication date.** Public content appears on the site from its publication date. A date in the future **schedules** it: it
stays hidden until then. The site's timeline of photos is ordered by this date.

**Albums and sets.** An **album** holds photos. A **set** holds albums and other sets (up to three levels), never photos directly.
Both are called *collections*.

## Library: photos

The **left column** lists what you can show in the middle:

- **Content**: every photo. **Latest import**: the last batch you imported. **Featured** and **Favorites**: see below.
- **Collections**: your albums and sets, grouped as Public, Unlisted and Private.
- **Publication date**: an archive by year and month.
- **Categories** and **Tags**, then **Trash**.

Each view has its own address: you can bookmark it or reload the page and find the same view.

### Importing

- **Import** (bottom bar) opens a dialog: choose or drop the files (JPG, PNG, TIFF, GIF, WebP and RAW files), pick the visibility,
  then **Import**.
- Or **drop files from your computer** straight onto the grid, or onto an album of the left column: they are imported at once,
  private (or with the default visibility of Settings → Import), into that album if there is one.
- A panel at the bottom left shows the progress of each file; you can cancel, and errors are listed per file. It closes by itself a
  few seconds after everything went well.

The capture date, dimensions and camera information are read from the file. The original is kept untouched; the sizes shown on the
site are made from it when they are first needed.

### Selecting

- Click a photo to select it; **Ctrl** (⌘ on a Mac) + click adds or removes one; **Shift** + click selects a range.
- **Select all** / **Deselect all** are in the bottom bar; the arrow keys move the selection in the grid.
- Double-click (or Enter) opens the photo large (see [Looking at one photo](#looking-at-one-photo)).

### Describing: the inspector

The right column, the **inspector**, shows what is selected and saves each field when you leave it ("Saved" appears):

- **Title**, **Caption**, **Tags**, **Categories**;
- **Visibility**, **Publication date**, **Featured**, **Favorite**;
- **License** (all rights reserved or a Creative Commons license) and **Download**: the largest size visitors may download, if your
  theme offers downloads;
- the **Albums** the photo is in, its public **Link** (a warning says when it will not work because the photo is not public), the
  file, its dimensions and capture date.

With **several photos selected**, the inspector edits them all at once ("Edit the selection"): a field that differs between them
shows "Mixed values" and is only changed if you change it.

### Finding photos

- **Search** (toolbar): words of the title and caption, or **Search by tag**.
- **Filter** (toolbar): public, unlisted or private photos only.
- **Sort** (bottom bar): capture, publication, upload or modification date, or title; **Reverse the order**.
- **Display**: thumbnails, list, or one photo; the slider sets the thumbnail size. These choices are remembered on this computer.

### The toolbar menus

- **Edit**: set the visibility, add to an album, remove from this album, set as cover, move the photos (in an album), delete.
- **Share**: view on the site, copy the public links.

### Looking at one photo

The photo replaces the grid; the inspector stays on the right, so you can describe photos one after the other.

- **← / →** or **Prev / Next** go through the photos; **Escape**, or **Thumbnails**, goes back to the grid.
- **Zoom 100%** (or double-click on the photo) shows the original at full size; drag to move around; double-click again to fit.
- **Focal point** (⊕): click or drag the marker onto the part of the photo that matters. Themes keep it in view when they crop the
  photo (square thumbnails, banners).

## Library: albums and sets

### Creating

The **+** next to "Collections" (or "New collection") asks for the type (album or set), the title, and optionally a description,
a summary (the short version shown on cards), tags, categories, the visibility and the set it goes into.

### Filling and arranging

- **Add photos to an album**: drag them onto the album in the left column (or onto its card), or Edit → **Add to an album**. A photo
  can be in several albums; adding it twice does nothing.
- **Reorder photos in an album**: drag them; an orange line shows where they will go. In an album sorted by date or title, the
  first move switches it to the **Manual** order (a message says so). Without a mouse: select photos and press **Alt + ←** / **→**
  (one place), **Alt + Home** / **End** (start, end), or use the same entries of the Edit menu.
- **Move albums and sets**: in the left column, drop one above or below another to reorder, or onto the middle of a set to put it
  inside. In the inspector, **Place** does the same with a menu and buttons.
- Opening a set, or a group of the left column, shows its collections as **cards**: click to select, double-click to open, drag to
  reorder or put into a set. Photos dropped on an album card are added to it.

### The collection inspector

With an album or set open (or a card selected): title, description, summary, categories, tags, visibility, **Featured**, the
publication date, its public link, and its **cover**.

### Covers

- In an album, select a photo and click **Set as cover** in its inspector (click again to remove it). Without a choice, the first
  photo is the cover.
- A set has no photos of its own: from a photo of one of its albums, **Set as cover of the set "…"**.
- The collection inspector shows the cover actually used and where it comes from, and **warns** if the site cannot show it (the
  photo is not public), with **Make the photo public**.

## Library: featured, categories, tags, trash

**Featured.** The **Featured** button of a photo or a collection puts it on the site's "Featured" page (`/featured`), and on the
home page with the default theme. The
**Featured** view of the left column shows the featured photos in the site's order: drag them (or use Alt + arrows) to change it.
Featured albums are ordered the same way in their own view. A newly featured item comes first until you move it.

**Favorites.** A marker for yourself (the **Favorite** button of a photo, the **Favorites** view): visitors do not see it.

**Categories.** Broad, fixed groupings (Landscapes, Portraits…), each with a public page. Create one with **New category** in the left
column or from an inspector; choosing a category shows its photos, and the inspector then renames or deletes it (the photos stay).

**Tags.** Free keywords, each with a public page. **Tags** in the left column lists them with how many photos and albums carry them:
rename one there, or type the name of another tag to **merge** the two. Renaming changes the tag's public address.

**Trash.** Deleting a photo or a collection moves it to the **Trash** (also by dragging it onto "Trash"); nothing is lost yet.
From the trash you can **restore** (a photo gets its albums back), **delete permanently** (the files too: there is no undo), or
**empty** it. Drag from the trash onto "Content" to restore, or onto an album to restore and add to it. A set that still contains
albums must be emptied first.

## Texts

Two kinds of text:

| Kind | Where it appears |
| --- | --- |
| **Essay** | The blog: listed by date on the site's essays page and in the feed |
| **Page** | A standalone page at the root of the site (`/about`, `/contact`…), linked as your theme decides |

**New essay** / **New page** opens the editor; the list filters by type, state (draft, published, unpublished changes) and language.

### Writing

The editor shows **the page as visitors will see it**, in the colours and fonts of your theme. You write directly in it.

- Add **blocks** from the left column: heading, paragraph, image, gallery, quote, list, button, separator, image + text. Drag them
  into place, or use the toolbar that appears on the selected block (move, up, down, duplicate, delete).
- Click a block to set its options in the right column (image size and alignment, gallery columns, button style and link…).
- Format text with the toolbar: bold, italic, underline, strikethrough, link, clear formatting. Pasted text loses its formatting
  (it would not match your theme).
- Images come from your Library (**Choose a photo**). A private photo is left out of the published text.
- Everything is saved as you type (a draft). **Undo** / **Redo**: Ctrl + Z / Ctrl + Y.
- **Preview** shows the text without the editing frames; the mobile / desktop switch shows it at phone width.

### Publishing

**Publish** puts the text on the site, optionally at a **later date** (scheduled). After a change to a published text, the site
keeps the published version until you click **Publish the changes**. **Remove from the site** unpublishes it (the text stays here).
Deleting a text is permanent (texts have no trash).

## Site

### Site publication

- **Site icon** (favicon): a square image, shown in browser tabs and bookmarks; previewed at its small sizes on light and dark.
- **Logo**: shown in the header by themes that use it, with an optional **dark variant** for visitors in dark mode.
- **Languages**: the default language and the other languages of the site (see [Several languages](#several-languages)).
- **Copyright notice**, shown in the footer by most themes.
- **Site address**: read only; it comes from the server's configuration (`PUBLIC_URL`).

### SEO

The **site title**, **description** and **keywords** used by search engines and link previews, one tab per language.

### Code and resources

For analytics, fonts and other additions on every public page: one click for **Plausible**, **Google Analytics** or a **Google
Fonts** family, a list of scripts and stylesheets, and free code for the end of `<head>` and of the page. Only add code you trust:
it runs on your site.

### Redirects

When an old address should lead somewhere else (a page renamed, a site you moved from): the old path, the destination (a path or a
full address) and the kind of redirect (301 permanent is the usual one). kura-cms adds one by itself when you change the address of
a photo, an album or a text. The list shows how often each one is used. Deleting a redirect makes the old address "page not found".

## Themes

**Site → Themes** shows every theme as a card: its name, version, author and the theme it inherits from. The active one is marked
**Active**.

- **Activate**: the whole theme is checked first; a broken theme is refused with the reason, and the site keeps the current one.
- **Settings**: the options the theme offers (colours, layout, texts…). Only what you change is saved, so a new version of the theme
  can improve its defaults; **Reset to default values** goes back to them. Text options have a tab per language.
- **Preview**: opens the site in a new tab with that theme, **for you only**, for an hour, with a bar at the bottom saying so.
  Visitors still see the active theme. **End the preview** on the Themes page stops it. Set the theme's options first, preview, then
  activate.
- **Download**: the theme as a zip file. Keep it as a backup, or use `default` as the starting point of a theme of your own.

### Installing a theme

**Install a theme…** asks for the theme's zip file. Nothing is installed yet: kura-cms checks it and shows a **report** (version,
author, the theme it inherits from, its languages, its settings, and the version it replaces if it is an update).

**If the report lists scripts**, read the warning: a theme's JavaScript runs on every page of your site, with access to what a
visitor and you see there. Install themes with scripts only from people you trust. "No JavaScript" means the theme has none.

Then **Install** (or **Update**) or **Cancel**. An installed theme is not active yet: preview it, then activate it.

- **Updating**: install the new version's zip the same way. Its settings are kept.
- **Restore**: after an update, the card shows "Previous version: vX · **Restore**". It goes back to the version you had, after
  checking it still works; the version you leave is kept, so you can restore it in turn.
- **Remove**: deletes an installed theme and its settings. Not possible for the active theme, for a theme others inherit from (the
  button says why), nor for `default`, which comes with kura-cms and is updated with it.

The button is missing if the server has installation turned off (`THEME_INSTALL=false`, [Configuration](04-configuration.md)).

## Settings

| Page | What is there |
| --- | --- |
| **Administrator** | Your name, the e-mail address you log in with, your password, and the **public profile** themes may show (name, e-mail) |
| **Import** | Default values of new content: visibility of photos and of collections, license, maximum download size, and whether the publication date is the capture date |
| **Images** | JPEG and WebP quality of the sizes shown on the site. A change applies to new images; **Empty the image cache** to remake the existing ones (they are made again as visitors ask for them) |
| **API tokens** | Keys for scripts and other programs (read only, or read and write, with an expiry). The secret is shown **once**: copy it then |
| **System** | Version, database, amount of content, cache sizes, **empty the page cache** (useful after editing a theme's files on the server), the API description, the license and the source code address |

## Several languages

In **Site → Site publication**, choose the **default language** and add **other languages**. The site then has an address per
language (`/photos` for the default one, `/en/photos` for English…), and:

- the photo and collection inspectors, categories, SEO texts and theme options show **a tab per language**;
- an empty translation shows the default language's text in grey: that is what visitors of that language see until you translate it;
- a dot on a tab marks the languages already translated. The language you choose stays selected from one photo to the next.

Texts (essays and pages) are written in one language each.

## On a phone or a tablet

The administration works on small screens:

- **☰** opens the sections; in the Library, the view title opens the left column and **ⓘ** (Details) the inspector.
- **Tap** a photo to open it, **long-press** to start selecting: taps then add or remove photos, and a bar offers Select all,
  Details and Delete. **Swipe** left or right to go from photo to photo.
- Dragging is a mouse feature: on a touch screen, use the menus instead (Edit, Add to an album, the collection's Place).
- On a **phone**, the text editor edits the text of the existing blocks only (typing, formatting, links, publishing); adding or
  arranging blocks needs a tablet or a computer.

## Keyboard shortcuts

| Keys | Where | Does |
| --- | --- | --- |
| Ctrl / ⌘ + click, Shift + click | Grid | Add to the selection, select a range |
| Arrow keys | Grid | Move the selection |
| Enter, double-click | Grid | Open the photo |
| ← / → | One photo | Previous, next photo |
| Escape | Anywhere | Close the current tool, dialog or photo; cancel a drag |
| Alt + ← / → (or ↑ / ↓) | Album, Featured | Move the selected photos one place |
| Alt + Home / End | Album, Featured | Move the selected photos to the start, the end |
| Ctrl + Z / Ctrl + Y | Text editor | Undo, redo |
| Enter, Backspace | Text editor | Split a paragraph; delete an empty one |
