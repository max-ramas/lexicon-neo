//! Render Markdown to styled TUI lines for Quick Look (final look, not source).

use lexn_core::{char_cells, str_cells};
use pulldown_cmark::{Alignment, CowStr, Event, Options, Parser, Tag, TagEnd};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};

use lexn_highlight::Theme;

use crate::paint::{panel_base, panel_dir};
use crate::soft_wrap::wrap_end;

/// Layout width when the pane width is not known.
pub const DEFAULT_WIDTH: usize = 80;

/// Semantic role for a preview span (mapped to theme colors at paint time).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewRole {
    Normal,
    Heading1,
    Heading2,
    Heading3,
    Strong,
    Emphasis,
    Code,
    CodeBlock,
    Link,
    Quote,
    ListMark,
    Rule,
    Dim,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RichSpan {
    pub text: String,
    pub role: PreviewRole,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RichLine {
    pub spans: Vec<RichSpan>,
    /// Part of a table already laid out to the pane width: never re-wrapped.
    pub table: bool,
}

impl RichLine {
    pub fn plain(&self) -> String {
        self.spans.iter().map(|s| s.text.as_str()).collect()
    }

    pub fn is_blank(&self) -> bool {
        self.spans.is_empty() || self.spans.iter().all(|s| s.text.trim().is_empty())
    }
}

pub fn is_markdown_path(path: &std::path::Path) -> bool {
    matches!(
        path.extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_ascii_lowercase())
            .as_deref(),
        Some("md" | "markdown" | "mdown" | "mdx")
    )
}

/// Parse Markdown into rendered rich lines (markers stripped, hierarchy kept).
pub fn render_markdown(src: &str, max_lines: usize) -> Vec<RichLine> {
    render_markdown_at(src, max_lines, DEFAULT_WIDTH)
}

/// [`render_markdown`] with tables fitted into `width` screen cells.
pub fn render_markdown_at(src: &str, max_lines: usize, width: usize) -> Vec<RichLine> {
    let mut opts = Options::empty();
    opts.insert(Options::ENABLE_STRIKETHROUGH);
    opts.insert(Options::ENABLE_TASKLISTS);
    opts.insert(Options::ENABLE_TABLES);
    // Wikilinks for vault notes; patched ≥0.13.6 for nested image DoS.
    opts.insert(Options::ENABLE_WIKILINKS);

    let parser = Parser::new_ext(src, opts);
    let mut b = Builder::new(max_lines, width);
    for ev in parser {
        b.feed(ev);
        if b.lines.len() >= max_lines {
            break;
        }
    }
    b.flush_line();
    // Drop trailing blank lines.
    while b.lines.last().is_some_and(|l| l.is_blank()) {
        b.lines.pop();
    }
    b.lines
}

pub fn role_style(theme: &Theme, role: PreviewRole) -> Style {
    let bg = panel_base(theme).bg.unwrap_or(Color::Blue);
    match role {
        PreviewRole::Normal => panel_base(theme),
        PreviewRole::Heading1 => Style::default()
            .fg(Color::LightYellow)
            .bg(bg)
            .add_modifier(Modifier::BOLD),
        PreviewRole::Heading2 => Style::default()
            .fg(Color::Cyan)
            .bg(bg)
            .add_modifier(Modifier::BOLD),
        PreviewRole::Heading3 => Style::default()
            .fg(Color::White)
            .bg(bg)
            .add_modifier(Modifier::BOLD),
        PreviewRole::Strong => Style::default()
            .fg(Color::White)
            .bg(bg)
            .add_modifier(Modifier::BOLD),
        PreviewRole::Emphasis => Style::default()
            .fg(Color::White)
            .bg(bg)
            .add_modifier(Modifier::ITALIC),
        PreviewRole::Code => Style::default().fg(Color::LightGreen).bg(bg),
        PreviewRole::CodeBlock => Style::default().fg(Color::LightCyan).bg(bg),
        PreviewRole::Link => Style::default()
            .fg(Color::Cyan)
            .bg(bg)
            .add_modifier(Modifier::UNDERLINED),
        PreviewRole::Quote => Style::default().fg(Color::LightBlue).bg(bg),
        PreviewRole::ListMark => panel_dir(theme),
        // Document rules and table borders use document colors, not panel chrome.
        PreviewRole::Rule => panel_base(theme),
        PreviewRole::Dim => Style::default().fg(Color::DarkGray).bg(bg),
    }
}

