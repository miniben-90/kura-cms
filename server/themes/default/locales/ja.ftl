# Default theme: interface texts in Japanese (Fluent, https://projectfluent.org). See docs/I18N.md.
# Terminology: docs/GLOSSARY.md.
# A key missing in a language falls back to the default language of the site, then to English.

skip-to-content = コンテンツへスキップ
nav-main = メインナビゲーション
nav-main-mobile = メインナビゲーション（モバイル）
nav-menu = メニュー
nav-languages = 言語
photos = 写真
photo-count = 写真 { $count } 枚
albums = アルバム
sub-albums = サブアルバム
essays = エッセイ
atom-feed = Atom フィード

page-not-found = ページが見つかりません
# 404 page: `|` in the title starts a new line.
not-found-title = 少し|フレームの外。
page-not-found-text = お探しのページは移動したか、削除された可能性があります。ほかにも見どころはたくさんあります。
back-home = ホームに戻る
browse-albums = アルバム一覧を見る

featured = ピックアップ
latest-photos = 最新の写真
all-photos = すべての写真
all-albums = すべてのアルバム
all-essays = すべてのエッセイ
no-public-content = このサイトにはまだ公開コンテンツがありません。
no-photos = まだ写真はありません。
no-albums = まだアルバムはありません。
no-essays = まだエッセイはありません。
album-empty = このアルバムは空です。

# Home and page headings (small labels above titles, links with an arrow icon).
hero-eyebrow = フォトジャーナル
explore-photos = 写真作品を見る
see-all = すべて見る
collections = コレクション
explore-albums = アルバムを見る
journal = ジャーナル
latest-essays = ジャーナルより
featured-eyebrow = セレクション
set-eyebrow = 写真コレクション
album-eyebrow = アルバム
back-to-albums = すべてのアルバム
back-to-photos = すべての写真
tag = タグ
category = カテゴリー
# $number: the count written with two digits ("02").
collection-count = コレクション { $number } 件

breadcrumb = パンくずリスト
pagination = ページ送り
previous = 前へ
next = 次へ

photo = 写真
photo-previous = 前の写真
photo-next = 次の写真
in-the-album = アルバム内の移動
view-full = 拡大表示
close = 閉じる
in-albums = 収録アルバム
technical-data = 撮影データ
exif-camera = カメラ
exif-lens = レンズ
exif-focal-length = 焦点距離
exif-aperture = 絞り
exif-exposure = シャッタースピード
exif-iso = ISO
download = ダウンロード
download-original = オリジナルをダウンロード
download-size = ({ $width } × { $height } px)
all-rights-reserved = 無断転載を禁じます

# Texts the server writes itself: page and feed titles (`site/mod.rs`, `site/seo.rs`).
default-site-title = 写真作品
title-page = { $title } — { $page } ページ
essay = エッセイ
feed-essays = { $site } — エッセイ

# Labels of the theme settings, in the administration (Site → Themes).
setting-header_brand = ヘッダーとフッター：タイトル、ロゴ、または両方（ロゴ：サイト → サイトの公開）
    .title = タイトル
    .logo = ロゴ
    .logo_title = ロゴとタイトル
setting-layout = グリッドのレイアウト
    .masonry = メーソンリー
    .grid = グリッド
setting-photos_per_page = 1ページあたりの写真数
setting-home_photos = ホームページの写真数
setting-essays_per_page = 1ページあたりのエッセイ数
setting-hero_eyebrow = ホーム：タイトル上の小さなラベル（空欄の場合：「{ hero-eyebrow }」、言語ごと）
setting-hero_title = ホーム：タイトル（空欄の場合：サイトのタイトル。| で改行）
setting-tagline = フッター：サイトのタイトルの下のキャッチフレーズ
setting-show_exif = EXIFデータを表示
setting-protect_images = 画像を保護（右クリックでの保存やドラッグを防ぐ）
