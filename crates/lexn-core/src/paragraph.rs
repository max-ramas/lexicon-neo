//! Soft paragraph reflow and line centering (Lexicon F8 / Ctrl+F8 muscle memory).
//!
//! Operates on plain text lines — no page breaks, no printer metrics.

fn trim_pad(line: &str) -> &str {
    line.trim_matches(|c| c == ' ' || c == '\t')
}

fn pad_left(trimmed: &str, pad: usize) -> String {
    let mut out = String::with_capacity(trimmed.len() + pad);
    for _ in 0..pad {
        out.push(' ');
    }
    out.push_str(trimmed);
    out
}

/// Center `line` in a field of `width` columns (char cells, not bytes).
/// Leading/trailing ASCII spaces are stripped first; result is padded with spaces on the left.
pub fn center_line(line: &str, width: usize) -> String {
    let trimmed = trim_pad(line);
    if width == 0 {
        return trimmed.to_string();
    }
    let len = trimmed.chars().count();
    if len >= width {
        return trimmed.chars().take(width).collect();
    }
    pad_left(trimmed, (width - len) / 2)
}

/// Right-align `line` in `width` columns.
pub fn right_align_line(line: &str, width: usize) -> String {
    let trimmed = trim_pad(line);
    if width == 0 {
        return trimmed.to_string();
    }
    let len = trimmed.chars().count();
    if len >= width {
        return trimmed.chars().take(width).collect();
    }
    pad_left(trimmed, width - len)
}

/// Left-align: strip leading/trailing pad spaces/tabs (undo center/right padding).
pub fn left_align_line(line: &str, _width: usize) -> String {
    trim_pad(line).to_string()
}

/// Justify one line to `width` by distributing spaces between words.
/// Single-word / empty lines are left as trimmed text.
pub fn justify_line(line: &str, width: usize) -> String {
    let trimmed = line.trim_matches(|c| c == ' ' || c == '\t');
    if width == 0 {
        return trimmed.to_string();
    }
    let words: Vec<&str> = trimmed
        .split(|c: char| c.is_whitespace())
        .filter(|w| !w.is_empty())
        .collect();
    if words.len() <= 1 {
        return trimmed.to_string();
    }
    let chars: usize = words.iter().map(|w| w.chars().count()).sum();
    let gaps = words.len() - 1;
    if chars >= width {
        return words.join(" ");
    }
    let extra = width - chars;
    let base = extra / gaps;
    let rem = extra % gaps;
    let mut out = String::with_capacity(width);
    for (i, w) in words.iter().enumerate() {
        if i > 0 {
            let spaces = base + usize::from(i <= rem);
            for _ in 0..spaces {
                out.push(' ');
            }
        }
        out.push_str(w);
    }
    out
}

/// Reflow then justify every line except the last (last stays left-aligned).
pub fn justify_paragraph(text: &str, width: usize) -> String {
    let reflowed = reflow_paragraph(text, width);
    let lines: Vec<&str> = reflowed.lines().collect();
    if lines.is_empty() {
        return String::new();
    }
    let last = lines.len() - 1;
    lines
        .into_iter()
        .enumerate()
        .map(|(i, line)| {
            if i == last {
                left_align_line(line, width)
            } else {
                justify_line(line, width)
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Reflow a paragraph (newline-separated lines, no trailing final `\n` required)
/// to soft-wrapped lines of at most `width` characters. Words split on ASCII whitespace.
pub fn reflow_paragraph(text: &str, width: usize) -> String {
    let width = width.max(1);
    let words: Vec<&str> = text
        .split(|c: char| c.is_whitespace())
        .filter(|w| !w.is_empty())
        .collect();
    if words.is_empty() {
        return String::new();
    }
    let mut lines: Vec<String> = Vec::new();
    let mut cur = String::new();
    for w in words {
        let wlen = w.chars().count();
        if cur.is_empty() {
            if wlen <= width {
                cur.push_str(w);
            } else {
                // Hard-break overlong token.
                for chunk in chars_chunks(w, width) {
                    lines.push(chunk);
                }
            }
            continue;
        }
        let cur_len = cur.chars().count();
        if cur_len + 1 + wlen <= width {
            cur.push(' ');
            cur.push_str(w);
        } else {
            lines.push(std::mem::take(&mut cur));
            if wlen <= width {
                cur.push_str(w);
            } else {
                for chunk in chars_chunks(w, width) {
                    lines.push(chunk);
                }
            }
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    lines.join("\n")
}

fn chars_chunks(s: &str, width: usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut buf = String::new();
    for ch in s.chars() {
        if buf.chars().count() >= width {
            out.push(std::mem::take(&mut buf));
        }
        buf.push(ch);
    }
    if !buf.is_empty() {
        out.push(buf);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn center_pads() {
        assert_eq!(center_line("hi", 6), "  hi");
        assert_eq!(center_line("  hi  ", 4), " hi");
    }

    #[test]
    fn reflow_wraps_words() {
        let t = reflow_paragraph("one two three four", 10);
        assert_eq!(t, "one two\nthree four");
    }

    #[test]
    fn right_align() {
        assert_eq!(right_align_line("ab", 5), "   ab");
    }

    #[test]
    fn left_strips_pad() {
        assert_eq!(left_align_line("  hi  ", 10), "hi");
    }

    #[test]
    fn justify_fills_width() {
        let j = justify_line("one two", 10);
        assert_eq!(j.chars().count(), 10);
        assert!(j.starts_with("one"));
        assert!(j.ends_with("two"));
    }

    #[test]
    fn justify_paragraph_leaves_last() {
        let t = justify_paragraph("one two three four", 10);
        let lines: Vec<_> = t.lines().collect();
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].chars().count(), 10);
        assert_eq!(lines[1], "three four");
    }
}