pub fn rich_to_line<'a>(theme: &'a Theme, row: &'a RichLine) -> Line<'a> {
    if row.spans.is_empty() {
        return Line::from(Span::styled(" ", role_style(theme, PreviewRole::Normal)));
    }
    Line::from(
        row.spans
            .iter()
            .map(|s| Span::styled(s.text.as_str(), role_style(theme, s.role)))
            .collect::<Vec<_>>(),
    )
}

struct Builder {
    lines: Vec<RichLine>,
    current: Vec<RichSpan>,
    roles: Vec<PreviewRole>,
    list_depth: usize,
    ordered_idx: Vec<u64>,
    max_lines: usize,
    skip_link_url: bool,
    width: usize,
    table: Option<TableCells>,
}

/// Cells of the table being read; the first row is the header.
struct TableCells {
    aligns: Vec<Alignment>,
    rows: Vec<Vec<Vec<RichSpan>>>,
    row: Vec<Vec<RichSpan>>,
}

impl Builder {
    fn new(max_lines: usize, width: usize) -> Self {
        Self {
            lines: Vec::new(),
            current: Vec::new(),
            roles: Vec::new(),
            list_depth: 0,
            ordered_idx: Vec::new(),
            max_lines,
            skip_link_url: false,
            width,
            table: None,
        }
    }

    fn role(&self) -> PreviewRole {
        self.roles.last().copied().unwrap_or(PreviewRole::Normal)
    }

    fn push_text(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        let role = self.role();
        if let Some(last) = self.current.last_mut()
            && last.role == role
        {
            last.text.push_str(text);
            return;
        }
        self.current.push(RichSpan {
            text: text.to_string(),
            role,
        });
    }

    fn flush_line(&mut self) {
        if self.lines.len() >= self.max_lines {
            self.current.clear();
            return;
        }
        let line = RichLine {
            spans: std::mem::take(&mut self.current),
            table: false,
        };
        // Keep intentional blank lines between blocks.
        self.lines.push(line);
    }

    fn ensure_blank_sep(&mut self) {
        if self.lines.is_empty() {
            return;
        }
        if !self.current.is_empty() {
            self.flush_line();
        }
        if self.lines.last().is_some_and(|l| !l.is_blank()) {
            self.lines.push(RichLine::default());
        }
    }

    fn feed(&mut self, ev: Event<'_>) {
        if self.lines.len() >= self.max_lines {
            return;
        }
        match ev {
            Event::Start(tag) => self.start_tag(tag),
            Event::End(tag) => self.end_tag(tag),
            Event::Text(t) => {
                if self.skip_link_url {
                    return;
                }
                self.push_text(&cow(t));
            }
            Event::Code(t) => {
                self.roles.push(PreviewRole::Code);
                self.push_text(&cow(t));
                self.roles.pop();
            }
            Event::SoftBreak => self.push_text(" "),
            Event::HardBreak => self.flush_line(),
            Event::Rule => {
                self.ensure_blank_sep();
                self.roles.push(PreviewRole::Rule);
                self.push_text("─".repeat(24).as_str());
                self.roles.pop();
                self.flush_line();
                self.ensure_blank_sep();
            }
            Event::TaskListMarker(checked) => {
                let mark = if checked { "[×] " } else { "[ ] " };
                self.roles.push(PreviewRole::ListMark);
                self.push_text(mark);
                self.roles.pop();
            }
            Event::Html(t) | Event::InlineHtml(t) => {
                // Strip tags crudely — show nothing for raw HTML chrome.
                let s = cow(t);
                if !s.contains('<') {
                    self.push_text(&s);
                } else if self.table.is_some() && s.to_ascii_lowercase().starts_with("<br") {
                    self.push_text("\n");
                }
            }
            Event::InlineMath(t) | Event::DisplayMath(t) => {
                self.roles.push(PreviewRole::Code);
                self.push_text(&cow(t));
                self.roles.pop();
            }
            Event::FootnoteReference(t) => {
                self.roles.push(PreviewRole::Dim);
                self.push_text(&format!("[{}]", cow(t)));
                self.roles.pop();
            }
        }
    }

