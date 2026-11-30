//! Wiki overlay: backlinks to the current note + project tag index.
//!
//! Project scan runs on a background thread so large vaults don't freeze the TUI.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;

use lexn_core::{find_tags, find_wikilinks};
use lexn_highlight::{Theme, ThemeToken};
use lexn_i18n::Catalog;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Widget};

use crate::explorer::SKIP_DIRS;
use crate::paint::theme_style;

const MAX_FILE_BYTES: u64 = 512 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WikiTab {
    #[default]
    Backlinks,
    Tags,
}

#[derive(Debug, Clone)]
pub struct WikiHit {
    pub path: PathBuf,
    pub line: usize,
    pub preview: String,
}

type WikiScanResult = (u64, Vec<WikiHit>, Vec<(String, Vec<WikiHit>)>);

#[derive(Debug, Default)]
pub struct WikiPanel {
    pub open: bool,
    pub root: PathBuf,
    pub note_stem: String,
    pub tab: WikiTab,
    pub backlinks: Vec<WikiHit>,
    pub tags: Vec<(String, Vec<WikiHit>)>,
    pub selected: usize,
    pub scroll: usize,
    scan_gen: u64,
    scan_rx: Option<Receiver<WikiScanResult>>,
    /// True while a background vault scan is running.
    pub scanning: bool,
}

impl WikiPanel {
    pub fn open_for(&mut self, root: PathBuf, current: Option<&Path>) {
        self.open = true;
        self.root = root;
        self.note_stem = current
            .and_then(|p| p.file_stem())
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_string();
        self.tab = WikiTab::Backlinks;
        self.selected = 0;
        self.scroll = 0;
        self.backlinks.clear();
        self.tags.clear();
        self.start_scan();
    }

    pub fn close(&mut self) {
        self.open = false;
        self.backlinks.clear();
        self.tags.clear();
        self.selected = 0;
        self.scroll = 0;
        self.scan_gen = self.scan_gen.wrapping_add(1);
        self.scan_rx = None;
        self.scanning = false;
    }

    fn start_scan(&mut self) {
        self.scan_gen = self.scan_gen.wrapping_add(1);
        let job_id = self.scan_gen;
        let root = self.root.clone();
        let stem = self.note_stem.clone();
        let (tx, rx) = mpsc::channel();
        self.scan_rx = Some(rx);
        self.scanning = true;
        thread::spawn(move || {
            let (backlinks, tags) = scan_wiki(&root, &stem);
            let _ = tx.send((job_id, backlinks, tags));
        });
    }

    /// Apply finished scan. Returns true when fresh results landed.
    pub fn poll_rebuild(&mut self) -> bool {
        let Some(rx) = &self.scan_rx else {
            return false;
        };
        match rx.try_recv() {
            Ok((job_id, backlinks, tags)) if job_id == self.scan_gen => {
                self.backlinks = backlinks;
                self.tags = tags;
                self.scan_rx = None;
                self.scanning = false;
                self.selected = 0;
                self.scroll = 0;
                true
            }
            Ok(_) => false,
            Err(TryRecvError::Empty) => false,
            Err(TryRecvError::Disconnected) => {
                self.scan_rx = None;
                self.scanning = false;
                false
            }
        }
    }

    pub fn toggle_tab(&mut self) {
        self.tab = match self.tab {
            WikiTab::Backlinks => WikiTab::Tags,
            WikiTab::Tags => WikiTab::Backlinks,
        };
        self.selected = 0;
        self.scroll = 0;
    }

    pub fn move_up(&mut self) {
        if self.selected > 0 {
            self.selected -= 1;
        }
    }

