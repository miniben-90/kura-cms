//! Sample data for development and tests.
//!
//! Run by `cargo run -- seed`. Writes nothing if the database already contains a user.
//! `seed --photos N` adds N public photos in an album of their own ("Lot de test"): enough to page the Library and an
//! album (100 per page), and an album to reorder (E2E smoke scenario). Rows only, like the other sample photos: no
//! image files (their `/media` URLs answer 404).

use entity::{
  album_covers, album_photos, album_tags, albums, categories,
  enums::{AlbumType, MaxDownload, TextKind, Visibility},
  photo_categories, photo_tags, photos, settings, tags, text_tags, texts, users,
};
use sea_orm::{
  ActiveModelTrait, ConnectionTrait, EntityTrait, PaginatorTrait, Set, TransactionSession,
  TransactionTrait, prelude::DateTimeWithTimeZone,
};
use serde_json::json;

use crate::error::AppResult;

/// Most extra photos `seed --photos` accepts.
pub const MAX_EXTRA_PHOTOS: u32 = 10_000;

/// Development account created by the sample data. Never use in production.
pub const ADMIN_EMAIL: &str = "admin@example.com";
pub const ADMIN_PASSWORD: &str = "dev-password-123";

/// May `seed` run? Always in a development build (`cargo run -- seed`); a release build (the Docker image) needs the
/// explicit `--dev-account` flag: on an empty production database, the sample data would create an administrator
/// with a publicly known password.
pub fn check_allowed(debug_build: bool, dev_account: bool) -> anyhow::Result<()> {
  if debug_build || dev_account {
    return Ok(());
  }
  anyhow::bail!(
    "seed creates the development account {ADMIN_EMAIL} with a public password: refused by a release build. \
     Create a real account with `create-admin`; for a throwaway instance only, pass --dev-account"
  )
}

fn at(rfc3339: &str) -> DateTimeWithTimeZone {
  DateTimeWithTimeZone::parse_from_rfc3339(rfc3339).expect("valid seed date")
}

fn internal_id(n: u32) -> String {
  format!("seed{n:028}")
}

/// Inserts the sample data. Returns `false` if there was already data.
pub async fn run<C>(db: &C) -> AppResult<bool>
where
  C: ConnectionTrait + TransactionTrait,
{
  run_with(db, 0).await
}

