//! Renders a block document to HTML (publication and preview) and to fallback Markdown.

use std::collections::HashMap;

use entity::photos;
use sea_orm::{ColumnTrait, ConnectionTrait, EntityTrait, QueryFilter};

use super::{Align, Block, BlockKind, ButtonStyle, Doc, ImageSize, Side};
use crate::{
  error::AppResult,
  media::{MediaUrls, service::Media},
  theme::render_markdown,
  visibility::{Viewer, photo_condition},
};

/// Photos referenced by a document, already filtered by what the reader may see.
#[derive(Debug, Default)]
pub struct Photos(HashMap<i32, photos::Model>);

impl Photos {
  pub fn get(&self, id: i32) -> Option<&photos::Model> {
    self.0.get(&id)
  }
}

/// Loads the document's photos. Publication passes `Viewer::Anonymous`: a private photo does not appear
/// in a public page; in the editor (`Viewer::Authenticated`) everything is visible.
pub async fn load_photos<C: ConnectionTrait>(
  db: &C,
  doc: &Doc,
  viewer: Viewer,
) -> AppResult<Photos> {
  let ids = doc.photo_ids();
  if ids.is_empty() {
    return Ok(Photos::default());
  }
  let rows = photos::Entity::find()
    .filter(photos::Column::Id.is_in(ids))
    .filter(photo_condition(viewer))
    .all(db)
    .await?;
  Ok(Photos(rows.into_iter().map(|p| (p.id, p)).collect()))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
  /// Published HTML: nothing but the content; empty blocks are omitted.
  Published,
  /// Editor canvas: same tags, plus `data-block` / `data-field`, and markers for empty blocks.
  Edit,
}

pub fn esc(s: &str) -> String {
  let mut out = String::with_capacity(s.len());
  for c in s.chars() {
    match c {
      '&' => out.push_str("&amp;"),
      '<' => out.push_str("&lt;"),
      '>' => out.push_str("&gt;"),
      '"' => out.push_str("&quot;"),
      '\'' => out.push_str("&#x27;"),
      c => out.push(c),
    }
  }
  out
}

/// Strips tags (`<br>` become spaces) and decodes common entities.
pub fn strip_tags(html: &str) -> String {
  let mut out = String::with_capacity(html.len());
  let mut in_tag = false;
  let mut tag = String::new();
  let mut chars = html.chars().peekable();
  while let Some(c) = chars.next() {
    match c {
      // "a < b" is not a tag: a letter, `/` or `!` must follow immediately.
      '<'
        if !in_tag
          && chars
            .peek()
            .is_some_and(|n| n.is_ascii_alphabetic() || *n == '/' || *n == '!') =>
      {
        in_tag = true;
        tag.clear();
      }
      '>' if in_tag => {
        in_tag = false;
        if tag
          .trim_start_matches('/')
          .to_ascii_lowercase()
          .starts_with("br")
        {
          out.push(' ');
        }
      }
      c if in_tag => tag.push(c),
      c => out.push(c),
    }
  }
  let decoded = out
    .replace("&nbsp;", " ")
    .replace("&lt;", "<")
    .replace("&gt;", ">")
    .replace("&quot;", "\"")
    .replace("&#x27;", "'")
    .replace("&#39;", "'")
    .replace("&amp;", "&");
  decoded.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn align_class(a: Align) -> &'static str {
  match a {
    Align::Left => "kura-align-left",
    Align::Center => "kura-align-center",
    Align::Right => "kura-align-right",
  }
}

fn size_class(s: ImageSize) -> &'static str {
  match s {
    ImageSize::Small => "kura-size-small",
    ImageSize::Medium => "kura-size-medium",
    ImageSize::Large => "kura-size-large",
    ImageSize::Full => "kura-size-full",
  }
}

/// `<picture>` with several widths (WebP then JPEG). Dimensions avoid layout shift.
fn picture(p: &photos::Model, sizes: &str, alt: &str) -> String {
  let (jpeg, webp) = Media::urls(p);
  let srcset = |u: &MediaUrls| {
    format!(
      "{} 480w, {} 800w, {} 1024w, {} 1600w",
      u.medium, u.medium_large, u.large, u.xlarge
    )
  };
  let dims = match (p.width, p.height) {
    (Some(w), Some(h)) if w > 0 && h > 0 => format!(r#" width="{w}" height="{h}""#),
    _ => String::new(),
  };
  format!(
    r#"<picture><source type="image/webp" srcset="{}" sizes="{sz}"><img src="{}" srcset="{}" sizes="{sz}" alt="{}" loading="lazy" decoding="async"{dims}></picture>"#,
    esc(&srcset(&webp)),
    esc(&jpeg.large),
    esc(&srcset(&jpeg)),
    esc(alt),
    sz = esc(sizes),
  )
}

fn photo_alt(p: &photos::Model, fallback: &str) -> String {
  if !fallback.trim().is_empty() {
    fallback.to_owned()
  } else {
    p.title.clone().unwrap_or_default()
  }
}

struct Ctx<'a> {
  mode: Mode,
  photos: &'a Photos,
}

