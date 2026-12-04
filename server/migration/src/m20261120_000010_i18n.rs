use sea_orm_migration::{
  prelude::*,
  schema::*,
  sea_orm::{ConnectionTrait, DatabaseBackend, JsonValue},
};

/// Multilingual content (`docs/I18N.md`):
/// - an essay or a page is written in **one** language (`texts.locale`); its translations are other rows pointing to the
///   original (`texts.source_id`); slugs become unique per language;
/// - photos and albums keep their base columns (default language) and get per-language overrides.
#[derive(DeriveMigrationName)]
pub struct Migration;

/// Fallback when `site.language` is not set.
const FALLBACK_LOCALE: &str = "en";

#[async_trait::async_trait]
impl MigrationTrait for Migration {
  async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
    let db = manager.get_connection();
    let backend = manager.get_database_backend();

    // One statement per column: SQLite does not accept several `ADD COLUMN` in a single `ALTER TABLE`.
    manager
      .alter_table(
        Table::alter()
          .table("texts")
          .add_column(string_len("locale", 35).default(FALLBACK_LOCALE))
          .to_owned(),
      )
      .await?;
    manager
      .alter_table(
        Table::alter()
          .table("texts")
          .add_column(integer_null("source_id"))
          .to_owned(),
      )
      .await?;
    // SQLite cannot add a foreign key to an existing table: the deletion of an original is handled by the
    // application anyway (its translations become independent).
    if backend == DatabaseBackend::Postgres {
      manager
        .create_foreign_key(
          ForeignKey::create()
            .name("fk_texts_source")
            .from("texts", "source_id")
            .to("texts", "id")
            .on_delete(ForeignKeyAction::SetNull)
            .to_owned(),
        )
        .await?;
    }

    // Existing texts are written in the language the site declared.
    let row = db
      .query_one(
        Query::select()
          .column("value")
          .from("settings")
          .and_where(Expr::col("key").eq("site.language")),
      )
      .await?;
    let declared = row
      .and_then(|r| r.try_get::<JsonValue>("", "value").ok())
      .and_then(|v| v.as_str().map(str::trim).map(str::to_owned))
      .filter(|s| !s.is_empty() && s.len() <= 35);
    if let Some(locale) = declared {
      db.execute(Query::update().table("texts").value("locale", locale))
        .await?;
    }

    manager
      .drop_index(
        Index::drop()
          .name("idx_texts_slug")
          .table("texts")
          .to_owned(),
      )
      .await?;
    manager
      .create_index(
        Index::create()
          .name("idx_texts_locale_slug")
          .table("texts")
          .col("locale")
          .col("slug")
          .unique()
          .to_owned(),
      )
      .await?;
    manager
      .create_index(
        Index::create()
          .name("idx_texts_source")
          .table("texts")
          .col("source_id")
          .to_owned(),
      )
      .await?;

    for (table, owner_col, owner_table, fields) in TRANSLATIONS {
      let mut create = Table::create();
      create
        .table(*table)
        .if_not_exists()
        .col(integer(*owner_col))
        .col(string_len("locale", 35));
      for (name, long) in *fields {
        if *long {
          create.col(text_null(*name));
        } else {
          create.col(string_null(*name));
        }
      }
      create
        .col(timestamp_with_time_zone_default_now("modified_at"))
        .primary_key(Index::create().col(*owner_col).col("locale"))
        .foreign_key(
          ForeignKey::create()
            .name(format!("fk_{table}_{owner_col}"))
            .from(*table, *owner_col)
            .to(*owner_table, "id")
            .on_delete(ForeignKeyAction::Cascade),
        );
      manager.create_table(create.to_owned()).await?;
    }
    Ok(())
  }

  async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
    for (table, ..) in TRANSLATIONS {
      manager
        .drop_table(Table::drop().table(*table).to_owned())
        .await?;
    }
    for name in ["idx_texts_source", "idx_texts_locale_slug"] {
      manager
        .drop_index(Index::drop().name(name).table("texts").to_owned())
        .await?;
    }
    manager
      .create_index(
        Index::create()
          .name("idx_texts_slug")
          .table("texts")
          .col("slug")
          .unique()
          .to_owned(),
      )
      .await?;
    if manager.get_database_backend() == DatabaseBackend::Postgres {
      manager
        .drop_foreign_key(
          ForeignKey::drop()
            .name("fk_texts_source")
            .table("texts")
            .to_owned(),
        )
        .await?;
    }
    for name in ["source_id", "locale"] {
      manager
        .alter_table(Table::alter().table("texts").drop_column(name).to_owned())
        .await?;
    }
    Ok(())
  }
}

/// (table, owner column, owner table, [(field, long text)]).
type TranslationSpec = (
  &'static str,
  &'static str,
  &'static str,
  &'static [(&'static str, bool)],
);

const TRANSLATIONS: &[TranslationSpec] = &[
  (
    "photo_translations",
    "photo_id",
    "photos",
    &[("title", false), ("caption", true)],
  ),
  (
    "album_translations",
    "album_id",
    "albums",
    &[("title", false), ("summary", false), ("description", true)],
  ),
];