    pub fn move_down(&mut self) {
        let n = self.list_len();
        if n > 0 {
            self.selected = (self.selected + 1).min(n - 1);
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

    pub fn current_hit(&self) -> Option<&WikiHit> {
        match self.tab {
            WikiTab::Backlinks => self.backlinks.get(self.selected),
            WikiTab::Tags => {
                let mut i = 0usize;
                for (_tag, hits) in &self.tags {
                    for h in hits {
                        if i == self.selected {
                            return Some(h);
                        }
                        i += 1;
                    }
                }
                None
            }
        }
    }

    fn list_len(&self) -> usize {
        match self.tab {
            WikiTab::Backlinks => self.backlinks.len(),
            WikiTab::Tags => self.tags.iter().map(|(_, h)| h.len()).sum(),
        }
    }

}

fn scan_wiki(root: &Path, note_stem: &str) -> (Vec<WikiHit>, Vec<(String, Vec<WikiHit>)>) {
    let mut backlinks = Vec::new();
    let mut tag_map: std::collections::BTreeMap<String, Vec<WikiHit>> =
        std::collections::BTreeMap::new();
    let stem = note_stem.to_ascii_lowercase();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            if entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                if SKIP_DIRS.contains(&name.as_str()) || name.starts_with('.') {
                    continue;
                }
                stack.push(path);
                continue;
            }
            if !is_wiki_file(&path) {
                continue;
            }
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            if meta.len() > MAX_FILE_BYTES {
                continue;
            }
            let Ok(text) = fs::read_to_string(&path) else {
                continue;
            };
            let is_self = path
                .file_stem()
                .and_then(|s| s.to_str())
                .is_some_and(|s| s.eq_ignore_ascii_case(note_stem));
            if !stem.is_empty() && !is_self {
                for link in find_wikilinks(&text) {
                    if link.target.eq_ignore_ascii_case(note_stem)
                        || link
                            .target
                            .rsplit(['/', '\\'])
                            .next()
                            .is_some_and(|t| t.eq_ignore_ascii_case(note_stem))
                    {
                        let line = text[..link.range.start].matches('\n').count() + 1;
                        let preview: String = text[link.range.clone()].chars().take(80).collect();
                        backlinks.push(WikiHit {
                            path: path.clone(),
                            line,
                            preview,
                        });
                    }
                }
            }
            for tag in find_tags(&text) {
                let line = text[..tag.range.start].matches('\n').count() + 1;
                let preview = format!("#{}", tag.name);
                tag_map.entry(tag.name).or_default().push(WikiHit {
                    path: path.clone(),
                    line,
                    preview,
                });
            }
        }
    }
    (backlinks, tag_map.into_iter().collect())
}

fn is_wiki_file(path: &Path) -> bool {
    matches!(
        path.extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_ascii_lowercase())
            .as_deref(),
        Some("md" | "markdown" | "txt" | "lex" | "txr")
    )
}

pub struct WikiPanelView<'a> {
    pub panel: &'a WikiPanel,
    pub theme: &'a Theme,
    pub catalog: &'a Catalog,
}

impl Widget for WikiPanelView<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        if !self.panel.open {
            return;
        }
        let width = area.width.clamp(36, 72);
        let height = area.height.clamp(10, 22);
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
        let title = match self.panel.tab {
            WikiTab::Backlinks => self.catalog.t("wiki.backlinks"),
            WikiTab::Tags => self.catalog.t("wiki.tags"),
        };
        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(border)
            .title(Span::styled(
                format!(" {title} · {} ", self.panel.note_stem),
                menu,
            ))
            .style(menu);
        let inner = block.inner(rect);
        block.render(rect, buf);

        let hint = self.catalog.t("wiki.panel_hint");
        buf.set_line(
            inner.x,
            inner.y,
            &Line::from(Span::styled(hint, menu)),
            inner.width,
        );

        let list_top = inner.y + 1;
        let list_h = inner.height.saturating_sub(2) as usize;
        let rows = collect_rows(self.panel);
        let mut scroll = self.panel.scroll;
        if self.panel.selected < scroll {
            scroll = self.panel.selected;
        } else if list_h > 0 && self.panel.selected >= scroll + list_h {
            scroll = self.panel.selected + 1 - list_h;
        }

        for row in 0..list_h {
            let idx = scroll + row;
            let y = list_top + row as u16;
            if y >= inner.bottom().saturating_sub(1) {
                break;
            }
            let Some(label) = rows.get(idx) else {
                break;
            };
            let style = if idx == self.panel.selected {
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

        let footer = if rows.is_empty() {
            self.catalog.t("wiki.empty").to_string()
        } else {
            format!("{}/{}", self.panel.selected + 1, rows.len())
        };
        buf.set_line(
            inner.x,
            inner.bottom().saturating_sub(1),
            &Line::from(Span::styled(footer, menu)),
            inner.width,
        );
    }
}

fn collect_rows(panel: &WikiPanel) -> Vec<String> {
    match panel.tab {
        WikiTab::Backlinks => panel
            .backlinks
            .iter()
            .map(|h| {
                let rel = h.path.strip_prefix(&panel.root).unwrap_or(&h.path);
                format!("{}:{}  {}", rel.display(), h.line, h.preview)
            })
            .collect(),
        WikiTab::Tags => {
            let mut rows = Vec::new();
            for (tag, hits) in &panel.tags {
                for h in hits {
                    let rel = h.path.strip_prefix(&panel.root).unwrap_or(&h.path);
                    rows.push(format!("#{tag}  {}:{}", rel.display(), h.line));
                }
            }
            rows
        }
    }
}
