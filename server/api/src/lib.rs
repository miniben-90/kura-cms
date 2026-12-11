pub mod admin;
pub mod auth;
pub mod blocks;
pub mod cli;
pub mod command;
pub mod compression;
pub mod config;
pub mod database;
pub mod defaults;
pub mod dto;
pub mod error;
pub mod extract;
pub mod featured;
pub mod i18n;
pub mod links;
pub mod media;
pub mod openapi;
pub mod pagination;
pub mod queries;
pub mod redirects;
pub mod routes;
pub mod seed;
pub mod serde_helpers;
pub mod server;
pub mod site;
pub mod slug;
pub mod state;
pub mod theme;
pub mod tls;
pub mod urls;
pub mod visibility;

use clap::Parser;
use tracing_subscriber::EnvFilter;

use crate::{command::Cli, config::Config, state::AppState};

/// Starts the server, or the requested command (`seed`). Called by `src/main.rs`.
pub fn start() -> anyhow::Result<()> {
  // Before any thread exists: the allocator's arenas are chosen when threads first allocate.
  media::memory::limit_arenas();
  let cli = Cli::parse();
  let runtime = tokio::runtime::Builder::new_multi_thread()
    .enable_all()
    .build()?;

  match &cli.command {
    None | Some(command::Commands::Serve) => runtime.block_on(run()),
    Some(command::Commands::Seed {
      dev_account,
      photos,
    }) => {
      seed::check_allowed(cfg!(debug_assertions), *dev_account)?;
      runtime.block_on(run_seed(*photos))
    }
    Some(command::Commands::CreateAdmin { email, password }) => runtime.block_on(async move {
      let db = connect_and_migrate().await?;
      cli::create_admin(&db, email.as_str(), password).await
    }),
    Some(command::Commands::SetPassword { email, password }) => runtime.block_on(async move {
      let db = connect_and_migrate().await?;
      cli::set_password(&db, email.as_str(), password).await
    }),
  }
}

async fn connect_and_migrate() -> anyhow::Result<sea_orm::DatabaseConnection> {
  let config = Config::from_env()?;
  database::connect(&config).await
}

async fn run_seed(photos: u32) -> anyhow::Result<()> {
  let db = connect_and_migrate().await?;
  if seed::run_with(&db, photos).await? {
    println!("Sample data inserted.");
    if photos > 0 {
      println!("{photos} more public photos in the album \"Lot de test\".");
    }
    println!(
      "Development account: {} / {}",
      seed::ADMIN_EMAIL,
      seed::ADMIN_PASSWORD
    );
  } else {
    println!("The database already contains data: nothing was inserted.");
  }
  Ok(())
}

