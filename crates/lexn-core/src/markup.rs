//! Durable document formatting (Lexicon .lex / manual), separate from syntax HL.

use std::ops::Range;

/// Lexicon-style text attributes stored with the document.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MarkupAttr {
    Bold,
    Italic,
    Underline,
    /// Font slot 0–9 as in Lexicon 1.4 (`0xFF` + `'0'..'9'`).
    Font(u8),
    Subscript,
    Superscript,
}

/// Inclusive-exclusive byte range with a single attribute.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarkupSpan {
    pub range: Range<usize>,
    pub attr: MarkupAttr,
}

/// Sorted list of markup spans over the document rope (byte offsets).
#[derive(Debug, Clone, Default)]
pub struct MarkupSpans {
    spans: Vec<MarkupSpan>,
}

impl MarkupSpans {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_empty(&self) -> bool {
        self.spans.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = &MarkupSpan> {
        self.spans.iter()
    }

    pub fn push(&mut self, span: MarkupSpan) {
        self.spans.push(span);
        self.spans.sort_by_key(|s| (s.range.start, s.range.end));
    }

    /// Spans that overlap `[start, end)`.
    pub fn overlapping(&self, range: Range<usize>) -> impl Iterator<Item = &MarkupSpan> {
        self.spans
            .iter()
            .filter(move |s| s.range.start < range.end && s.range.end > range.start)
    }

    /// Shift / shrink spans after a text edit at `pos` of `delta` bytes (negative = delete).
    pub fn apply_edit(&mut self, pos: usize, old_len: usize, new_len: usize) {
        let end = pos + old_len;
        let delta = new_len as isize - old_len as isize;
        self.spans.retain_mut(|span| {
            if span.range.end <= pos {
                return true;
            }
            if span.range.start >= end {
                span.range.start = (span.range.start as isize + delta) as usize;
                span.range.end = (span.range.end as isize + delta) as usize;
                return true;
            }
            // Overlaps edit region: drop for now (simple policy; refine later).
            false
        });
    }

    pub fn clear(&mut self) {
        self.spans.clear();
    }

    /// Toggle `attr` over `range`: remove overlapping same-attr spans, else add.
    pub fn toggle_attr(&mut self, range: Range<usize>, attr: MarkupAttr) {
        if range.start >= range.end {
            return;
        }
        let had = self
            .spans
            .iter()
            .any(|s| s.attr == attr && s.range.start < range.end && s.range.end > range.start);
        self.spans.retain(|s| {
            !(s.attr == attr && s.range.start < range.end && s.range.end > range.start)
        });
        if !had {
            self.push(MarkupSpan { range, attr });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlapping_and_edit_shift() {
        let mut m = MarkupSpans::new();
        m.push(MarkupSpan {
            range: 0..5,
            attr: MarkupAttr::Bold,
        });
        m.push(MarkupSpan {
            range: 10..15,
            attr: MarkupAttr::Italic,
        });
        assert_eq!(m.overlapping(3..12).count(), 2);
        m.apply_edit(5, 0, 3); // insert 3 bytes at 5
        let second = m.iter().nth(1).unwrap();
        assert_eq!(second.range, 13..18);
    }
}
