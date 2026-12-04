//! Block-based text editor.
//!
//! A text is a JSON **document**: a sequence of typed blocks (heading, paragraph, image, gallery…).
//! The client never supplies free HTML:
//!
//! - the "rich" text of a block (`html`) keeps only a few inline tags (bold, italic, link…),
//!   cleaned by `ammonia`;
//! - every other value is escaped at render time; links only accept `http(s)`, `mailto:` and
//!   site paths;
//! - the published HTML is produced here, by the server, with the same code for the preview ([`Mode::Edit`], which
//!   only adds `data-*` attributes) and for publication.
//!
//! Blocks only use classes (`kura-*`), never inline styles: the CSP of the site and the admin stays strict.

mod render;

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

pub use render::{Mode, Photos, load_photos, render_body, to_markdown};

pub const MAX_BLOCKS: usize = 300;
const MAX_HTML: usize = 20_000;
const MAX_MARKDOWN: usize = 100_000;
const MAX_ITEMS: usize = 100;
const MAX_GALLERY: usize = 60;
const MAX_TEXT: usize = 500;
const MAX_URL: usize = 2_000;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Doc {
  #[serde(default = "version_one")]
  pub version: u32,
  pub blocks: Vec<Block>,
}

fn version_one() -> u32 {
  1
}

impl Doc {
  pub fn empty() -> Self {
    Self {
      version: 1,
      blocks: vec![],
    }
  }

  /// Document of an old Markdown text: a single block, rendered as before.
  pub fn from_markdown(source: &str) -> Self {
    Self {
      version: 1,
      blocks: vec![Block {
        id: "legacy".into(),
        kind: BlockKind::Markdown {
          source: source.to_owned(),
        },
      }],
    }
  }

  /// Ids of every photo referenced.
  pub fn photo_ids(&self) -> Vec<i32> {
    let mut ids = Vec::new();
    for b in &self.blocks {
      match &b.kind {
        BlockKind::Image { photo_id, .. } | BlockKind::MediaText { photo_id, .. } => {
          ids.extend(photo_id)
        }
        BlockKind::Gallery { photo_ids, .. } => ids.extend(photo_ids),
        _ => {}
      }
    }
    ids.sort_unstable();
    ids.dedup();
    ids
  }

  /// Reads a JSON document, validates and cleans it. The error is a message meant for the user.
  pub fn parse(value: serde_json::Value) -> Result<Self, String> {
    let doc: Self = serde_json::from_value(value).map_err(|e| format!("invalid document: {e}"))?;
    doc.normalize()
  }

