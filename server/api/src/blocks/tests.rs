use serde_json::json;

use super::render::{Mode, Photos, render_body, strip_tags, to_markdown};
use super::*;

fn doc(blocks: serde_json::Value) -> Doc {
  Doc::parse(json!({ "version": 1, "blocks": blocks })).expect("valid document")
}

fn html(d: &Doc, mode: Mode) -> String {
  render_body(d, &Photos::default(), mode)
}

#[test]
fn parses_every_block_type_with_defaults() {
  let d = doc(json!([
      { "id": "a", "type": "heading", "html": "Titre" },
      { "id": "b", "type": "paragraph", "html": "Texte" },
      { "id": "c", "type": "image" },
      { "id": "d", "type": "gallery" },
      { "id": "e", "type": "quote", "html": "Citation" },
      { "id": "f", "type": "list", "items": ["one", "two"] },
      { "id": "g", "type": "button", "label": "Go", "url": "/contact" },
      { "id": "h", "type": "separator" },
      { "id": "i", "type": "media_text", "html": "x" },
      { "id": "j", "type": "markdown", "source": "# Ancien" },
  ]));
  assert_eq!(d.blocks.len(), 10);
  assert!(matches!(
    d.blocks[0].kind,
    BlockKind::Heading { level: 2, .. }
  ));
  assert!(matches!(
    d.blocks[3].kind,
    BlockKind::Gallery { columns: 3, .. }
  ));
}

#[test]
fn rejects_unknown_types_bad_ids_and_duplicates() {
  assert!(Doc::parse(json!({ "blocks": [{ "id": "a", "type": "script" }] })).is_err());
  assert!(Doc::parse(json!({ "blocks": [{ "id": "a b", "type": "separator" }] })).is_err());
  assert!(Doc::parse(json!({ "blocks": [{ "id": "", "type": "separator" }] })).is_err());
  let dup =
    json!({ "blocks": [{ "id": "a", "type": "separator" }, { "id": "a", "type": "separator" }] });
  assert!(Doc::parse(dup).unwrap_err().contains("duplicate"));
  assert!(Doc::parse(json!({ "version": 2, "blocks": [] })).is_err());
}

#[test]
fn enforces_limits() {
  let many: Vec<_> = (0..=MAX_BLOCKS)
    .map(|i| json!({ "id": format!("b{i}"), "type": "separator" }))
    .collect();
  assert!(
    Doc::parse(json!({ "blocks": many }))
      .unwrap_err()
      .contains("too many blocks")
  );
  let long = "a".repeat(20_001);
  assert!(
    Doc::parse(json!({ "blocks": [{ "id": "a", "type": "paragraph", "html": long }] })).is_err()
  );
  let gallery: Vec<i32> = (1..=61).collect();
  assert!(
    Doc::parse(json!({ "blocks": [{ "id": "a", "type": "gallery", "photo_ids": gallery }] }))
      .is_err()
  );
}

#[test]
fn clamps_levels_and_columns() {
  let d = doc(json!([
      { "id": "a", "type": "heading", "level": 1, "html": "x" },
      { "id": "b", "type": "heading", "level": 9, "html": "x" },
      { "id": "c", "type": "gallery", "columns": 9 },
  ]));
  assert!(matches!(
    d.blocks[0].kind,
    BlockKind::Heading { level: 2, .. }
  ));
  assert!(matches!(
    d.blocks[1].kind,
    BlockKind::Heading { level: 4, .. }
  ));
  assert!(matches!(
    d.blocks[2].kind,
    BlockKind::Gallery { columns: 4, .. }
  ));
}