    fn start_tag(&mut self, tag: Tag<'_>) {
        match tag {
            Tag::Paragraph => {}
            Tag::Heading { level, .. } => {
                self.ensure_blank_sep();
                let role = match level as u8 {
                    1 => PreviewRole::Heading1,
                    2 => PreviewRole::Heading2,
                    _ => PreviewRole::Heading3,
                };
                self.roles.push(role);
            }
            Tag::BlockQuote(_) => {
                self.ensure_blank_sep();
                self.roles.push(PreviewRole::Quote);
                self.push_text("│ ");
            }
            Tag::CodeBlock(_) => {
                self.ensure_blank_sep();
                self.roles.push(PreviewRole::CodeBlock);
            }
            Tag::List(start) => {
                self.list_depth += 1;
                self.ordered_idx.push(start.unwrap_or(0));
                if self.list_depth == 1 {
                    self.ensure_blank_sep();
                }
            }
            Tag::Item => {
                if !self.current.is_empty() {
                    self.flush_line();
                }
                let indent = "  ".repeat(self.list_depth.saturating_sub(1));
                self.roles.push(PreviewRole::ListMark);
                let ordered = self.ordered_idx.last().copied().unwrap_or(0);
                if ordered > 0 {
                    self.push_text(&format!("{indent}{ordered}. "));
                    if let Some(n) = self.ordered_idx.last_mut() {
                        *n += 1;
                    }
                } else {
                    self.push_text(&format!("{indent}• "));
                }
                self.roles.pop();
            }
            Tag::Emphasis => self.roles.push(PreviewRole::Emphasis),
            Tag::Strong => self.roles.push(PreviewRole::Strong),
            Tag::Strikethrough => self.roles.push(PreviewRole::Dim),
            Tag::Link { .. } => {
                // Includes LinkType::WikiLink when ENABLE_WIKILINKS is on.
                self.roles.push(PreviewRole::Link);
                self.skip_link_url = false;
            }
            Tag::Image { .. } => {
                self.roles.push(PreviewRole::Dim);
                self.push_text("[img] ");
            }
            Tag::Table(aligns) => {
                self.ensure_blank_sep();
                self.current.clear();
                self.table = Some(TableCells {
                    aligns,
                    rows: Vec::new(),
                    row: Vec::new(),
                });
            }
            Tag::TableHead => self.roles.push(PreviewRole::Strong),
            Tag::TableRow | Tag::TableCell => {}
            Tag::HtmlBlock => {}
            Tag::FootnoteDefinition(_) => {
                self.roles.push(PreviewRole::Dim);
            }
            Tag::MetadataBlock(_) => {
                // Skip YAML front matter content via role Dim + we'll still get text —
                // better: push a skip flag. For now show as dim.
                self.roles.push(PreviewRole::Dim);
            }
            _ => {}
        }
    }

    fn end_tag(&mut self, tag: TagEnd) {
        match tag {
            TagEnd::Paragraph => {
                self.flush_line();
                self.ensure_blank_sep();
            }
            TagEnd::Heading(_) => {
                self.roles.pop();
                self.flush_line();
                self.ensure_blank_sep();
            }
            TagEnd::BlockQuote(_) => {
                if !self.current.is_empty() {
                    self.flush_line();
                }
                self.roles.pop();
                self.ensure_blank_sep();
            }
            TagEnd::CodeBlock => {
                if !self.current.is_empty() {
                    // Code blocks may contain newlines in Text events — pulldown
                    // usually emits SoftBreak/HardBreak or Text with \n.
                    self.split_flush_newlines();
                }
                self.roles.pop();
                self.ensure_blank_sep();
            }
            TagEnd::List(_) => {
                self.list_depth = self.list_depth.saturating_sub(1);
                self.ordered_idx.pop();
                if self.list_depth == 0 {
                    self.flush_line_if_needed();
                    self.ensure_blank_sep();
                }
            }
            TagEnd::Item => {
                self.flush_line();
            }
            TagEnd::Emphasis | TagEnd::Strong | TagEnd::Strikethrough => {
                self.roles.pop();
            }
            TagEnd::Link | TagEnd::Image => {
                self.roles.pop();
                self.skip_link_url = false;
            }
            TagEnd::TableCell => {
                let cell = std::mem::take(&mut self.current);
                if let Some(t) = self.table.as_mut() {
                    t.row.push(cell);
                }
            }
            TagEnd::TableHead | TagEnd::TableRow => {
                if tag == TagEnd::TableHead {
                    self.roles.pop();
                }
                if let Some(t) = self.table.as_mut() {
                    let row = std::mem::take(&mut t.row);
                    t.rows.push(row);
                }
            }
            TagEnd::Table => {
                if let Some(t) = self.table.take() {
                    let room = self.max_lines.saturating_sub(self.lines.len());
                    let grid = layout_table(&t.rows, &t.aligns, self.width);
                    self.lines.extend(grid.into_iter().take(room));
                    self.ensure_blank_sep();
                }
            }
            TagEnd::HtmlBlock | TagEnd::FootnoteDefinition | TagEnd::MetadataBlock(_) => {
                self.roles.pop();
                self.flush_line_if_needed();
            }
            _ => {}
        }
    }

