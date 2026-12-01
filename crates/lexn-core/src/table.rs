//! Which lines belong to a table: Markdown pipes or box-drawing characters.

/// Does this line look like part of a pseudographic table?
fn is_box_row(line: &str) -> bool {
    let starts = line
        .trim_start()
        .starts_with(|c: char| ('\u{2500}'..='\u{257F}').contains(&c));
    starts
        || line
            .chars()
            .filter(|c| matches!(c, '│' | '┃' | '║'))
            .count()
            >= 2
}

/// A Markdown delimiter row, such as `| --- | :-: |` or `--|--`.
pub fn is_delimiter_row(line: &str) -> bool {
    let t = line.trim();
    t.contains('-')
        && t.contains('|')
        && t.chars().all(|c| matches!(c, '|' | '-' | ':' | ' ' | '\t'))
}

/// One flag per line: is it a table row? Pipe tables count only in Markdown.
pub fn table_lines<S: AsRef<str>>(lines: &[S], markdown: bool) -> Vec<bool> {
    let mut out: Vec<bool> = lines.iter().map(|l| is_box_row(l.as_ref())).collect();
    if !markdown {
        return out;
    }
    for (i, line) in lines.iter().enumerate() {
        let line = line.as_ref();
        if line.trim_start().starts_with('|') {
            out[i] = true;
        }
        // A table written without the leading pipe.
        if i > 0 && is_delimiter_row(line) && lines[i - 1].as_ref().contains('|') {
            out[i - 1] = true;
            for (j, row) in lines.iter().enumerate().skip(i) {
                if !row.as_ref().contains('|') {
                    break;
                }
                out[j] = true;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pipe_tables_only_in_markdown() {
        let lines = [
            "| a | b |",
            "|---|---|",
            "text",
            "a | b",
            "--|--",
            "1 | 2",
            "",
            "x | y",
        ];
        assert_eq!(
            table_lines(&lines, true),
            [true, true, false, true, true, true, false, false]
        );
        assert!(table_lines(&lines, false).iter().all(|t| !t));
    }

    #[test]
    fn box_tables_everywhere() {
        let lines = ["┌───┬───┐", "│ a │ b │", "  ╚═══╝", "Name │ Age │", "a - b"];
        assert_eq!(table_lines(&lines, false), [true, true, true, true, false]);
    }
}
