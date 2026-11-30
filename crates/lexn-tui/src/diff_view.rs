//! Side-by-side / unified diff overlay (current buffer vs git HEAD).

use std::path::Path;
use std::process::Command;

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
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let name = path.file_name()?.to_str()?;
    // Prefer path relative to repo root when possible.
    let rel = Command::new("git")
        .args(["ls-files", "--full-name", "--", name])
        .current_dir(parent)
        .output()
        .ok()?;
    let rel_path = if rel.status.success() {
        let s = String::from_utf8_lossy(&rel.stdout).trim().to_string();
        if s.is_empty() {
            name.to_string()
        } else {
            s.lines().next().unwrap_or(name).to_string()
        }
    } else {
        name.to_string()
    };
    let out = Command::new("git")
        .args(["show", &format!("HEAD:{rel_path}")])
        .current_dir(parent)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Minimal line-oriented LCS unified diff (fine for typical config/code files).
pub fn unified_diff(old: &str, new: &str) -> Vec<DiffLine> {
    let a: Vec<&str> = old.lines().collect();
    let b: Vec<&str> = new.lines().collect();
    let n = a.len();
    let m = b.len();
    // DP table for LCS lengths — cap to keep memory sane.
    if n * m > 400_000 {
        return vec![DiffLine {
            kind: DiffLineKind::Header,
            text: format!("(file too large to diff in-memory: {n}×{m} lines)"),
        }];
    }
    let mut dp = vec![vec![0u32; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            dp[i][j] = if a[i] == b[j] {
                dp[i + 1][j + 1] + 1
            } else {
                dp[i + 1][j].max(dp[i][j + 1])
            };
        }
    }
    let mut out = Vec::new();
    out.push(DiffLine {
        kind: DiffLineKind::Header,
        text: "--- HEAD".into(),
    });
    out.push(DiffLine {
        kind: DiffLineKind::Header,
        text: "+++ buffer".into(),
    });
    let mut i = 0usize;
    let mut j = 0usize;
    while i < n && j < m {
        if a[i] == b[j] {
            out.push(DiffLine {
                kind: DiffLineKind::Context,
                text: format!(" {}", a[i]),
            });
            i += 1;
            j += 1;
        } else if dp[i + 1][j] >= dp[i][j + 1] {
            out.push(DiffLine {
                kind: DiffLineKind::Del,
                text: format!("-{}", a[i]),
            });
            i += 1;
        } else {
            out.push(DiffLine {
                kind: DiffLineKind::Add,
                text: format!("+{}", b[j]),
            });
            j += 1;
        }
    }
    while i < n {
        out.push(DiffLine {
            kind: DiffLineKind::Del,
            text: format!("-{}", a[i]),
        });
        i += 1;
    }
    while j < m {
        out.push(DiffLine {
            kind: DiffLineKind::Add,
            text: format!("+{}", b[j]),
        });
        j += 1;
    }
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
