//! Soft-wrap visual rows: logical line ↔ screen rows (paragraph gutter).

use lexn_core::{Document, char_cells, str_cells, table_lines};

/// One screen row produced by soft-wrap (or a whole logical line when wrap is off).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VisualRow {
    pub line: usize,
    /// Char offset into the logical line (0 = paragraph start → show gutter number).
    pub start_col: usize,
    /// Exclusive char end.
    pub end_col: usize,
    /// Pans sideways with the horizontal scroll: every row when wrap is off,
    /// table rows (which are never wrapped) when it is on.
    pub pan: bool,
}

/// Strip a trailing `\n` / `\r\n` from a line slice string.
pub fn line_display(doc: &Document, line: usize) -> String {
    let Some((s, e)) = doc.line_byte_range(line) else {
        return String::new();
    };
    let mut t = doc.text_slice_string(s, e);
    if t.ends_with('\n') {
        t.pop();
        if t.ends_with('\r') {
            t.pop();
        }
    }
    t
}

/// Prefer a word break within `width` cells; hard-break only when no space.
pub(crate) fn wrap_end(chars: &[char], start: usize, width: usize) -> usize {
    let n = chars.len();
    let mut cells = 0;
    let mut hard = start;
    while hard < n {
        cells += char_cells(chars[hard]);
        // A char wider than the whole row still gets one.
        if cells > width && hard > start {
            break;
        }
        hard += 1;
    }
    if hard >= n {
        return n;
    }
    // Look back for last whitespace so long tokens still hard-wrap.
    if let Some(rel) = chars[start..hard].iter().rposition(|c| c.is_whitespace()) {
        return start + rel + 1;
    }
    hard
}

/// Build visual rows for the document at `text_width` columns. Table rows are
/// kept whole: wrapping them would tear the vertical borders apart.
pub fn build_visual_rows(doc: &Document, text_width: usize, soft_wrap: bool) -> Vec<VisualRow> {
    let width = text_width.max(1);
    let total = doc.len_lines().max(1);
    let lines: Vec<String> = (0..total).map(|line| line_display(doc, line)).collect();
    let markdown = doc.language == "markdown";
    let tables = if soft_wrap {
        table_lines(&lines, markdown)
    } else {
        vec![true; total]
    };
    let mut out = Vec::new();
    for (line, s) in lines.iter().enumerate() {
        let chars: Vec<char> = s.chars().collect();
        let n = chars.len();
        let pan = tables[line];
        if pan || str_cells(s) <= width {
            out.push(VisualRow {
                line,
                start_col: 0,
                end_col: n,
                pan,
            });
            continue;
        }
        let mut c = 0;
        while c < n {
            let end = wrap_end(&chars, c, width);
            out.push(VisualRow {
                line,
                start_col: c,
                end_col: end,
                pan,
            });
            c = end;
        }
    }
    out
}

/// Index of the visual row that contains `(line, col)`.
pub fn visual_row_index(rows: &[VisualRow], line: usize, col: usize) -> usize {
    rows.iter()
        .rposition(|r| r.line == line && r.start_col <= col)
        .unwrap_or(0)
}

/// Wrap a plain string into chunks of at most `width` chars (for MD preview).
pub fn wrap_plain(s: &str, width: usize) -> Vec<String> {
    let width = width.max(1);
    let chars: Vec<char> = s.chars().collect();
    if chars.is_empty() {
        return vec![String::new()];
    }
    if str_cells(s) <= width {
        return vec![s.to_string()];
    }
    let mut out = Vec::new();
    let mut c = 0;
    while c < chars.len() {
        let end = wrap_end(&chars, c, width);
        out.push(chars[c..end].iter().collect());
        c = end;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use lexn_core::Document;

    #[test]
    fn wrap_splits_long_line() {
        let doc = Document::from_text("abcdefghij");
        let rows = build_visual_rows(&doc, 4, true);
        assert_eq!(rows.len(), 3);
        assert_eq!(
            rows[0],
            VisualRow {
                line: 0,
                start_col: 0,
                end_col: 4,
                pan: false,
            }
        );
        assert_eq!(rows[2].start_col, 8);
    }

    #[test]
    fn wrap_prefers_word_break() {
        let doc = Document::from_text("hello world again");
        let rows = build_visual_rows(&doc, 10, true);
        assert_eq!(rows[0].end_col, 6); // after "hello "
        assert_eq!(rows[1].start_col, 6);
    }

    #[test]
    fn no_wrap_one_row() {
        let doc = Document::from_text("abcdefghij");
        let rows = build_visual_rows(&doc, 4, false);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].end_col, 10);
    }

    #[test]
    fn empty_line_still_one_row() {
        let doc = Document::from_text("a\n\nb");
        let rows = build_visual_rows(&doc, 80, true);
        assert!(
            rows.iter()
                .any(|r| r.line == 1 && r.start_col == 0 && r.end_col == 0)
        );
    }

    #[test]
    fn wrap_counts_cells() {
        let doc = Document::from_text("✅✅✅✅✅✅✅✅✅✅");
        let rows = build_visual_rows(&doc, 10, true);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].end_col, 5);
    }

    #[test]
    fn table_rows_are_not_wrapped() {
        let mut doc = Document::from_text("a long line of prose\n| a long | table row |\n");
        doc.language = "markdown".into();
        let rows = build_visual_rows(&doc, 8, true);
        assert!(rows.iter().filter(|r| r.line == 0).count() > 1);
        let table: Vec<_> = rows.iter().filter(|r| r.line == 1).collect();
        assert_eq!(table.len(), 1);
        assert!(table[0].pan);
    }
}