#[test]
fn inline_html_keeps_formatting_and_drops_everything_else() {
  let d = doc(json!([{ "id": "a", "type": "paragraph", "html":
        "<strong>gras</strong> <em onclick=\"x()\">it</em><script>alert(1)</script><img src=x onerror=alert(1)><a href=\"javascript:alert(1)\">mal</a> <a href=\"https://exemple.fr\" onclick=\"x()\">bien</a><div style=\"color:red\">bloc</div>" }]));
  let out = html(&d, Mode::Published);
  assert!(out.contains("<strong>gras</strong>"), "{out}");
  assert!(out.contains("<em>it</em>"), "{out}");
  assert!(out.contains(r#"href="https://exemple.fr""#), "{out}");
  for forbidden in [
    "<script",
    "alert(1)</",
    "onerror",
    "onclick",
    "javascript:",
    "<img",
    "style=",
  ] {
    assert!(!out.contains(forbidden), "\"{forbidden}\" remains: {out}");
  }
  assert!(out.contains("noopener"), "{out}");
}

#[test]
fn normalizing_twice_changes_nothing() {
  let once =
    doc(json!([{ "id": "a", "type": "paragraph", "html": "<b>x</b> &amp; <a href=\"/a\">y</a>" }]));
  let twice = once.clone().normalize().unwrap();
  assert_eq!(once, twice);
}

#[test]
fn urls_are_checked() {
  for ok in [
    "https://a.fr/x?y=1",
    "http://a.fr",
    "mailto:a@b.fr",
    "/albums",
    "#haut",
  ] {
    assert!(checked_url(ok).is_ok(), "{ok}");
  }
  for bad in [
    "javascript:alert(1)",
    "JaVaScRiPt:x",
    "data:text/html,x",
    "//evil.example",
    "/\\evil.example",
    "https:\\\\evil.example",
    "ftp://x",
    "a b",
    "vbscript:x",
    "",
  ] {
    assert!(checked_url(bad).is_err(), "{bad}");
  }
  let bad_button = json!({ "blocks": [{ "id": "a", "type": "button", "label": "x", "url": "javascript:alert(1)" }] });
  assert!(Doc::parse(bad_button).is_err());
  let bad_link = json!({ "blocks": [{ "id": "a", "type": "image", "link": "data:text/html,x" }] });
  assert!(Doc::parse(bad_link).is_err());
}

#[test]
fn plain_fields_cannot_carry_markup() {
  let d = doc(json!([
      { "id": "a", "type": "quote", "html": "x", "cite": "<script>alert(1)</script>Moi" },
      { "id": "b", "type": "button", "label": "<b>Go</b>", "url": "/x" },
  ]));
  let out = html(&d, Mode::Published);
  assert!(!out.contains("<script"), "{out}");
  assert!(out.contains("Moi"), "{out}");
  assert!(out.contains(">Go<"), "{out}");
  assert!(!out.contains("<b>Go"), "{out}");
}

#[test]
fn markdown_blocks_never_carry_raw_html() {
  let d = doc(
    json!([{ "id": "a", "type": "markdown", "source": "# Salut\n\n<script>alert(1)</script>\n\n[x](javascript:alert(1))" }]),
  );
  let out = html(&d, Mode::Published);
  assert!(out.contains("<h1>Salut</h1>"), "{out}");
  assert!(!out.contains("<script"), "{out}");
  assert!(!out.contains("javascript:"), "{out}");
}

#[test]
fn published_html_has_no_editor_attributes_and_skips_empty_blocks() {
  let d = doc(json!([
      { "id": "a", "type": "heading", "html": "Bonjour" },
      { "id": "b", "type": "paragraph", "html": "" },
      { "id": "c", "type": "image" },
      { "id": "d", "type": "button", "label": "", "url": "" },
      { "id": "e", "type": "separator" },
  ]));
  let out = html(&d, Mode::Published);
  assert!(
    out.contains("<h2>Bonjour</h2>") || out.contains("<h2 "),
    "{out}"
  );
  assert!(!out.contains("data-block"), "{out}");
  assert!(!out.contains("data-field"), "{out}");
  assert!(!out.contains("kura-empty"), "{out}");
  assert!(!out.contains("<p"), "{out}");
  assert!(out.contains("kura-separator"));
}

#[test]
fn edit_html_marks_blocks_fields_and_empty_ones() {
  let d = doc(json!([
      { "id": "t1", "type": "heading", "html": "Bonjour" },
      { "id": "p1", "type": "paragraph", "html": "" },
      { "id": "i1", "type": "image" },
      { "id": "l1", "type": "list", "items": [] },
  ]));
  let out = html(&d, Mode::Edit);
  for expected in [
    r#"data-block="t1""#,
    r#"data-block="p1""#,
    r#"data-block="i1""#,
    r#"data-block="l1""#,
    r#"data-field="html""#,
    r#"data-field="items""#,
    "kura-empty",
    "Choose a photo",
  ] {
    assert!(out.contains(expected), "\"{expected}\" missing: {out}");
  }
  let empty = html(&Doc::empty(), Mode::Edit);
  assert!(empty.contains("data-empty-doc"), "{empty}");
  assert_eq!(html(&Doc::empty(), Mode::Published), "");
}

#[test]
fn legacy_markdown_document_renders_like_before() {
  let d = Doc::from_markdown("A **word**.");
  assert_eq!(d.blocks.len(), 1);
  assert!(html(&d, Mode::Published).contains("<strong>word</strong>"));
  assert_eq!(to_markdown(&d, &Photos::default()), "A **word**.");
}

#[test]
fn markdown_fallback_keeps_the_text() {
  let d = doc(json!([
      { "id": "a", "type": "heading", "level": 3, "html": "Titre <em>fort</em>" },
      { "id": "b", "type": "paragraph", "html": "One &amp; two<br>three" },
      { "id": "c", "type": "list", "ordered": true, "items": ["a", "", "b"] },
      { "id": "d", "type": "quote", "html": "Dit", "cite": "Moi" },
      { "id": "e", "type": "button", "label": "Lire", "url": "/x" },
      { "id": "f", "type": "separator" },
      { "id": "g", "type": "gallery", "photo_ids": [1, 2] },
  ]));
  let md = to_markdown(&d, &Photos::default());
  assert_eq!(
    md,
    "### Titre fort\n\nOne & two three\n\n1. a\n2. b\n\n> Dit\n>\n> — Moi\n\n[Lire](/x)\n\n---"
  );
}

#[test]
fn photo_ids_are_collected_once() {
  let d = doc(json!([
      { "id": "a", "type": "image", "photo_id": 3 },
      { "id": "b", "type": "gallery", "photo_ids": [3, 1, 2] },
      { "id": "c", "type": "media_text", "photo_id": 1, "html": "" },
  ]));
  assert_eq!(d.photo_ids(), vec![1, 2, 3]);
}

#[test]
fn strip_tags_decodes_entities() {
  assert_eq!(
    strip_tags("a&nbsp;<b>b</b>&lt;c&gt; &amp;amp;"),
    "a b<c> &amp;"
  );
  assert_eq!(strip_tags("x<br/>y"), "x y");
}