/// [`run`], plus `extra_photos` public photos (at most [`MAX_EXTRA_PHOTOS`]) in the album "Lot de test".
pub async fn run_with<C>(db: &C, extra_photos: u32) -> AppResult<bool>
where
  C: ConnectionTrait + TransactionTrait,
{
  if users::Entity::find().count(db).await? > 0 {
    return Ok(false);
  }
  let tx = db.begin().await?;

  users::ActiveModel {
    internal_id: Set(internal_id(1)),
    email: Set(ADMIN_EMAIL.into()),
    password_hash: Set(crate::auth::password::hash_password_async(ADMIN_PASSWORD.into()).await?),
    first_name: Set(Some("Ada".into())),
    last_name: Set(Some("Lovelace".into())),
    public_display: Set("both".into()),
    ..Default::default()
  }
  .insert(&tx)
  .await?;

  // --- Photos: (title, slug, capture date, visibility)
  let specs = [
    (
      "Nébuleuse d'Orion",
      "nebuleuse-orion",
      "2024-01-14T21:30:00Z",
      Visibility::Public,
    ),
    (
      "Galaxie d'Andromède",
      "andromede",
      "2023-10-02T22:10:00Z",
      Visibility::Public,
    ),
    (
      "Pléiades",
      "pleiades",
      "2023-11-20T20:45:00Z",
      Visibility::Public,
    ),
    (
      "Nébuleuse de la Rosette",
      "rosette",
      "2024-02-03T23:05:00Z",
      Visibility::Unlisted,
    ),
    (
      "Essai flou",
      "essai-flou",
      "2024-02-04T19:00:00Z",
      Visibility::Private,
    ),
  ];
  let mut photo_ids = Vec::new();
  for (i, (title, slug, captured, visibility)) in specs.iter().enumerate() {
    let p = photos::ActiveModel {
      internal_id: Set(internal_id(100 + i as u32)),
      title: Set(Some((*title).into())),
      slug: Set(Some((*slug).into())),
      filename: Set(format!("{slug}.jpg")),
      visibility: Set(*visibility),
      max_download: Set(MaxDownload::Large),
      captured_at: Set(Some(at(captured))),
      captured_offset: Set(Some(entity::photos::offset_of(&at(captured)))),
      published_at: Set(Some(at("2024-03-01T10:00:00Z"))),
      filesize: Set(4_200_000 + i as i64),
      width: Set(Some(6000)),
      height: Set(Some(4000)),
      has_exif: Set(true),
      ..Default::default()
    }
    .insert(&tx)
    .await?;
    photo_ids.push(p.id);
  }
  // A soft-deleted photo.
  photos::ActiveModel {
    internal_id: Set(internal_id(200)),
    title: Set(Some("Photo à la corbeille".into())),
    slug: Set(Some("corbeille".into())),
    filename: Set("corbeille.jpg".into()),
    deleted_at: Set(Some(at("2024-03-02T08:00:00Z"))),
    ..Default::default()
  }
  .insert(&tx)
  .await?;

  // --- Albums: a "set" containing two albums
  let root = albums::ActiveModel {
    internal_id: Set(internal_id(300)),
    title: Set(Some("Astrophotographie".into())),
    slug: Set(Some("astrophotographie".into())),
    album_type: Set(AlbumType::Set),
    position: Set(0),
    ..Default::default()
  }
  .insert(&tx)
  .await?;
  let nebulae = albums::ActiveModel {
    internal_id: Set(internal_id(301)),
    parent_id: Set(Some(root.id)),
    position: Set(0),
    title: Set(Some("Nébuleuses".into())),
    slug: Set(Some("nebuleuses".into())),
    description: Set(Some("Régions de formation d'étoiles.".into())),
    sort: Set("manual".into()),
    ..Default::default()
  }
  .insert(&tx)
  .await?;
  let galaxies = albums::ActiveModel {
    internal_id: Set(internal_id(302)),
    parent_id: Set(Some(root.id)),
    position: Set(1),
    title: Set(Some("Galaxies".into())),
    slug: Set(Some("galaxies".into())),
    ..Default::default()
  }
  .insert(&tx)
  .await?;

  // Manual order: Rosette, Orion in "Nébuleuses"; Andromède in "Galaxies".
  for (album, photo, position) in [
    (nebulae.id, photo_ids[3], 0),
    (nebulae.id, photo_ids[0], 1),
    (galaxies.id, photo_ids[1], 0),
  ] {
    album_photos::ActiveModel {
      album_id: Set(album),
      photo_id: Set(photo),
      position: Set(position),
    }
    .insert(&tx)
    .await?;
  }
  album_covers::ActiveModel {
    album_id: Set(nebulae.id),
    photo_id: Set(photo_ids[0]),
  }
  .insert(&tx)
  .await?;

  // --- Taxonomie
  let tag_deep_sky = tags::ActiveModel {
    name: Set("ciel profond".into()),
    ..Default::default()
  }
  .insert(&tx)
  .await?;
  let tag_winter = tags::ActiveModel {
    name: Set("hiver".into()),
    ..Default::default()
  }
  .insert(&tx)
  .await?;
  let cat = categories::ActiveModel {
    title: Set("Objets du ciel profond".into()),
    slug: Set("ciel-profond".into()),
    ..Default::default()
  }
  .insert(&tx)
  .await?;
  for (photo, tag) in [
    (photo_ids[0], tag_deep_sky.id),
    (photo_ids[0], tag_winter.id),
    (photo_ids[1], tag_deep_sky.id),
  ] {
    photo_tags::ActiveModel {
      photo_id: Set(photo),
      tag_id: Set(tag),
    }
    .insert(&tx)
    .await?;
  }
  album_tags::ActiveModel {
    album_id: Set(nebulae.id),
    tag_id: Set(tag_deep_sky.id),
  }
  .insert(&tx)
  .await?;
  photo_categories::ActiveModel {
    photo_id: Set(photo_ids[0]),
    category_id: Set(cat.id),
  }
  .insert(&tx)
  .await?;

  // --- Textes
  let essay = texts::ActiveModel {
    internal_id: Set(internal_id(400)),
    kind: Set(TextKind::Essay),
    locale: Set("fr".into()),
    title: Set(Some("Photographier Orion en hiver".into())),
    slug: Set(Some("photographier-orion".into())),
    content: Set(Some("Matériel, réglages et traitement.".into())),
    excerpt: Set(Some("Matériel et réglages.".into())),
    published: Set(true),
    featured_image_id: Set(Some(photo_ids[0])),
    published_at: Set(Some(at("2024-03-05T09:00:00Z"))),
    ..Default::default()
  }
  .insert(&tx)
  .await?;
  texts::ActiveModel {
    internal_id: Set(internal_id(401)),
    kind: Set(TextKind::Page),
    locale: Set("fr".into()),
    title: Set(Some("À propos".into())),
    slug: Set(Some("a-propos".into())),
    content: Set(Some("Photographe amateur d'astronomie.".into())),
    published: Set(true),
    ..Default::default()
  }
  .insert(&tx)
  .await?;
  text_tags::ActiveModel {
    text_id: Set(essay.id),
    tag_id: Set(tag_winter.id),
  }
  .insert(&tx)
  .await?;

  // --- Settings
  for (key, value) in [
    ("site.title", json!("Ciel profond")),
    ("site.theme", json!("default")),
    // French content; English enabled to exercise translations (docs/I18N.md).
    ("site.language", json!("fr")),
    ("site.languages", json!(["fr", "en"])),
  ] {
    settings::ActiveModel {
      key: Set(key.into()),
      value: Set(value),
      ..Default::default()
    }
    .insert(&tx)
    .await?;
  }

  if extra_photos > 0 {
    insert_extra_photos(&tx, extra_photos.min(MAX_EXTRA_PHOTOS)).await?;
  }

  tx.commit().await?;
  Ok(true)
}

