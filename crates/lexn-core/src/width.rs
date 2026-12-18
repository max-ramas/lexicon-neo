//! Terminal cell widths: a column on screen is not a `char`.

use unicode_width::UnicodeWidthChar;

/// Cells `c` takes on screen: 2 for emoji and CJK, 0 for combining marks.
/// A tab is drawn as one blank cell.
pub fn char_cells(c: char) -> usize {
    match c {
        '\t' => 1,
        _ => c.width().unwrap_or(0),
    }
}

/// Cells `text` takes on screen.
pub fn str_cells(text: &str) -> usize {
    text.chars().map(char_cells).sum()
}

/// Index of the char that covers screen cell `cell`; past the end → the length.
pub fn col_at_cell(chars: impl IntoIterator<Item = char>, cell: usize) -> usize {
    let mut at = 0;
    let mut len = 0;
    for (col, c) in chars.into_iter().enumerate() {
        at += char_cells(c);
        if at > cell {
            return col;
        }
        len = col + 1;
    }
    len
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wide_and_combining_chars() {
        assert_eq!(str_cells("a✅中"), 5);
        assert_eq!(str_cells("e\u{301}"), 1);
        assert_eq!(col_at_cell("a✅b".chars(), 2), 1);
        assert_eq!(col_at_cell("a✅b".chars(), 3), 2);
        assert_eq!(col_at_cell("ab".chars(), 9), 2);
    }
}
