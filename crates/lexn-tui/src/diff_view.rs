//! Side-by-side / unified diff overlay (current buffer vs git HEAD).

use std::path::Path;

use lexn_highlight::{Theme, ThemeToken};
use lexn_i18n::Catalog;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Widget};

use crate::paint::theme_style;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiffLineKind {
    Context,
    Add,
    Del,
    Header,
}

#[derive(Debug, Clone)]
pub struct DiffLine {
    pub kind: DiffLineKind,
    pub text: String,
}

#[derive(Debug, Clone, Default)]
pub struct DiffOverlay {
    pub open: bool,
    pub lines: Vec<DiffLine>,
    pub scroll: usize,
    pub title: String,
}

impl DiffOverlay {
    pub fn close(&mut self) {
        self.open = false;
        self.lines.clear();
        self.scroll = 0;
        self.title.clear();
    }

    pub fn open_git_vs_buffer(&mut self, path: &Path, buffer: &str) {
        self.lines.clear();
        self.scroll = 0;
        self.title = format!("diff · {}", path.display());
        match git_head_blob(path) {
            Some(head) => {
                self.lines = unified_diff(&head, buffer);
                if self.lines.is_empty() {
                    self.lines.push(DiffLine {
                        kind: DiffLineKind::Header,
                        text: "(no differences vs HEAD)".into(),
                    });
                }
            }
            None => {
                self.lines.push(DiffLine {
                    kind: DiffLineKind::Header,
                    text: "(not in git / unreadable HEAD)".into(),
                });
            }
        }
        self.open = true;
    }

    pub fn scroll_by(&mut self, delta: isize) {
        let max = self.lines.len().saturating_sub(1);
        if delta >= 0 {
            self.scroll = (self.scroll + delta as usize).min(max);
        } else {
            self.scroll = self.scroll.saturating_sub((-delta) as usize);
        }
    }
}

fn git_head_blob(path: &Path) -> Option<String> {
    crate::gitgutter::git_blob(path, "HEAD")
}

/// Minimal line-oriented LCS unified diff (fine for typical config/code files).
pub fn unified_diff(old: &str, new: &str) -> Vec<DiffLine> {
    let a: Vec<&str> = old.lines().collect();
    let b: Vec<&str> = new.lines().collect();
    // Identical head and tail need no table, so long files with small edits fit.
    let head = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let tail = a[head..]
        .iter()
        .rev()
        .zip(b[head..].iter().rev())
        .take_while(|(x, y)| x == y)
        .count();
    let old_mid = &a[head..a.len() - tail];
    let new_mid = &b[head..b.len() - tail];
    let (n, m) = (old_mid.len(), new_mid.len());
    // DP table for LCS lengths — cap to keep memory sane.
    if n.saturating_mul(m) > 4_000_000 {
        return vec![DiffLine {
            kind: DiffLineKind::Header,
            text: format!("(file too large to diff in-memory: {n}×{m} lines)"),
        }];
    }
    let mut dp = vec![vec![0u32; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            dp[i][j] = if old_mid[i] == new_mid[j] {
                dp[i + 1][j + 1] + 1
            } else {
                dp[i + 1][j].max(dp[i][j + 1])
            };
        }
    }
    let line = |kind: DiffLineKind, prefix: char, text: &str| DiffLine {
        kind,
        text: format!("{prefix}{text}"),
    };
    let mut out = vec![
        DiffLine {
            kind: DiffLineKind::Header,
            text: "--- HEAD".into(),
        },
        DiffLine {
            kind: DiffLineKind::Header,
            text: "+++ buffer".into(),
        },
    ];
    out.extend(
        a[..head]
            .iter()
            .map(|t| line(DiffLineKind::Context, ' ', t)),
    );
    let (mut i, mut j) = (0usize, 0usize);
    while i < n || j < m {
        if i < n && j < m && old_mid[i] == new_mid[j] {
            out.push(line(DiffLineKind::Context, ' ', old_mid[i]));
            i += 1;
            j += 1;
        } else if i < n && (j == m || dp[i + 1][j] >= dp[i][j + 1]) {
            out.push(line(DiffLineKind::Del, '-', old_mid[i]));
            i += 1;
        } else {
            out.push(line(DiffLineKind::Add, '+', new_mid[j]));
            j += 1;
        }
    }
    out.extend(
        a[a.len() - tail..]
            .iter()
            .map(|t| line(DiffLineKind::Context, ' ', t)),
    );
    out
}

pub struct DiffView<'a> {
    pub diff: &'a DiffOverlay,
    pub theme: &'a Theme,
    pub catalog: &'a Catalog,
}

impl Widget for DiffView<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        if !self.diff.open || area.height < 4 {
            return;
        }
        Clear.render(area, buf);
        let border = theme_style(self.theme, ThemeToken::Border);
        let menu = theme_style(self.theme, ThemeToken::Menu);
        let title = if self.diff.title.is_empty() {
            self.catalog.t("diff.title").to_string()
        } else {
            self.diff.title.clone()
        };
        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(border)
            .title(Span::styled(format!(" {title} "), menu))
            .style(menu);
        let inner = block.inner(area);
        block.render(area, buf);

        let bg = menu.bg.unwrap_or(Color::Blue);
        for row in 0..inner.height {
            let idx = self.diff.scroll + row as usize;
            let y = inner.y + row;
            let Some(line) = self.diff.lines.get(idx) else {
                break;
            };
            let style = match line.kind {
                DiffLineKind::Context => Style::default().fg(Color::White).bg(bg),
                DiffLineKind::Add => Style::default()
                    .fg(Color::LightGreen)
                    .bg(bg)
                    .add_modifier(Modifier::BOLD),
                DiffLineKind::Del => Style::default().fg(Color::LightRed).bg(bg),
                DiffLineKind::Header => Style::default()
                    .fg(Color::Cyan)
                    .bg(bg)
                    .add_modifier(Modifier::BOLD),
            };
            let text: String = line.text.chars().take(inner.width as usize).collect();
            buf.set_line(
                inner.x,
                y,
                &Line::from(Span::styled(text, style)),
                inner.width,
            );
        }
        if inner.height > 0 {
            let hint = self.catalog.t("diff.hint");
            buf.set_line(
                inner.x,
                inner.bottom().saturating_sub(1),
                &Line::from(Span::styled(hint, menu)),
                inner.width,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unified_shows_add_del() {
        let d = unified_diff("a\nb\nc\n", "a\nx\nc\n");
        assert!(
            d.iter()
                .any(|l| l.kind == DiffLineKind::Del && l.text.contains('b'))
        );
        assert!(
            d.iter()
                .any(|l| l.kind == DiffLineKind::Add && l.text.contains('x'))
        );
    }
}