    fn flush_line_if_needed(&mut self) {
        if !self.current.is_empty() {
            self.flush_line();
        }
    }

    fn split_flush_newlines(&mut self) {
        // If current spans contain \n, split into multiple lines.
        let spans = std::mem::take(&mut self.current);
        let mut line: Vec<RichSpan> = Vec::new();
        for sp in spans {
            if !sp.text.contains('\n') {
                line.push(sp);
                continue;
            }
            let role = sp.role;
            for (i, part) in sp.text.split('\n').enumerate() {
                if i > 0 {
                    self.current = std::mem::take(&mut line);
                    self.flush_line();
                }
                if !part.is_empty() {
                    line.push(RichSpan {
                        text: part.to_string(),
                        role,
                    });
                }
            }
        }
        self.current = line;
        if !self.current.is_empty() {
            self.flush_line();
        }
    }
}

/// Narrowest a column is squeezed to when the table does not fit.
const MIN_COLUMN: usize = 3;

/// Column widths that fit `room` cells: the widest columns give way first.
fn fit_columns(natural: &[usize], room: usize) -> Vec<usize> {
    let capped = |cap: usize| natural.iter().map(|n| (*n).min(cap)).collect::<Vec<_>>();
    if natural.iter().sum::<usize>() <= room {
        return natural.to_vec();
    }
    let mut cap = natural.iter().copied().max().unwrap_or(0).min(room);
    while cap > MIN_COLUMN && capped(cap).iter().sum::<usize>() > room {
        cap -= 1;
    }
    let mut widths = capped(cap.max(MIN_COLUMN));
    let mut spare = room.saturating_sub(widths.iter().sum());
    for (w, n) in widths.iter_mut().zip(natural) {
        if spare > 0 && *w < *n {
            *w += 1;
            spare -= 1;
        }
    }
    widths
}

/// Word-wrap one cell into lines of at most `width` cells, keeping span roles.
fn wrap_cell(cell: &[RichSpan], width: usize) -> Vec<Vec<RichSpan>> {
    let styled: Vec<(char, PreviewRole)> = cell
        .iter()
        .flat_map(|s| s.text.chars().map(|c| (c, s.role)))
        .collect();
    let mut out = Vec::new();
    for part in styled.split(|(c, _)| *c == '\n') {
        let chars: Vec<char> = part.iter().map(|(c, _)| *c).collect();
        let mut start = 0;
        loop {
            let end = wrap_end(&chars, start, width);
            let mut stop = end;
            while stop > start && chars[stop - 1].is_whitespace() {
                stop -= 1;
            }
            let mut line: Vec<RichSpan> = Vec::new();
            for &(c, role) in &part[start..stop] {
                match line.last_mut() {
                    Some(last) if last.role == role => last.text.push(c),
                    _ => line.push(RichSpan {
                        text: c.to_string(),
                        role,
                    }),
                }
            }
            out.push(line);
            start = end;
            if start >= chars.len() {
                break;
            }
        }
    }
    out
}

