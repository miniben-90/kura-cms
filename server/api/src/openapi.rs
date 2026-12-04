//! OpenAPI contract of the API: single source for the backoffice TypeScript types.

use utoipa::{
  Modify, OpenApi,
  openapi::security::{ApiKey, ApiKeyValue, HttpAuthScheme, HttpBuilder, SecurityScheme},
};

#[derive(OpenApi)]
#[openapi(
    info(
        title = "kura-cms API",
        description = "kura-cms API. Public read access to public content; write access and non-public content \
                       for logged-in users (session cookie or Bearer token). An anonymous visitor never \
                       sees unlisted or private content.",
        version = env!("CARGO_PKG_VERSION"),
    ),
    tags(
        (name = "system", description = "Server status"),
        (name = "auth", description = "Login and account"),
        (name = "tokens", description = "API tokens"),
        (name = "albums", description = "Albums, tree, ordered photos, covers"),
        (name = "photos", description = "Photos (metadata, upload, EXIF)"),
        (name = "texts", description = "Essays and pages"),
        (name = "tags", description = "Tags"),
        (name = "categories", description = "Categories"),
        (name = "settings", description = "Site settings"),
        (name = "trash", description = "Trash: list, restore, delete permanently"),
        (name = "redirects", description = "301 redirects (old links, SEO)"),
        (name = "themes", description = "Public site themes: list, settings, activation"),
        (name = "system", description = "Server status and maintenance (caches)"),
    ),
    // Schemas only used in query parameters: not discovered automatically.
    components(schemas(crate::dto::ArchiveBy)),
    modifiers(&SecurityAddon)
)]
pub struct ApiDoc;

struct SecurityAddon;

impl Modify for SecurityAddon {
  fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
    let components = openapi.components.get_or_insert_with(Default::default);
    components.add_security_scheme(
      "session",
      SecurityScheme::ApiKey(ApiKey::Cookie(ApiKeyValue::new(
        crate::auth::cookie::COOKIE_NAME,
      ))),
    );
    components.add_security_scheme(
      "bearer",
      SecurityScheme::Http(HttpBuilder::new().scheme(HttpAuthScheme::Bearer).build()),
    );
  }
}
