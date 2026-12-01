//! Reproductions of reported defects. Each test pins the behaviour as it is
//! today, so a green run means "reproduced"; the fix flips the assertion.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use lexn_core::{BoxStroke, Document};

use crate::keymap::Keymap;
use crate::md_preview::render_markdown;
use crate::menu::menu_items;
use crate::soft_wrap::build_visual_rows;

const TABLE: &str =
    "| Feature | nano | lexn |\n| --- | --- | --- |\n| Dual-pane file manager | no | yes |\n";

#[test]
fn soft_wrap_breaks_a_table_row_apart() {
    let doc = Document::from_text(TABLE);
    let rows = build_visual_rows(&doc, 20, true);
    assert!(rows.iter().filter(|r| r.line == 2).count() > 1);
}

#[test]
fn md_view_table_has_no_borders_and_ragged_columns() {
    let lines: Vec<String> = render_markdown(TABLE, 100)
        .iter()
        .map(|l| l.plain())
        .collect();
    assert!(lines.iter().all(|l| !l.contains('│') && !l.contains('|')));
    let head = lines.iter().find(|l| l.contains("Feature")).unwrap();
    let body = lines.iter().find(|l| l.contains("Dual-pane")).unwrap();
    assert_ne!(head.find("nano"), body.find("no"), "{lines:?}");
}

#[test]
fn wrap_counts_chars_not_terminal_cells() {
    // Ten emoji take twenty cells, yet stay on one ten-cell row.
    let doc = Document::from_text("✅✅✅✅✅✅✅✅✅✅");
    assert_eq!(build_visual_rows(&doc, 10, true).len(), 1);
}

#[test]
fn box_draw_vertical_strokes_run_sideways() {
    let mut doc = Document::new();
    doc.insert_box_stroke(BoxStroke::V);
    doc.insert_box_stroke(BoxStroke::V);
    assert_eq!(doc.len_lines(), 1, "{:?}", doc.to_string_doc());
}

#[test]
fn box_draw_rewrites_text_and_leaves_the_cursor_inside_a_char() {
    let mut doc = Document::from_text("-ab");
    doc.set_line_char_col(0, 1);
    doc.insert_box_stroke(BoxStroke::H);
    let text = doc.to_string_doc();
    assert_eq!(text, "──b", "the typed minus was replaced too");
    assert!(
        !text.is_char_boundary(doc.cursor.byte),
        "{}",
        doc.cursor.byte
    );
}

#[test]
fn box_draw_stroke_needs_several_undos() {
    let mut doc = Document::from_text("-ab");
    doc.set_line_char_col(0, 1);
    doc.insert_box_stroke(BoxStroke::H);
    doc.undo();
    assert_ne!(doc.to_string_doc(), "-ab");
}

#[test]
fn no_way_to_close_a_document() {
    let key = KeyEvent::new(KeyCode::Char('w'), KeyModifiers::CONTROL);
    assert_eq!(Keymap::default_lexn().resolve(key, false), None);
    for menu in 0..7 {
        assert!(menu_items(menu).iter().all(|i| !i.contains("close")));
    }
}
