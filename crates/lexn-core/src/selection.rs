//! Linear and rectangular selections (Lexicon block modes).
//!
//! Coordinates are in **document text space** (never gutter columns).

use std::ops::Range;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SelectionKind {
    #[default]
    Linear,
    Rect,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Selection {
    /// Byte range in document order (start may be > end while dragging; use [`normalized`](Self::normalized)).
    Linear(Range<usize>),
    /// Character columns on each line from `start_line`..=`end_line` (0-based, inclusive lines).
    /// `start_col`/`end_col` are char indices within the line (not bytes, not screen/gutter).
    Rect {
        start_line: usize,
        end_line: usize,
        start_col: usize,
        end_col: usize,
    },
}

impl Selection {
    pub fn kind(&self) -> SelectionKind {
        match self {
            Self::Linear(_) => SelectionKind::Linear,
            Self::Rect { .. } => SelectionKind::Rect,
        }
    }

    pub fn normalized(&self) -> Selection {
        match self {
            Self::Linear(r) => {
                if r.start <= r.end {
                    Self::Linear(r.start..r.end)
                } else {
                    Self::Linear(r.end..r.start)
                }
            }
            Self::Rect {
                start_line,
                end_line,
                start_col,
                end_col,
            } => {
                let (a, b) = ordered(*start_line, *end_line);
                let (c, d) = ordered(*start_col, *end_col);
                Self::Rect {
                    start_line: a,
                    end_line: b,
                    start_col: c,
                    end_col: d,
                }
            }
        }
    }

    /// Whether a document byte is inside the selection (linear only precise; rect via line/col helper).
    pub fn contains_byte_linear(&self, byte: usize) -> bool {
        match self.normalized() {
            Self::Linear(r) => byte >= r.start && byte < r.end,
            Self::Rect { .. } => false,
        }
    }

    pub fn contains_line_col_rect(&self, line: usize, col: usize) -> bool {
        match self.normalized() {
            Self::Rect {
                start_line,
                end_line,
                start_col,
                end_col,
            } => {
                if start_col == end_col {
                    return false;
                }
                line >= start_line && line <= end_line && col >= start_col && col < end_col
            }
            Self::Linear(_) => false,
        }
    }
}

fn ordered(a: usize, b: usize) -> (usize, usize) {
    if a <= b { (a, b) } else { (b, a) }
}

/// Preferred selection mode for new drags (toggled by F9 / ToggleBlockMode).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BlockMode {
    pub kind: SelectionKind,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_linear_and_rect() {
        // Build a reversed linear selection without a `10..3` literal (clippy).
        let mut s = Selection::Linear(3..10);
        if let Selection::Linear(ref mut r) = s {
            std::mem::swap(&mut r.start, &mut r.end);
        }
        assert_eq!(s.normalized(), Selection::Linear(3..10));
        let r = Selection::Rect {
            start_line: 5,
            end_line: 2,
            start_col: 8,
            end_col: 1,
        }
        .normalized();
        assert_eq!(
            r,
            Selection::Rect {
                start_line: 2,
                end_line: 5,
                start_col: 1,
                end_col: 8,
            }
        );
    }
}
