//! Project content search overlay (find-in-files).

use std::fs;
use std::path::{Path, PathBuf};

use lexn_highlight::{Theme, ThemeToken};
use lexn_i18n::Catalog;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Widget};

use crate::explorer::SKIP_DIRS;
use crate::paint::theme_style;

const MAX_HITS: usize = 200;
const MAX_FILE_BYTES: u64 = 512 * 1024;

#[derive(Debug, Clone)]
pub struct GrepHit {
    pub path: PathBuf,
    pub line: usize,
    pub preview: String,
}

#[derive(Debug, Clone, Default)]
pub struct GrepOverlay {
    pub open: bool,
    pub root: PathBuf,
    pub query: String,
    /// When non-empty and replace mode engaged — project-wide substitute.
    pub replace_with: String,
    /// `false` = find; `true` = editing replacement string.
    pub replace_mode: bool,
    pub hits: Vec<GrepHit>,
    pub selected: usize,
    pub scroll: usize,
}

impl GrepOverlay {
    pub fn open_at(&mut self, root: PathBuf) {
        self.open = true;
        self.root = root;
        self.query.clear();
        self.replace_with.clear();
        self.replace_mode = false;
        self.hits.clear();
        self.selected = 0;
        self.scroll = 0;
    }

    pub fn close(&mut self) {
        self.open = false;
        self.query.clear();
        self.replace_with.clear();
        self.replace_mode = false;
        self.hits.clear();
        self.selected = 0;
        self.scroll = 0;
    }

    pub fn toggle_replace_mode(&mut self) {
        self.replace_mode = !self.replace_mode;
    }

    pub fn push_char(&mut self, c: char) {
        if self.replace_mode {
            self.replace_with.push(c);
        } else {
            self.query.push(c);
            self.rerun();
        }
    }

    pub fn backspace(&mut self) -> bool {
        if self.replace_mode {
            if self.replace_with.pop().is_some() {
                return true;
            }
            return false;
        }
        if self.query.pop().is_some() {
            self.rerun();
            true
        } else {
            false
        }
    }

    /// Every file under the root that contains the query, without the display cap:
    /// `(path, matches)`.
    pub fn replace_targets(&self) -> Vec<(PathBuf, usize)> {
        let q = self.query.trim();
        let mut out = Vec::new();
        if q.len() >= 2 {
            walk_text_files(&self.root, &mut |path, text| {
                let count = lexn_core::replace_ci(text, q, "").1;
                if count > 0 {
                    out.push((path.to_path_buf(), count));
                }
                true
            });
        }
        out.sort();
        out
    }

    /// Replace on disk for paths **not** in the open-buffer set.
    /// Returns (files_touched, replacements). Open buffers are skipped (caller updates them).
    /// Returns `(files_ok, replacements, permission_denied_or_io_fails)`.
    pub fn replace_all_on_disk(
        &self,
        paths: &[PathBuf],
        skip: &[PathBuf],
    ) -> (usize, usize, usize) {
        let q = self.query.trim();
        if q.len() < 2 {
            return (0, 0, 0);
        }
        let mut files = 0usize;
        let mut total = 0usize;
        let mut failed = 0usize;
        for path in paths {
            if skip.iter().any(|p| p == path) {
                continue;
            }
            let text = match fs::read_to_string(path) {
                Ok(t) => t,
                Err(_) => {
                    failed += 1;
                    continue;
                }
            };
            let (new_text, n) = lexn_core::replace_ci(&text, q, &self.replace_with);
            if n == 0 {
                continue;
            }
            match lexn_io::write_atomic(path, new_text.as_bytes()) {
                Ok(()) => {
                    files += 1;
                    total += n;
                }
                Err(_) => failed += 1,
            }
        }
        (files, total, failed)
    }

    pub fn move_up(&mut self) {
        if self.selected > 0 {
            self.selected -= 1;
        }
    }

    pub fn move_down(&mut self) {
        if !self.hits.is_empty() {
            self.selected = (self.selected + 1).min(self.hits.len() - 1);
        }
    }

    pub fn ensure_visible(&mut self, view_h: usize) {
        if view_h == 0 {
            return;
        }
        if self.selected < self.scroll {
            self.scroll = self.selected;
        } else if self.selected >= self.scroll + view_h {
            self.scroll = self.selected + 1 - view_h;
        }
    }

    pub fn current(&self) -> Option<&GrepHit> {
        self.hits.get(self.selected)
    }

    fn rerun(&mut self) {
        self.hits.clear();
        self.selected = 0;
        self.scroll = 0;
        let q = self.query.trim();
        if q.len() < 2 {
            return;
        }
        search_project(&self.root, q, &mut self.hits);
    }
}

/// Visit text files under `root` until `visit` returns `false`.
fn walk_text_files(root: &Path, visit: &mut dyn FnMut(&Path, &str) -> bool) {
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            let Ok(file_type) = entry.file_type() else {
                continue;
            };
            if file_type.is_dir() {
                if !SKIP_DIRS.contains(&name.as_str()) && !name.starts_with('.') {
                    stack.push(path);
                }
                continue;
            }
            // Symlinks are skipped: they may point outside the project.
            if !file_type.is_file() || !looks_textish(&path) {
                continue;
            }
            if !entry.metadata().is_ok_and(|m| m.len() <= MAX_FILE_BYTES) {
                continue;
            }
            let Ok(text) = fs::read_to_string(&path) else {
                continue;
            };
            if !visit(&path, &text) {
                return;
            }
        }
    }
}

