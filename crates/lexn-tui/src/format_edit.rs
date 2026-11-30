//! Markup wrap/unwrap and paragraph align — kept out of `App` for SRP.

use lexn_core::{Document, MarkupAttr, Selection};

/// Which markup to toggle on the selection / word.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkupKind {
    Bold,
    Italic,
    Underline,
    Code,
}

impl MarkupKind {
    pub fn md_delimiters(self) -> (&'static str, &'static str) {
        match self {
            Self::Bold => ("**", "**"),
            Self::Italic => ("*", "*"),
            Self::Underline => ("<u>", "</u>"),
            Self::Code => ("`", "`"),
        }
    }

    pub fn lex_attr(self) -> Option<MarkupAttr> {
        match self {
            Self::Bold => Some(MarkupAttr::Bold),
            Self::Italic => Some(MarkupAttr::Italic),
            Self::Underline => Some(MarkupAttr::Underline),
            Self::Code => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AlignKind {
    Left,
    Center,
    Right,
    Justify,
    Reflow,
}

pub fn wrap_or_unwrap(s: &str, left: &str, right: &str) -> String {
    if let Some(inner) = s
        .strip_prefix(left)
        .and_then(|rest| rest.strip_suffix(right))
    {
        inner.to_string()
    } else {
        format!("{left}{s}{right}")
    }
}

/// Apply markup to `doc`. `prefer_md_markers` forces Markdown delimiters (`.md` / MD view / code).
/// Returns `true` if anything changed.
pub fn apply_markup(doc: &mut Document, kind: MarkupKind, prefer_md_markers: bool) -> bool {
    let Some(r) = doc.markup_target_range() else {
        return false;
    };
    if prefer_md_markers || matches!(kind, MarkupKind::Code) {
        let (left, right) = kind.md_delimiters();
        let old = doc.text_slice_string(r.start, r.end);
        let new = wrap_or_unwrap(&old, left, right);
        doc.cursor.byte = r.start;
        doc.delete_range(r.start, r.end);
        doc.insert(&new);
        let end = r.start + new.len();
        doc.selection = Some(Selection::Linear(r.start..end));
        return true;
    }
    let Some(attr) = kind.lex_attr() else {
        return false;
    };
    doc.toggle_markup_selection(attr)
}

pub fn apply_align(doc: &mut Document, kind: AlignKind, width: usize) {
    let w = width.max(8);
    match kind {
        AlignKind::Left => doc.left_align_lines(w),
        AlignKind::Center => doc.center_lines(w),
        AlignKind::Right => doc.right_align_lines(w),
        AlignKind::Justify => doc.justify_paragraph(w),
        AlignKind::Reflow => doc.format_paragraph(w),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrap_toggles() {
        assert_eq!(wrap_or_unwrap("hi", "**", "**"), "**hi**");
        assert_eq!(wrap_or_unwrap("**hi**", "**", "**"), "hi");
    }

    #[test]
    fn md_bold_on_word() {
        let mut doc = Document::from_text("hello world");
        doc.cursor.byte = 0;
        assert!(apply_markup(&mut doc, MarkupKind::Bold, true));
        assert_eq!(doc.to_string_doc(), "**hello** world");
    }
}
