use std::sync::Arc;

use sea_orm::DatabaseConnection;

use crate::{
  admin::pages::AdminPages, auth::throttle::Throttle, config::Config, media::service::Media,
  site::cache::PageCache, theme::Themes,
};

/// Shared state injected into every handler.
#[derive(Clone)]
pub struct AppState {
  pub db: DatabaseConnection,
  pub config: Arc<Config>,
  pub media: Media,
  pub themes: Arc<Themes>,
  /// Templates of the server-rendered administration pages (`{THEMES_DIR}/admin`).
  pub admin_pages: Arc<AdminPages>,
  pub page_cache: Arc<PageCache>,
  pub throttle: Arc<Throttle>,
}

/// Names of the themes shipped with the server (`BUNDLED_THEMES_DIR`): read only for the administration.
fn bundled_names(dir: Option<&std::path::Path>) -> Vec<String> {
  dir
    .and_then(|d| std::fs::read_dir(d).ok())
    .into_iter()
    .flatten()
    .flatten()
    .filter(|e| e.path().is_dir())
    .filter_map(|e| e.file_name().to_str().map(str::to_owned))
    .filter(|n| !n.starts_with('.'))
    .collect()
}

impl AppState {
  pub fn new(db: DatabaseConnection, config: Config) -> Self {
    let media = Media::new(&config);
    let themes = Arc::new(
      Themes::new(config.themes_dir.clone(), config.theme_reload)
        .with_fuel(config.theme_fuel)
        .with_install(config.theme_install)
        .with_system(bundled_names(config.bundled_themes_dir.as_deref())),
    );
    let admin_pages = Arc::new(AdminPages::new(&config.themes_dir, config.theme_reload));
    let page_cache = Arc::new(PageCache::new(
      config.page_cache_ttl_secs,
      config.page_cache_max_mb,
    ));
    Self {
      db,
      config: Arc::new(config),
      media,
      themes,
      admin_pages,
      page_cache,
      throttle: Arc::new(Throttle::default()),
    }
  }
}
