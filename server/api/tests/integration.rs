//! Integration tests, linked into a **single** binary (one link instead of one per file: much faster
//! builds). Run one area: `cargo test -p api --test integration site::` (module = former file name).

mod admin;
mod album_queries;
mod api;
mod auth;
mod cache;
mod data_model;
mod database;
mod db;
mod health;
mod media;
mod redirects;
mod server;
mod site;
mod site_icon;
mod site_logo;
mod spa;
mod text_editor;
mod theme_install;
mod themes;
mod tls;
mod visibility;
