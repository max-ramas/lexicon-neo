//! Line-number gutter — screen-only; never enters pocket / OSC 52.
//!
//! With soft-wrap, numbers mark paragraphs (first visual row of each logical line).

use std::collections::HashMap;

use lexn_core::Document;
use lexn_highlight::{Theme, ThemeToken};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Widget;

use crate::gitgutter::GitMark;
use crate::paint::theme_style;
use crate::soft_wrap::VisualRow;

#[derive(Debug, Clone, Default)]
pub struct GutterState {
    /// When true, reserve / paint the git marker column.
    pub git_markers: bool,
    /// 0-based line index → mark.
    pub marks: HashMap<usize, GitMark>,
}

pub fn gutter_width(doc: &Document) -> u16 {
    if !doc.gutter_visible {
        return 0;
    }
    let lines = doc.len_lines().max(1);
    let digits = ((lines as f64).log10().floor() as usize) + 1;
    (digits as u16) + 2
}

pub struct Gutter<'a> {
    pub doc: &'a Document,
    pub theme: &'a Theme,
    pub scroll_y: usize,
    pub state: &'a GutterState,
    /// When set (soft-wrap path), drive row→paragraph mapping from visual rows.
    pub visual_rows: Option<&'a [VisualRow]>,
    pub soft_wrap: bool,
}

impl Widget for Gutter<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        if area.width == 0 || !self.doc.gutter_visible {
            return;
        }
        let (cursor_line, _) = self.doc.cursor_line_col();
        let total = self.doc.len_lines().max(1);
        let digits = ((total as f64).log10().floor() as usize) + 1;

        for row in 0..area.height {
            let y = area.y + row;
            let (line_idx, show_num) = if let Some(rows) = self.visual_rows {
                let vidx = self.scroll_y + row as usize;
                match rows.get(vidx) {
                    Some(vr) => (vr.line, vr.start_col == 0),
                    None => {
                        let style = theme_style(self.theme, ThemeToken::Gutter);
                        for x in area.left()..area.right() {
                            buf[(x, y)].set_style(style);
                        }
                        continue;
                    }
                }
            } else {
                let line_idx = self.scroll_y + row as usize;
                if line_idx >= total {
                    let style = theme_style(self.theme, ThemeToken::Gutter);
                    for x in area.left()..area.right() {
                        buf[(x, y)].set_style(style);
                    }
                    continue;
                }
                (line_idx, true)
            };

            let current = line_idx == cursor_line;
            let style = theme_style(
                self.theme,
                if current {
                    ThemeToken::GutterCurrent
                } else {
                    ThemeToken::Gutter
                },
            );

            let (git_ch, git_style) = if show_num {
                match self.state.marks.get(&line_idx) {
                    Some(GitMark::Added) => (
                        '+',
                        Style::default()
                            .fg(Color::Green)
                            .add_modifier(Modifier::BOLD),
                    ),
                    Some(GitMark::Modified) => (
                        '~',
                        Style::default()
                            .fg(Color::Yellow)
                            .add_modifier(Modifier::BOLD),
                    ),
                    None => (' ', style),
                }
            } else {
                (' ', style)
            };

            let num = if show_num {
                format!("{:>width$}", line_idx + 1, width = digits)
            } else if self.soft_wrap {
                // Continuation of a wrapped paragraph — blank gutter.
                format!("{:>width$}", "", width = digits)
            } else {
                format!("{:>width$}", line_idx + 1, width = digits)
            };
            let line = Line::from(vec![
                Span::styled(git_ch.to_string(), git_style),
                Span::styled(format!("{num} "), style),
            ]);
            buf.set_line(area.x, y, &line, area.width);
        }
    }
}