  /// Validates limits, cleans rich text and links. Idempotent.
  pub fn normalize(mut self) -> Result<Self, String> {
    if self.version != 1 {
      return Err(format!("unsupported document version: {}", self.version));
    }
    if self.blocks.len() > MAX_BLOCKS {
      return Err(format!("too many blocks (maximum {MAX_BLOCKS})"));
    }
    let mut seen = HashSet::new();
    for b in &mut self.blocks {
      let id_ok = !b.id.is_empty()
        && b.id.len() <= 40
        && b
          .id
          .chars()
          .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
      if !id_ok {
        return Err("invalid block id".into());
      }
      if !seen.insert(b.id.clone()) {
        return Err(format!("duplicate block id: {}", b.id));
      }
      b.kind.normalize()?;
    }
    Ok(self)
  }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Block {
  pub id: String,
  #[serde(flatten)]
  pub kind: BlockKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Align {
  #[default]
  Left,
  Center,
  Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ImageSize {
  Small,
  #[default]
  Medium,
  Large,
  Full,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
  #[default]
  Left,
  Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ButtonStyle {
  #[default]
  Solid,
  Outline,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum BlockKind {
  Heading {
    #[serde(default = "default_level")]
    level: u8,
    #[serde(default)]
    html: String,
  },
  Paragraph {
    #[serde(default)]
    html: String,
    #[serde(default)]
    align: Align,
  },
  Image {
    #[serde(default)]
    photo_id: Option<i32>,
    #[serde(default)]
    caption: String,
    #[serde(default)]
    size: ImageSize,
    #[serde(default)]
    align: Align,
    #[serde(default)]
    link: Option<String>,
  },
  Gallery {
    #[serde(default)]
    photo_ids: Vec<i32>,
    #[serde(default = "default_columns")]
    columns: u8,
  },
  Quote {
    #[serde(default)]
    html: String,
    #[serde(default)]
    cite: String,
  },
  List {
    #[serde(default)]
    ordered: bool,
    #[serde(default)]
    items: Vec<String>,
  },
  Button {
    #[serde(default)]
    label: String,
    #[serde(default)]
    url: String,
    #[serde(default)]
    style: ButtonStyle,
    #[serde(default)]
    align: Align,
  },
  Separator,
  MediaText {
    #[serde(default)]
    photo_id: Option<i32>,
    #[serde(default)]
    side: Side,
    #[serde(default)]
    html: String,
  },
  /// Markdown content: a text whose `content` was written through the API, or before the block editor.
  Markdown {
    #[serde(default)]
    source: String,
  },
}

fn default_level() -> u8 {
  2
}

fn default_columns() -> u8 {
  3
}

impl BlockKind {
  fn normalize(&mut self) -> Result<(), String> {
    match self {
      Self::Heading { level, html } => {
        *level = (*level).clamp(2, 4);
        *html = clean_inline(html)?;
      }
      Self::Paragraph { html, .. } | Self::MediaText { html, .. } => *html = clean_inline(html)?,
      Self::Quote { html, cite } => {
        *html = clean_inline(html)?;
        *cite = plain_text(cite, "citation")?;
      }
      Self::Image { caption, link, .. } => {
        *caption = plain_text(caption, "caption")?;
        *link = match link.take().map(|l| l.trim().to_owned()) {
          Some(l) if !l.is_empty() => Some(checked_url(&l)?),
          _ => None,
        };
      }
      Self::Gallery {
        photo_ids, columns, ..
      } => {
        if photo_ids.len() > MAX_GALLERY {
          return Err(format!("gallery too large (maximum {MAX_GALLERY} photos)"));
        }
        *columns = (*columns).clamp(2, 4);
      }
      Self::List { items, .. } => {
        if items.len() > MAX_ITEMS {
          return Err(format!("list too long (maximum {MAX_ITEMS} items)"));
        }
        for item in items.iter_mut() {
          *item = clean_inline(item)?;
        }
      }
      Self::Button { label, url, .. } => {
        *label = plain_text(label, "button")?;
        let trimmed = url.trim().to_owned();
        *url = if trimmed.is_empty() {
          String::new()
        } else {
          checked_url(&trimmed)?
        };
      }
      Self::Markdown { source } => {
        if source.chars().count() > MAX_MARKDOWN {
          return Err("Markdown text too long".into());
        }
      }
      Self::Separator => {}
    }
    Ok(())
  }
}

/// Plain text (caption, quote, label): no tags, bounded.
fn plain_text(s: &str, what: &str) -> Result<String, String> {
  let cleaned = render::strip_tags(s);
  if cleaned.chars().count() > MAX_TEXT {
    return Err(format!("{what} too long (maximum {MAX_TEXT} characters)"));
  }
  Ok(cleaned)
}

/// Rich text: only inline tags are kept; links are restricted to safe addresses.
pub fn clean_inline(html: &str) -> Result<String, String> {
  if html.chars().count() > MAX_HTML {
    return Err(format!(
      "text too long (maximum {MAX_HTML} characters per block)"
    ));
  }
  let tags: HashSet<&str> = [
    "strong", "b", "em", "i", "u", "s", "a", "br", "code", "sup", "sub",
  ]
  .into_iter()
  .collect();
  let attrs: HashMap<&str, HashSet<&str>> = HashMap::from([("a", ["href"].into_iter().collect())]);
  let schemes: HashSet<&str> = ["http", "https", "mailto"].into_iter().collect();
  Ok(
    ammonia::Builder::new()
      .tags(tags)
      .tag_attributes(attrs)
      .generic_attributes(HashSet::new())
      .url_schemes(schemes)
      .link_rel(Some("noopener noreferrer"))
      .clean(html)
      .to_string(),
  )
}

/// Accepted link address: `http(s)://…`, `mailto:…` or a site path (`/about`, `#anchor`).
pub fn checked_url(url: &str) -> Result<String, String> {
  // `\`: browsers read `/\evil.example` like `//evil.example` (another site).
  if url.len() > MAX_URL
    || url
      .chars()
      .any(|c| c.is_control() || c.is_whitespace() || c == '\\')
  {
    return Err("invalid link address".into());
  }
  let lower = url.to_ascii_lowercase();
  let ok = lower.starts_with("http://")
    || lower.starts_with("https://")
    || lower.starts_with("mailto:")
    || (url.starts_with('/') && !url.starts_with("//"))
    || url.starts_with('#');
  if ok {
    Ok(url.to_owned())
  } else {
    Err(format!(
      "link address not allowed: \"{url}\" (http, https, mailto or site path)"
    ))
  }
}

#[cfg(test)]
mod tests;
