//! Public pages of the site, rendered by the active theme. An anonymous visitor always sees the same
//! thing, whatever cookie they carry (never non-public content on these pages).

mod album_pages;
mod assets;
pub mod cache;
pub mod code;
mod content;
mod context;
pub mod icon;
pub mod locale;
pub mod logo;
mod photo_pages;
pub mod preview;
mod render;
mod seo;
mod taxonomy_pages;
mod text_pages;
pub mod upload;
pub mod views;

use axum::{Router, routing::get};

use self::album_pages::{album_page, albums_index};
use self::assets::theme_asset;
use self::photo_pages::{album_photo_page, featured_page, home, photo_page, photos_index};
use self::taxonomy_pages::{category_page, tag_page};
use self::text_pages::{essay_page, essays_index, page};
use crate::state::AppState;

pub(crate) use self::assets::content_type;
pub(crate) use self::context::base_url;
pub(crate) use self::render::{canvas_page, render_not_found};

pub fn routes() -> Router<AppState> {
  Router::new()
    .route("/", get(home))
    .route("/photos", get(photos_index))
    .route("/photos/{slug}", get(photo_page))
    .route("/albums/{album}/photos/{slug}", get(album_photo_page))
    .route("/albums", get(albums_index))
    .route("/albums/{slug}", get(album_page))
    .route("/featured", get(featured_page))
    .route("/essays", get(essays_index))
    .route("/essays/{slug}", get(essay_page))
    .route("/tags/{name}", get(tag_page))
    .route("/categories/{slug}", get(category_page))
    .route("/feed.xml", get(seo::feed_photos))
    .route("/feed/essays.xml", get(seo::feed_essays))
    .route("/sitemap.xml", get(seo::sitemap))
    .route("/robots.txt", get(seo::robots))
    .route("/themes/{theme}/assets/{*path}", get(theme_asset))
    .route("/favicon.ico", get(icon::favicon))
    .route("/apple-touch-icon.png", get(icon::apple_touch))
    .route("/site-icon/{file}", get(icon::file))
    .route("/site-logo/{file}", get(logo::file))
    .route("/{slug}", get(page))
}