async fn run() -> anyhow::Result<()> {
  tracing_subscriber::fmt()
    .with_env_filter(
      EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info,api=debug,tower_http=debug")),
    )
    .init();

  let config = Config::from_env()?;
  let db = database::connect(&config).await?;
  tracing::info!(
    media_concurrency = config.media_concurrency,
    memory_mb = config::memory_limit().map(|b| b / (1024 * 1024)),
    db_max_connections = config.db_max_connections,
    "limits"
  );

  // Themes shipped with the server (Docker image): copied into THEMES_DIR, so that a new image updates them.
  if let Some(bundled) = &config.bundled_themes_dir {
    let names = crate::theme::install::sync_bundled(bundled, &config.themes_dir).map_err(|e| {
      anyhow::anyhow!(
        "bundled themes not copied from {} into {}: {e} (see THEMES_DIR, which must be writable)",
        bundled.display(),
        config.themes_dir.display()
      )
    })?;
    if !names.is_empty() {
      tracing::info!(themes = ?names, dir = %config.themes_dir.display(), "bundled themes updated");
    }
  }
  let state = AppState::new(db, config);
  // The `default` theme must exist and all its templates must compile: otherwise the public site cannot be shown.
  state.themes.validate().map_err(|e| {
    anyhow::anyhow!(
      "default theme unusable in {}: {e} (see THEMES_DIR and docs/THEMES.md)",
      state.themes.dir().display()
    )
  })?;
  // Administration pages (login…): templates on disk, required to log in.
  state.admin_pages.validate().map_err(|e| {
    anyhow::anyhow!(
      "administration pages unusable in {}: {e} (see THEMES_DIR and docs/ADMIN.md)",
      state.admin_pages.dir().display()
    )
  })?;
  // Theme installation: unfinished uploads are dropped; a read-only themes folder only disables it in practice.
  if let Some(dir) = state.themes.installed_dir() {
    crate::theme::install::sweep_staging(dir, std::time::Duration::ZERO);
    let probe = dir.join(".write-check");
    let writable = std::fs::write(&probe, b"").and_then(|()| std::fs::remove_file(&probe));
    if let Err(e) = writable {
      tracing::warn!(
        error = %e,
        dir = %dir.display(),
        "themes folder not writable (THEMES_DIR): installing a theme will fail (THEME_INSTALL=false to hide it)"
      );
    }
  }
  // Abandoned uploads (crash, network cut): cleaned at startup, then every 15 minutes.
  state
    .media
    .sweep_tmp(std::time::Duration::from_secs(3600))
    .await;
  let media = state.media.clone();
  tokio::spawn(async move {
    loop {
      tokio::time::sleep(std::time::Duration::from_secs(900)).await;
      media.sweep_tmp(std::time::Duration::from_secs(3600)).await;
    }
  });
  // Every minute, also when no request comes: the page cache's expired entries are dropped, then the memory freed
  // since the last minute (those entries, pages evicted to stay under the size limit, rendering buffers) is returned
  // to the system. Only on expired entries, a crawl left the server at three times its idle size (measured).
  let page_cache = state.page_cache.clone();
  tokio::spawn(async move {
    loop {
      tokio::time::sleep(std::time::Duration::from_secs(60)).await;
      page_cache.sweep();
      media::memory::release_free_memory();
    }
  });
  if state.config.public_url.is_none() {
    tracing::warn!(
      "PUBLIC_URL is not set: canonical links, the sitemap and feeds use the request's Host header; set it in production"
    );
  }
  let addr = state.config.addr;
  let limits = server::Limits::from(state.config.as_ref());
  let tls = match &state.config.tls {
    Some(source) => Some(tls::start(source).await?),
    None => None,
  };
  if state.config.hsts.is_some() && tls.is_none() && !state.config.trust_proxy {
    tracing::warn!(
      "HSTS_MAX_AGE is set but this server neither serves HTTPS itself nor trusts a proxy (TRUST_PROXY): the header is never sent"
    );
  }
  let redirect = state.config.http_redirect_port.map(|port| {
    (
      std::net::SocketAddr::new(addr.ip(), port),
      tls::redirect_router(tls::Redirect {
        public_url: state.config.public_url.clone(),
        https_port: addr.port(),
      }),
    )
  });
  let app = routes::router(state);

  // One signal for every listener: the redirect one (if any) stops with the main one.
  let (stop, stopped) = tokio::sync::watch::channel(false);
  let until_stopped = move || {
    let mut rx = stopped.clone();
    async move {
      let _ = rx.wait_for(|s| *s).await;
    }
  };
  let listener = tokio::net::TcpListener::bind(addr).await?;
  let scheme = if tls.is_some() { "https" } else { "http" };
  tracing::info!("kura-cms listening on {scheme}://{addr}");
  let redirecting = match redirect {
    Some((redirect_addr, app)) => {
      let listener = tokio::net::TcpListener::bind(redirect_addr)
        .await
        .map_err(|e| {
          anyhow::anyhow!("HTTP_REDIRECT_PORT: cannot listen on {redirect_addr}: {e}")
        })?;
      tracing::info!("redirecting http://{redirect_addr} to HTTPS");
      Some(tokio::spawn(server::serve(
        listener,
        app,
        limits,
        None,
        until_stopped(),
      )))
    }
    None => None,
  };
  let main = server::serve(listener, app, limits, tls, until_stopped());
  tokio::spawn(async move {
    shutdown_signal().await;
    let _ = stop.send(true);
  });
  main.await;
  if let Some(task) = redirecting {
    let _ = task.await;
  }
  Ok(())
}

async fn shutdown_signal() {
  let ctrl_c = async {
    tokio::signal::ctrl_c().await.ok();
  };
  #[cfg(unix)]
  let terminate = async {
    if let Ok(mut s) = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
      s.recv().await;
    }
  };
  #[cfg(not(unix))]
  let terminate = std::future::pending::<()>();

  tokio::select! {
      _ = ctrl_c => {},
      _ = terminate => {},
  }
  tracing::info!("shutdown requested, closing cleanly");
}
