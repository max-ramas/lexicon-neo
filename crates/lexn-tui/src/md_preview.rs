//! Render Markdown to styled TUI lines for Quick Look (final look, not source).

use pulldown_cmark::{CowStr, Event, Options, Parser, Tag, TagEnd};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};

use lexn_highlight::Theme;

use crate::paint::{panel_base, panel_dir, panel_title};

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
    let mut opts = Options::empty();
    opts.insert(Options::ENABLE_STRIKETHROUGH);
    opts.insert(Options::ENABLE_TASKLISTS);
    opts.insert(Options::ENABLE_TABLES);
    // Wikilinks for vault notes; patched ≥0.13.6 for nested image DoS.
    opts.insert(Options::ENABLE_WIKILINKS);

    let parser = Parser::new_ext(src, opts);
    let mut b = Builder::new(max_lines);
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
        PreviewRole::Rule => panel_title(theme),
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
}

impl Builder {
    fn new(max_lines: usize) -> Self {
        Self {
            lines: Vec::new(),
            current: Vec::new(),
            roles: Vec::new(),
            list_depth: 0,
            ordered_idx: Vec::new(),
            max_lines,
            skip_link_url: false,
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
        if let Some(last) = self.current.last_mut() {
            if last.role == role {
                last.text.push_str(text);
                return;
            }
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
            Tag::Table(_) | Tag::TableHead | Tag::TableRow | Tag::TableCell => {}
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
            TagEnd::Table | TagEnd::TableHead | TagEnd::TableRow => {
                self.flush_line_if_needed();
            }
            TagEnd::TableCell => {
                self.push_text("  ");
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
}