/// `count` public photos, one capture day apart (the most recent first in the default sort), all in the root album
/// "Lot de test" in the manual order of their numbers.
async fn insert_extra_photos<C: ConnectionTrait>(db: &C, count: u32) -> AppResult<()> {
  let album = albums::ActiveModel {
    internal_id: Set(internal_id(303)),
    title: Set(Some("Lot de test".into())),
    slug: Set(Some("lot-de-test".into())),
    description: Set(Some(format!(
      "{count} photos générées par `seed --photos`."
    ))),
    visibility: Set(Visibility::Public),
    sort: Set("manual".into()),
    position: Set(1),
    ..Default::default()
  }
  .insert(db)
  .await?;
  let start = at("2020-01-01T21:00:00Z");
  let mut links = Vec::with_capacity(count as usize);
  for n in 1..=count {
    let captured = start + chrono::Duration::days(i64::from(n));
    let photo = photos::ActiveModel {
      internal_id: Set(internal_id(10_000 + n)),
      title: Set(Some(format!("Photo de test {n}"))),
      slug: Set(Some(format!("photo-de-test-{n}"))),
      filename: Set(format!("photo-de-test-{n}.jpg")),
      visibility: Set(Visibility::Public),
      max_download: Set(MaxDownload::Large),
      captured_at: Set(Some(captured)),
      captured_offset: Set(Some(entity::photos::offset_of(&captured))),
      published_at: Set(Some(at("2024-03-01T10:00:00Z"))),
      filesize: Set(3_000_000 + i64::from(n)),
      width: Set(Some(6000)),
      height: Set(Some(4000)),
      ..Default::default()
    }
    .insert(db)
    .await?;
    links.push(album_photos::ActiveModel {
      album_id: Set(album.id),
      photo_id: Set(photo.id),
      position: Set(n as i32 - 1),
    });
  }
  // In chunks: SQLite limits the number of bound parameters of one statement.
  while !links.is_empty() {
    let rest = links.split_off(links.len().min(500));
    album_photos::Entity::insert_many(std::mem::replace(&mut links, rest))
      .exec(db)
      .await?;
  }
  Ok(())
}

#[cfg(test)]
mod tests {
  use super::check_allowed;

  #[test]
  fn a_release_build_refuses_seed_without_the_explicit_flag() {
    assert!(check_allowed(true, false).is_ok(), "development build");
    assert!(check_allowed(false, true).is_ok(), "explicit flag");
    let err = check_allowed(false, false).unwrap_err().to_string();
    assert!(
      err.contains("--dev-account") && err.contains("create-admin"),
      "{err}"
    );
  }
}