fn search_project(root: &Path, query: &str, out: &mut Vec<GrepHit>) {
    walk_text_files(root, &mut |path, text| {
        for (i, line) in text.lines().enumerate() {
            if out.len() >= MAX_HITS {
                return false;
            }
            if lexn_core::find_ci(line, query, 0).is_some() {
                out.push(GrepHit {
                    path: path.to_path_buf(),
                    line: i + 1,
                    preview: line.chars().take(120).collect(),
                });
            }
        }
        true
    });
}

fn looks_textish(path: &Path) -> bool {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some(
            "rs" | "toml" | "md" | "txt" | "json" | "yml" | "yaml" | "py" | "js" | "ts" | "tsx"
            | "go" | "c" | "h" | "cpp" | "hpp" | "css" | "html" | "sh" | "lex" | "txr" | "svg"
            | "xml" | "scss" | "vue" | "svelte" | "rb" | "java" | "kt" | "swift",
        ) => true,
        None => matches!(
            path.file_name().and_then(|n| n.to_str()),
            Some("Makefile" | "Dockerfile" | "LICENSE" | "README" | "Cargo.lock" | "AGENTS.md")
        ),
        _ => false,
    }
}

pub struct GrepView<'a> {
    pub grep: &'a GrepOverlay,
    pub theme: &'a Theme,
    pub catalog: &'a Catalog,
}

impl Widget for GrepView<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        if !self.grep.open {
            return;
        }
        let width = area.width.clamp(30, 80);
        let height = area.height.clamp(8, 22);
        let x = area.x + area.width.saturating_sub(width) / 2;
        let y = area.y + 1;
        let rect = Rect {
            x,
            y,
            width,
            height,
        };
        Clear.render(rect, buf);

        let border = theme_style(self.theme, ThemeToken::Border);
        let menu = theme_style(self.theme, ThemeToken::Menu);
        let selected = theme_style(self.theme, ThemeToken::MenuSelected);
        let title = self.catalog.t("grep.title");
        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(border)
            .title(Span::styled(
                format!(" {title} · {} ", self.grep.root.display()),
                menu,
            ))
            .style(menu);
        let inner = block.inner(rect);
        block.render(rect, buf);

        let find_style = if self.grep.replace_mode {
            menu
        } else {
            selected
        };
        let q = format!(
            "/{}{}",
            self.grep.query,
            if self.grep.replace_mode { "" } else { "█" }
        );
        buf.set_line(
            inner.x,
            inner.y,
            &Line::from(Span::styled(q, find_style)),
            inner.width,
        );
        let mut list_top = inner.y + 1;
        if self.grep.replace_mode || !self.grep.replace_with.is_empty() {
            let repl_style = if self.grep.replace_mode {
                selected
            } else {
                menu
            };
            let r = format!(
                "={}{}",
                self.grep.replace_with,
                if self.grep.replace_mode { "█" } else { "" }
            );
            buf.set_line(
                inner.x,
                inner.y + 1,
                &Line::from(Span::styled(r, repl_style)),
                inner.width,
            );
            list_top = inner.y + 2;
        }

        let list_h = inner.bottom().saturating_sub(list_top + 1) as usize;
        let mut scroll = self.grep.scroll;
        if self.grep.selected < scroll {
            scroll = self.grep.selected;
        } else if list_h > 0 && self.grep.selected >= scroll + list_h {
            scroll = self.grep.selected + 1 - list_h;
        }

        for row in 0..list_h {
            let idx = scroll + row;
            let y = list_top + row as u16;
            if y >= inner.bottom() {
                break;
            }
            let Some(hit) = self.grep.hits.get(idx) else {
                break;
            };
            let rel = hit.path.strip_prefix(&self.grep.root).unwrap_or(&hit.path);
            let label = format!("{:>4}:{}:{}", hit.line, rel.display(), hit.preview.trim());
            let style = if idx == self.grep.selected {
                selected
            } else {
                menu
            };
            let text: String = label.chars().take(inner.width as usize).collect();
            buf.set_line(
                inner.x,
                y,
                &Line::from(Span::styled(text, style)),
                inner.width,
            );
        }

        let hint = if self.grep.replace_mode {
            self.catalog.t("grep.replace_hint")
        } else {
            self.catalog.t("grep.hint")
        };
        let footer = format!(
            "{} · {}",
            hint,
            if self.grep.hits.is_empty() {
                self.catalog.t("grep.empty").to_string()
            } else {
                format!("{}/{}", self.grep.selected + 1, self.grep.hits.len())
            }
        );
        buf.set_line(
            inner.x,
            inner.bottom().saturating_sub(1),
            &Line::from(Span::styled(footer, menu)),
            inner.width,
        );
    }
}