impl Ctx<'_> {
  fn edit(&self) -> bool {
    self.mode == Mode::Edit
  }

  /// Block attributes (id): editor only.
  fn at(&self, id: &str) -> String {
    if self.edit() {
      format!(r#" data-block="{}""#, esc(id))
    } else {
      String::new()
    }
  }

  /// Prompt text of an empty field: editor only.
  fn ph(&self, text: &str) -> String {
    if self.edit() {
      format!(r#" data-placeholder="{}""#, esc(text))
    } else {
      String::new()
    }
  }

  /// Field editable in place: editor only.
  fn field(&self, name: &str, plain: bool) -> String {
    match (self.edit(), plain) {
      (false, _) => String::new(),
      (true, false) => format!(r#" data-field="{name}""#),
      (true, true) => format!(r#" data-field="{name}" data-plain"#),
    }
  }

  fn placeholder(&self, id: &str, class: &str, hint: &str) -> String {
    format!(
      r#"<div class="{class} kura-empty"{}><p class="kura-placeholder">{}</p></div>"#,
      self.at(id),
      esc(hint)
    )
  }

  fn block(&self, b: &Block) -> String {
    let id = b.id.as_str();
    match &b.kind {
      BlockKind::Heading { level, html } => {
        if html.trim().is_empty() && !self.edit() {
          return String::new();
        }
        format!(
          r#"<h{l}{}{}{}>{}</h{l}>"#,
          self.at(id),
          self.field("html", false),
          self.ph("Heading"),
          html,
          l = level
        )
      }
      BlockKind::Paragraph { html, align } => {
        if html.trim().is_empty() && !self.edit() {
          return String::new();
        }
        format!(
          r#"<p class="{}"{}{}{}>{}</p>"#,
          align_class(*align),
          self.at(id),
          self.field("html", false),
          self.ph("Write your text…"),
          html
        )
      }
      BlockKind::Image {
        photo_id,
        caption,
        size,
        align,
        link,
      } => {
        let Some(photo) = photo_id.and_then(|i| self.photos.get(i)) else {
          return if self.edit() {
            self.placeholder(id, "kura-image", "Choose a photo")
          } else {
            String::new()
          };
        };
        let sizes = match size {
          ImageSize::Small => "(min-width: 600px) 320px, 90vw",
          ImageSize::Medium => "(min-width: 900px) 560px, 90vw",
          ImageSize::Large => "(min-width: 900px) 800px, 100vw",
          ImageSize::Full => "100vw",
        };
        let pic = picture(photo, sizes, &photo_alt(photo, caption));
        let pic = match link.as_deref().filter(|l| !l.is_empty()) {
          Some(l) => format!(r#"<a href="{}">{pic}</a>"#, esc(l)),
          None => pic,
        };
        let cap = if caption.is_empty() && !self.edit() {
          String::new()
        } else {
          format!(
            r#"<figcaption{}{}>{}</figcaption>"#,
            self.field("caption", true),
            self.ph("Caption"),
            esc(caption)
          )
        };
        format!(
          r#"<figure class="kura-image {} {}"{}>{pic}{cap}</figure>"#,
          size_class(*size),
          align_class(*align),
          self.at(id)
        )
      }
      BlockKind::Gallery { photo_ids, columns } => {
        let shown: Vec<&photos::Model> = photo_ids
          .iter()
          .filter_map(|i| self.photos.get(*i))
          .collect();
        if shown.is_empty() {
          return if self.edit() {
            self.placeholder(id, "kura-gallery", "Add photos to the gallery")
          } else {
            String::new()
          };
        }
        let sizes = match columns {
          2 => "(min-width: 900px) 400px, 50vw",
          3 => "(min-width: 900px) 266px, 33vw",
          _ => "(min-width: 900px) 200px, 25vw",
        };
        let items: String = shown
          .iter()
          .map(|p| format!("<figure>{}</figure>", picture(p, sizes, &photo_alt(p, ""))))
          .collect();
        format!(
          r#"<div class="kura-gallery kura-cols-{columns}"{}>{items}</div>"#,
          self.at(id)
        )
      }
      BlockKind::Quote { html, cite } => {
        if html.trim().is_empty() && !self.edit() {
          return String::new();
        }
        let footer = if cite.is_empty() && !self.edit() {
          String::new()
        } else {
          format!(
            r#"<footer{}{}>{}</footer>"#,
            self.field("cite", true),
            self.ph("Author"),
            esc(cite)
          )
        };
        format!(
          r#"<blockquote class="kura-quote"{}><p{}{}>{html}</p>{footer}</blockquote>"#,
          self.at(id),
          self.field("html", false),
          self.ph("Citation")
        )
      }
      BlockKind::List { ordered, items } => {
        if items.iter().all(|i| i.trim().is_empty()) && !self.edit() {
          return String::new();
        }
        let tag = if *ordered { "ol" } else { "ul" };
        let lis: String = if items.is_empty() {
          "<li><br></li>".to_owned()
        } else {
          items.iter().map(|i| format!("<li>{i}</li>")).collect()
        };
        format!(
          r#"<{tag}{}{}>{lis}</{tag}>"#,
          self.at(id),
          self.field("items", false)
        )
      }
      BlockKind::Button {
        label,
        url,
        style,
        align,
      } => {
        if (label.is_empty() || url.is_empty()) && !self.edit() {
          return String::new();
        }
        let style = match style {
          ButtonStyle::Solid => "kura-button--solid",
          ButtonStyle::Outline => "kura-button--outline",
        };
        let href = if url.is_empty() { "#" } else { url.as_str() };
        let text = if label.is_empty() {
          "Button"
        } else {
          label.as_str()
        };
        format!(
          r#"<p class="kura-button-wrap {}"{}><a class="kura-button {style}" href="{}">{}</a></p>"#,
          align_class(*align),
          self.at(id),
          esc(href),
          esc(text)
        )
      }
      BlockKind::Separator => format!(r#"<hr class="kura-separator"{}>"#, self.at(id)),
      BlockKind::MediaText {
        photo_id,
        side,
        html,
      } => {
        let photo = photo_id.and_then(|i| self.photos.get(i));
        if photo.is_none() && html.trim().is_empty() && !self.edit() {
          return String::new();
        }
        let side_class = match side {
          Side::Left => "kura-side-left",
          Side::Right => "kura-side-right",
        };
        let media = match photo {
          Some(p) => format!(
            "<figure>{}</figure>",
            picture(p, "(min-width: 900px) 380px, 100vw", &photo_alt(p, ""))
          ),
          None => {
            r#"<figure class="kura-empty"><p class="kura-placeholder">Choose a photo</p></figure>"#
              .to_owned()
          }
        };
        format!(
          r#"<div class="kura-media-text {side_class}"{}>{media}<p class="kura-media-text__body"{}{}>{html}</p></div>"#,
          self.at(id),
          self.field("html", false),
          self.ph("Write your text…")
        )
      }
      BlockKind::Markdown { source } => {
        if source.trim().is_empty() && !self.edit() {
          return String::new();
        }
        format!(
          r#"<div class="kura-markdown"{}>{}</div>"#,
          self.at(id),
          render_markdown(source)
        )
      }
    }
  }
}

/// HTML of the blocks, end to end. In edit mode, an empty document shows a prompt.
pub fn render_body(doc: &Doc, photos: &Photos, mode: Mode) -> String {
  let ctx = Ctx { mode, photos };
  let html: Vec<String> = doc
    .blocks
    .iter()
    .map(|b| ctx.block(b))
    .filter(|h| !h.is_empty())
    .collect();
  if html.is_empty() && mode == Mode::Edit {
    return r#"<p class="kura-empty-doc" data-empty-doc>Add your first block from the palette on the left.</p>"#
            .to_owned();
  }
  html.join("\n")
}

/// Fallback Markdown: used for the excerpt, the feed and themes that only use `text.content`. Images are not included.
/// An image caption is only included if the photo is visible to this viewer (otherwise it would leak into the public excerpt).
pub fn to_markdown(doc: &Doc, photos: &Photos) -> String {
  let mut parts: Vec<String> = Vec::new();
  for b in &doc.blocks {
    let part = match &b.kind {
      BlockKind::Heading { level, html } => {
        let t = strip_tags(html);
        (!t.is_empty()).then(|| format!("{} {t}", "#".repeat(usize::from(*level))))
      }
      BlockKind::Paragraph { html, .. } | BlockKind::MediaText { html, .. } => {
        let t = strip_tags(html);
        (!t.is_empty()).then_some(t)
      }
      BlockKind::Quote { html, cite } => {
        let t = strip_tags(html);
        (!t.is_empty()).then(|| {
          if cite.is_empty() {
            format!("> {t}")
          } else {
            format!("> {t}\n>\n> — {cite}")
          }
        })
      }
      BlockKind::List { ordered, items } => {
        let lines: Vec<String> = items
          .iter()
          .map(|i| strip_tags(i))
          .filter(|i| !i.is_empty())
          .enumerate()
          .map(|(n, i)| {
            if *ordered {
              format!("{}. {i}", n + 1)
            } else {
              format!("- {i}")
            }
          })
          .collect();
        (!lines.is_empty()).then(|| lines.join("\n"))
      }
      BlockKind::Button { label, url, .. } => {
        (!label.is_empty() && !url.is_empty()).then(|| format!("[{label}]({url})"))
      }
      BlockKind::Separator => Some("---".to_owned()),
      BlockKind::Markdown { source } => (!source.trim().is_empty()).then(|| source.clone()),
      BlockKind::Image {
        caption, photo_id, ..
      } => (!caption.is_empty() && photo_id.and_then(|i| photos.get(i)).is_some())
        .then(|| caption.clone()),
      BlockKind::Gallery { .. } => None,
    };
    parts.extend(part);
  }
  parts.join("\n\n")
}
