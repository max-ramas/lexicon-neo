//! Block extract / delete / shift — operates on text coords only (no gutter).

use crate::document::Document;
use crate::selection::{Selection, SelectionKind};

/// Text taken from a selection for the pocket (no gutter, no syntax).
#[derive(Debug, Clone)]
pub struct BlockFragment {
    pub text: String,
    pub kind: SelectionKind,
}

impl Document {
    pub fn selection_fragment(&self) -> Option<BlockFragment> {
        let sel = self.selection.as_ref()?.normalized();
        match sel {
            Selection::Linear(r) => {
                if r.start >= r.end {
                    return None;
                }
                Some(BlockFragment {
                    text: self.text_slice_string(r.start, r.end),
                    kind: SelectionKind::Linear,
                })
            }
            Selection::Rect {
                start_line,
                end_line,
                start_col,
                end_col,
            } => {
                let (c0, c1) = if start_col <= end_col {
                    (start_col, end_col)
                } else {
                    (end_col, start_col)
                };
                if c0 == c1 {
                    return None;
                }
                let mut lines = Vec::new();
                for line in start_line..=end_line {
                    lines.push(self.line_chars_slice(line, c0, c1));
                }
                Some(BlockFragment {
                    text: lines.join("\n"),
                    kind: SelectionKind::Rect,
                })
            }
        }
    }

    /// Delete current selection; cursor moves to selection start.
    pub fn delete_selection(&mut self) -> bool {
        let Some(sel) = self.selection.clone().map(|s| s.normalized()) else {
            return false;
        };
        match sel {
            Selection::Linear(r) => {
                if r.start >= r.end {
                    return false;
                }
                self.delete_range(r.start, r.end);
                self.selection = None;
                true
            }
            Selection::Rect {
                start_line,
                end_line,
                start_col,
                end_col,
            } => {
                let (c0, c1) = ordered_cols(start_col, end_col);
                if c0 == c1 {
                    return false;
                }
                // Delete bottom-up so byte offsets stay valid.
                for line in (start_line..=end_line).rev() {
                    if let Some((a, b)) = self.line_char_byte_range(line, c0, c1) {
                        self.delete_range(a, b);
                    }
                }
                self.selection = None;
                let (start, _) = self.line_byte_range(start_line).unwrap_or((0, 0));
                self.cursor.byte = self.byte_at_line_char(start_line, c0).unwrap_or(start);
                true
            }
        }
    }

    /// Shift each selected line (linear: whole lines in range; rect: columns) by `delta` spaces.
    pub fn shift_selection(&mut self, delta: isize) {
        let Some(sel) = self.selection.clone().map(|s| s.normalized()) else {
            return;
        };
        match sel {
            Selection::Linear(r) => {
                let start_line = self.rope.byte_to_line(r.start.min(self.len_bytes()));
                let end_byte = r.end.min(self.len_bytes()).saturating_sub(1);
                let end_line = self.rope.byte_to_line(end_byte);
                for line in (start_line..=end_line).rev() {
                    self.shift_line(line, delta);
                }
            }
            Selection::Rect {
                start_line,
                end_line,
                ..
            } => {
                for line in (start_line..=end_line).rev() {
                    self.shift_line(line, delta);
                }
            }
        }
    }

    fn shift_line(&mut self, line: usize, delta: isize) {
        let Some((start, end)) = self.line_byte_range(line) else {
            return;
        };
        if delta > 0 {
            let pad = " ".repeat(delta as usize);
            let pos = start;
            self.cursor.byte = pos;
            self.insert(&pad);
            // restore rough selection not attempted here
            let _ = end;
        } else if delta < 0 {
            let n = (-delta) as usize;
            let line_text = self.text_slice_string(start, end);
            let trim = line_text.chars().take(n).take_while(|c| *c == ' ').count();
            if trim > 0 {
                let end_del = self.byte_at_line_char(line, trim).unwrap_or(start);
                self.delete_range(start, end_del);
            }
        }
    }

    pub fn line_chars_slice(&self, line: usize, start_col: usize, end_col: usize) -> String {
        let Some((start, end)) = self.line_byte_range(line) else {
            return String::new();
        };
        let mut s = self.text_slice_string(start, end);
        if s.ends_with('\n') {
            s.pop();
            if s.ends_with('\r') {
                s.pop();
            }
        }
        s.chars()
            .skip(start_col)
            .take(end_col.saturating_sub(start_col))
            .collect()
    }

    pub fn line_char_byte_range(
        &self,
        line: usize,
        start_col: usize,
        end_col: usize,
    ) -> Option<(usize, usize)> {
        let a = self.byte_at_line_char(line, start_col)?;
        let b = self.byte_at_line_char(line, end_col)?;
        Some((a.min(b), a.max(b)))
    }

    pub fn byte_at_line_char(&self, line: usize, col: usize) -> Option<usize> {
        let (start, end) = self.line_byte_range(line)?;
        let slice = self.rope.byte_slice(start..end);
        let mut byte = start;
        for (chars, ch) in slice.chars().enumerate() {
            if chars == col {
                return Some(byte);
            }
            if ch == '\n' || ch == '\r' {
                break;
            }
            byte += ch.len_utf8();
        }
        Some(byte.min(end))
    }

    pub fn cursor_line_char_col(&self) -> (usize, usize) {
        let line = self
            .rope
            .byte_to_line(self.cursor.byte.min(self.len_bytes()));
        let line_start = self.rope.line_to_byte(line);
        let col = self
            .rope
            .byte_slice(line_start..self.cursor.byte.min(self.len_bytes()))
            .chars()
            .filter(|c| *c != '\n' && *c != '\r')
            .count();
        (line, col)
    }
}

fn ordered_cols(a: usize, b: usize) -> (usize, usize) {
    if a <= b { (a, b) } else { (b, a) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::selection::Selection;

    #[test]
    fn linear_fragment_and_delete() {
        let mut doc = Document::from_text("hello world");
        doc.selection = Some(Selection::Linear(0..5));
        let frag = doc.selection_fragment().unwrap();
        assert_eq!(frag.text, "hello");
        assert!(doc.delete_selection());
        assert_eq!(doc.rope.to_string(), " world");
    }

    #[test]
    fn rect_fragment() {
        let mut doc = Document::from_text("abcd\nefgh\n");
        doc.selection = Some(Selection::Rect {
            start_line: 0,
            end_line: 1,
            start_col: 1,
            end_col: 3,
        });
        let frag = doc.selection_fragment().unwrap();
        assert_eq!(frag.text, "bc\nfg");
        assert_eq!(frag.kind, SelectionKind::Rect);
    }
}