/// Draw a table as a box-drawing grid that fits `width` cells.
fn layout_table(rows: &[Vec<Vec<RichSpan>>], aligns: &[Alignment], width: usize) -> Vec<RichLine> {
    let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
    if columns == 0 {
        return Vec::new();
    }
    let natural: Vec<usize> = (0..columns)
        .map(|c| {
            rows.iter()
                .filter_map(|row| row.get(c))
                .flat_map(|cell| {
                    let text: String = cell.iter().map(|s| s.text.as_str()).collect();
                    text.split('\n').map(str_cells).collect::<Vec<_>>()
                })
                .max()
                .unwrap_or(0)
                .max(1)
        })
        .collect();
    // Each column costs "│ " and " " around it, plus the closing border.
    let widths = fit_columns(&natural, width.saturating_sub(columns * 3 + 1));
    let wrapped: Vec<Vec<Vec<Vec<RichSpan>>>> = rows
        .iter()
        .map(|row| {
            (0..columns)
                .map(|c| wrap_cell(row.get(c).map_or(&[][..], Vec::as_slice), widths[c]))
                .collect()
        })
        .collect();

    let span = |text: String, role| RichSpan { text, role };
    let rule = |left: &str, mid: &str, right: &str| {
        let bars: Vec<String> = widths.iter().map(|w| "─".repeat(w + 2)).collect();
        RichLine {
            spans: vec![span(
                format!("{left}{}{right}", bars.join(mid)),
                PreviewRole::Rule,
            )],
            table: true,
        }
    };
    // Rows are separated only when some of them take several lines.
    let tall = wrapped
        .iter()
        .skip(1)
        .any(|row| row.iter().any(|cell| cell.len() > 1));

    let mut out = vec![rule("┌", "┬", "┐")];
    for (r, row) in wrapped.iter().enumerate() {
        if r == 1 || (r > 1 && tall) {
            out.push(rule("├", "┼", "┤"));
        }
        let height = row.iter().map(Vec::len).max().unwrap_or(1);
        for i in 0..height {
            let mut spans = vec![span("│".into(), PreviewRole::Rule)];
            for (c, cell) in row.iter().enumerate() {
                let content = cell.get(i).cloned().unwrap_or_default();
                let used: usize = content
                    .iter()
                    .flat_map(|s| s.text.chars())
                    .map(char_cells)
                    .sum();
                let pad = widths[c].saturating_sub(used);
                let left = match aligns.get(c) {
                    Some(Alignment::Right) => pad,
                    Some(Alignment::Center) => pad / 2,
                    _ => 0,
                };
                spans.push(span(" ".repeat(left + 1), PreviewRole::Normal));
                spans.extend(content);
                spans.push(span(" ".repeat(pad - left + 1), PreviewRole::Normal));
                spans.push(span("│".into(), PreviewRole::Rule));
            }
            out.push(RichLine { spans, table: true });
        }
    }
    out.push(rule("└", "┴", "┘"));
    out
}

fn cow(c: CowStr<'_>) -> String {
    c.into_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_heading_markers() {
        let lines = render_markdown("# Hello\n\n**bold** and *it*\n", 50);
        let plain: String = lines
            .iter()
            .map(|l| l.plain())
            .collect::<Vec<_>>()
            .join("\n");
        assert!(plain.contains("Hello"), "{plain}");
        assert!(!plain.contains('#'), "{plain}");
        assert!(plain.contains("bold"), "{plain}");
        assert!(!plain.contains("**"), "{plain}");
        assert!(lines.iter().any(|l| {
            l.spans
                .iter()
                .any(|s| s.role == PreviewRole::Heading1 && s.text.contains("Hello"))
        }));
        assert!(lines.iter().any(|l| {
            l.spans
                .iter()
                .any(|s| s.role == PreviewRole::Strong && s.text.contains("bold"))
        }));
    }

    #[test]
    fn list_uses_bullets() {
        let lines = render_markdown("- one\n- two\n", 20);
        let plain = lines
            .iter()
            .map(|l| l.plain())
            .collect::<Vec<_>>()
            .join("\n");
        assert!(plain.contains('•'), "{plain}");
        assert!(plain.contains("one"), "{plain}");
        assert!(!plain.contains("- one"), "{plain}");
    }

    #[test]
    fn link_shows_label_not_url_markup() {
        let lines = render_markdown("[docs](https://example.com)\n", 10);
        let plain = lines.iter().map(|l| l.plain()).collect::<Vec<_>>().join("");
        assert!(plain.contains("docs"), "{plain}");
        assert!(!plain.contains("https://"), "{plain}");
        assert!(!plain.contains('['), "{plain}");
    }

    fn plain(lines: &[RichLine]) -> Vec<String> {
        lines.iter().map(RichLine::plain).collect()
    }

    #[test]
    fn table_is_a_grid_with_aligned_columns() {
        let src = "| Name | Qty |\n| --- | --: |\n| ✅ ok | 5 |\n| long name | 12 |\n";
        assert_eq!(
            plain(&render_markdown_at(src, 50, 40)),
            [
                "┌───────────┬─────┐",
                "│ Name      │ Qty │",
                "├───────────┼─────┤",
                "│ ✅ ok     │   5 │",
                "│ long name │  12 │",
                "└───────────┴─────┘",
            ]
        );
    }

    #[test]
    fn wide_table_wraps_inside_its_cells() {
        let src =
            "| Key | Description |\n|---|---|\n| a | one two three four five six |\n| b | x |\n";
        let lines = render_markdown_at(src, 50, 24);
        let text = plain(&lines);
        assert!(text.iter().all(|l| str_cells(l) == 24), "{text:#?}");
        assert!(lines.iter().all(|l| l.table));
        assert!(text.iter().any(|l| l.contains("six")), "{text:#?}");
        // Tall rows are separated.
        assert_eq!(text.iter().filter(|l| l.starts_with('├')).count(), 2);
    }
}
