//! Tables: which lines belong to one (Markdown pipes or box-drawing
//! characters), and editing Markdown pipe tables cell by cell.

use crate::{Document, str_cells};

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

/// What to do with the Markdown table under the cursor. Every operation also
/// realigns the columns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableOp {
    Align,
    /// To the next cell; past the last one a new row is added.
    NextCell,
    PrevCell,
    InsertRow,
    DeleteRow,
    InsertColumn,
    DeleteColumn,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableOutcome {
    Done,
    /// The cursor is not in a Markdown table.
    NoTable,
    /// The header row and the only column cannot be removed.
    Refused,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Align {
    None,
    Left,
    Center,
    Right,
}

/// One cell as written in a line: char columns between the pipes.
struct Segment {
    start: usize,
    text: String,
}

/// Split a row at its unescaped pipes; the outer pipes bound no extra cells.
fn segments(line: &str) -> Vec<Segment> {
    let mut out = Vec::new();
    let mut cell = Segment {
        start: 0,
        text: String::new(),
    };
    let mut escaped = false;
    for (col, c) in line.chars().enumerate() {
        if c == '|' && !escaped {
            let next = Segment {
                start: col + 1,
                text: String::new(),
            };
            out.push(std::mem::replace(&mut cell, next));
        } else {
            cell.text.push(c);
        }
        escaped = c == '\\' && !escaped;
    }
    out.push(cell);
    if line.trim_start().starts_with('|') {
        out.remove(0);
    }
    if out.len() > 1 && out.last().is_some_and(|c| c.text.trim().is_empty()) {
        out.pop();
    }
    out
}

/// A parsed table: `rows[0]` is the header, the delimiter row is `aligns`.
struct Table {
    indent: String,
    rows: Vec<Vec<String>>,
    aligns: Vec<Align>,
}

impl Table {
    fn parse(lines: &[String], has_delimiter: bool) -> Self {
        let indent = lines[0].chars().take_while(|c| c.is_whitespace()).collect();
        let cells = |line: &String| -> Vec<String> {
            segments(line)
                .iter()
                .map(|s| s.text.trim().to_string())
                .collect()
        };
        let mut aligns = Vec::new();
        let mut rows = Vec::new();
        for (i, line) in lines.iter().enumerate() {
            if has_delimiter && i == 1 {
                aligns = cells(line)
                    .iter()
                    .map(|c| match (c.starts_with(':'), c.ends_with(':')) {
                        (true, true) => Align::Center,
                        (true, false) => Align::Left,
                        (false, true) => Align::Right,
                        (false, false) => Align::None,
                    })
                    .collect();
            } else {
                rows.push(cells(line));
            }
        }
        let columns = rows
            .iter()
            .map(Vec::len)
            .chain([aligns.len(), 1])
            .max()
            .unwrap_or(1);
        for row in &mut rows {
            row.resize(columns, String::new());
        }
        aligns.resize(columns, Align::None);
        Self {
            indent,
            rows,
            aligns,
        }
    }

    fn columns(&self) -> usize {
        self.aligns.len()
    }

    /// The aligned source lines; line 1 is the delimiter row.
    fn format(&self) -> Vec<String> {
        let widths: Vec<usize> = (0..self.columns())
            .map(|c| {
                self.rows
                    .iter()
                    .map(|r| str_cells(&r[c]))
                    .max()
                    .unwrap_or(0)
                    .max(3)
            })
            .collect();
        let join = |cells: Vec<String>| format!("{}| {} |", self.indent, cells.join(" | "));
        let mut out: Vec<String> = self
            .rows
            .iter()
            .map(|row| {
                join(
                    row.iter()
                        .enumerate()
                        .map(|(c, text)| {
                            let pad = widths[c] - str_cells(text);
                            let left = match self.aligns[c] {
                                Align::Right => pad,
                                Align::Center => pad / 2,
                                Align::None | Align::Left => 0,
                            };
                            format!("{}{text}{}", " ".repeat(left), " ".repeat(pad - left))
                        })
                        .collect(),
                )
            })
            .collect();
        let delimiter = widths
            .iter()
            .zip(&self.aligns)
            .map(|(w, align)| match align {
                Align::None => "-".repeat(*w),
                Align::Left => format!(":{}", "-".repeat(w - 1)),
                Align::Right => format!("{}:", "-".repeat(w - 1)),
                Align::Center => format!(":{}:", "-".repeat(w - 2)),
            })
            .collect();
        out.insert(1, join(delimiter));
        out
    }
}

impl Document {
    fn line_text(&self, line: usize) -> String {
        let (start, end) = self.line_byte_range(line).unwrap_or((0, 0));
        let mut text = self.text_slice_string(start, end);
        text.truncate(text.trim_end_matches(['\n', '\r']).len());
        text
    }

    /// Line range of the Markdown pipe table around the cursor.
    fn table_at_cursor(&self) -> Option<(usize, usize)> {
        if self.language != "markdown" {
            return None;
        }
        let (line, _) = self.cursor_line_char_col();
        let lines: Vec<String> = (0..self.len_lines()).map(|l| self.line_text(l)).collect();
        // Pipes inside a fenced code block are code.
        let fences = lines[..line]
            .iter()
            .filter(|l| {
                let t = l.trim_start();
                t.starts_with("```") || t.starts_with("~~~")
            })
            .count();
        if fences % 2 == 1 {
            return None;
        }
        let flags = table_lines(&lines, true);
        let member = |l: usize| flags[l] && lines[l].contains('|');
        if !member(line) {
            return None;
        }
        let mut first = line;
        while first > 0 && member(first - 1) {
            first -= 1;
        }
        let mut last = line;
        while last + 1 < lines.len() && member(last + 1) {
            last += 1;
        }
        Some((first, last))
    }

    /// Edit the Markdown table under the cursor as one undo step.
    pub fn edit_table(&mut self, op: TableOp) -> TableOutcome {
        let Some((first, last)) = self.table_at_cursor() else {
            return TableOutcome::NoTable;
        };
        let (line, col) = self.cursor_line_char_col();
        let source: Vec<String> = (first..=last).map(|l| self.line_text(l)).collect();
        let has_delimiter = source.get(1).is_some_and(|l| is_delimiter_row(l));
        let mut table = Table::parse(&source, has_delimiter);

        // Where the cursor is: table row, cell and offset inside the cell text.
        let at = line - first;
        let on_delimiter = has_delimiter && at == 1;
        let mut row = if has_delimiter && at > 0 { at - 1 } else { at };
        let here = segments(&source[at]);
        let mut cell = here
            .iter()
            .rposition(|s| s.start <= col)
            .unwrap_or(0)
            .min(table.columns() - 1);
        let mut offset = here.get(cell).map_or(0, |s| {
            let lead = s.text.chars().take_while(|c| c.is_whitespace()).count();
            col.saturating_sub(s.start + lead)
        });

        let blank = vec![String::new(); table.columns()];
        match op {
            TableOp::Align => {}
            TableOp::NextCell => {
                if on_delimiter {
                    (row, cell) = (1, 0);
                } else if cell + 1 < table.columns() {
                    cell += 1;
                } else {
                    (row, cell) = (row + 1, 0);
                }
                if row >= table.rows.len() {
                    table.rows.push(blank);
                    row = table.rows.len() - 1;
                }
                offset = usize::MAX;
            }
            TableOp::PrevCell => {
                if on_delimiter {
                    cell = table.columns() - 1;
                } else if cell > 0 {
                    cell -= 1;
                } else if row > 0 {
                    (row, cell) = (row - 1, table.columns() - 1);
                }
                offset = usize::MAX;
            }
            TableOp::InsertRow => {
                row = (row + 1).min(table.rows.len());
                table.rows.insert(row, blank);
                offset = 0;
            }
            TableOp::DeleteRow => {
                if row == 0 {
                    return TableOutcome::Refused;
                }
                table.rows.remove(row);
                row = row.min(table.rows.len() - 1);
                offset = 0;
            }
            TableOp::InsertColumn => {
                cell += 1;
                for r in &mut table.rows {
                    r.insert(cell, String::new());
                }
                table.aligns.insert(cell, Align::None);
                offset = 0;
            }
            TableOp::DeleteColumn => {
                if table.columns() == 1 {
                    return TableOutcome::Refused;
                }
                for r in &mut table.rows {
                    r.remove(cell);
                }
                table.aligns.remove(cell);
                cell = cell.min(table.columns() - 1);
                offset = 0;
            }
        }

        let formatted = table.format();
        // Moving between cells or aligning leaves the cursor row on the delimiter.
        let target = match row {
            _ if on_delimiter && op == TableOp::Align => 1,
            0 => 0,
            r => r + 1,
        };
        let (start, _) = self.line_byte_range(first).unwrap_or((0, 0));
        let end = self
            .line_byte_range(last)
            .map_or(start, |(s, _)| s + self.line_text(last).len());
        let newline = if self.text_slice_string(start, end).contains("\r\n") {
            "\r\n"
        } else {
            "\n"
        };
        let text = formatted.join(newline);
        if self.text_slice_string(start, end) != text {
            self.replace_range(start, end, &text);
        }
        let column = segments(&formatted[target]).get(cell).map_or(0, |s| {
            let content = s.text.trim();
            if content.is_empty() {
                s.start + 1
            } else {
                let lead = s.text.chars().take_while(|c| c.is_whitespace()).count();
                s.start + lead + offset.min(content.chars().count())
            }
        });
        self.clear_extra_carets();
        self.clear_selection();
        self.set_line_char_col(first + target, column);
        TableOutcome::Done
    }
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

    fn markdown(text: &str, line: usize, col: usize) -> Document {
        let mut doc = Document::from_text(text);
        doc.language = "markdown".into();
        doc.set_line_char_col(line, col);
        doc
    }

    #[test]
    fn align_pads_columns_by_screen_width_and_keeps_alignment() {
        let mut doc = markdown(
            "intro\n|a|Qty|x|\n|:-|--:|:-:|\n|✅ ok|5|mid|\n| long name |12|a \\| b|\nafter\n",
            3,
            1,
        );
        assert_eq!(doc.edit_table(TableOp::Align), TableOutcome::Done);
        assert_eq!(
            doc.to_string_doc(),
            "intro\n\
             | a         | Qty |   x    |\n\
             | :-------- | --: | :----: |\n\
             | ✅ ok     |   5 |  mid   |\n\
             | long name |  12 | a \\| b |\nafter\n"
        );
        doc.undo();
        assert!(doc.to_string_doc().starts_with("intro\n|a|Qty|x|\n"));
    }

    #[test]
    fn tab_walks_the_cells_and_grows_the_table() {
        let mut doc = markdown("| a | b |", 0, 2);
        doc.edit_table(TableOp::NextCell);
        assert_eq!(doc.to_string_doc(), "| a   | b   |\n| --- | --- |");
        assert_eq!(doc.cursor_line_char_col(), (0, 9));
        doc.edit_table(TableOp::NextCell);
        assert_eq!(doc.cursor_line_char_col(), (2, 2));
        doc.insert("long value");
        doc.edit_table(TableOp::NextCell);
        assert_eq!(
            doc.to_string_doc(),
            "| a          | b   |\n| ---------- | --- |\n| long value |     |"
        );
        doc.edit_table(TableOp::PrevCell);
        assert_eq!(doc.cursor_line_char_col(), (2, 12));
    }

    #[test]
    fn rows_and_columns() {
        let mut doc = markdown("| a | b |\n|---|---|\n| 1 | 2 |", 2, 2);
        assert_eq!(doc.edit_table(TableOp::InsertColumn), TableOutcome::Done);
        assert_eq!(doc.edit_table(TableOp::InsertRow), TableOutcome::Done);
        assert_eq!(
            doc.to_string_doc(),
            "| a   |     | b   |\n| --- | --- | --- |\n| 1   |     | 2   |\n|     |     |     |"
        );
        doc.edit_table(TableOp::DeleteColumn);
        doc.edit_table(TableOp::DeleteRow);
        assert_eq!(
            doc.to_string_doc(),
            "| a   | b   |\n| --- | --- |\n| 1   | 2   |"
        );
        doc.set_line_char_col(0, 2);
        assert_eq!(doc.edit_table(TableOp::DeleteRow), TableOutcome::Refused);
    }

    #[test]
    fn only_markdown_tables_outside_code_blocks() {
        let mut code = markdown("```\n| a |\n```\n", 1, 2);
        assert_eq!(code.edit_table(TableOp::Align), TableOutcome::NoTable);
        let mut plain = Document::from_text("| a |");
        assert_eq!(plain.edit_table(TableOp::Align), TableOutcome::NoTable);
    }
}
