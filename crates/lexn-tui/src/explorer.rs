//! Project navigator: tree by default, fuzzy flat list on type (wiki killer feature).
//!
//! Ctrl+E / F2 — overlay. Typing filters; empty query restores tree.
//! Ctrl+O suspends the TUI for an interactive shell (see `suspend`).
//! Fuzzy file index builds on a background thread so huge trees don't freeze open.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;
use std::time::SystemTime;

use lexn_highlight::Theme;
use lexn_i18n::Catalog;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, BorderType, Clear, Widget};

use crate::file_risk::{
    self, OpenWarnReason, PreviewPayload, format_entry_status_ex, format_size,
    load_preview_with_skip, open_warn,
};
use crate::md_preview::rich_to_line;
use crate::fs_perm::{is_executable_file, is_hidden_name};
use crate::paint::{
    panel_base, panel_border, panel_border_active, panel_border_inactive, panel_cursor, panel_dir,
    panel_exec, panel_hidden, panel_hidden_dir, panel_hidden_exec, panel_marked, panel_title,
};

/// Pending «open this risky file?» — only Y/N/←/→/Enter/Esc hit the dialog;
/// ↑/↓ still browse the list underneath.
#[derive(Debug, Clone)]
pub struct OpenConfirm {
    pub path: PathBuf,
    pub reason: OpenWarnReason,
    pub size: u64,
    /// `true` = Yes focused, `false` = No.
    pub focus_yes: bool,
}

#[derive(Debug, Clone, Default)]
pub struct PreviewState {
    pub open: bool,
    pub path: Option<PathBuf>,
    pub payload: PreviewPayload,
    /// Line offset into preview body.
    pub scroll: usize,
}

pub(crate) const SKIP_DIRS: &[&str] = &[
    ".git",
    "target",
    "node_modules",
    ".cargo",
    "__pycache__",
    ".venv",
    "venv",
    "dist",
    "build",
];

const MAX_INDEX: usize = 5_000;

/// Panel list ordering (dirs always first). Cycle with Ctrl+F3 in FM.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SortMode {
    #[default]
    Name,
    Size,
    Mtime,
}

impl SortMode {
    pub fn next(self) -> Self {
        match self {
            Self::Name => Self::Size,
            Self::Size => Self::Mtime,
            Self::Mtime => Self::Name,
        }
    }

    pub fn i18n_key(self) -> &'static str {
        match self {
            Self::Name => "explorer.sort_name",
            Self::Size => "explorer.sort_size",
            Self::Mtime => "explorer.sort_mtime",
        }
    }
}

#[derive(Debug, Clone)]
struct Entry {
    path: PathBuf,
    name: String,
    is_dir: bool,
    depth: usize,
    expanded: bool,
    /// Unix execute bit (files only); painted green + `*`.
    is_exec: bool,
    /// Name starts with `.` (not `..`).
    is_hidden: bool,
}

#[derive(Debug, Clone)]
struct IndexedFile {
    path: PathBuf,
    /// Path relative to root, for matching/display.
    rel: String,
    name: String,
}

#[derive(Debug, Clone)]
struct FuzzyHit {
    path: PathBuf,
    rel: String,
    score: i32,
}

#[derive(Debug)]
pub struct Explorer {
    pub open: bool,
    root: PathBuf,
    /// Depth-first visible tree rows.
    rows: Vec<Entry>,
    /// Flat file index for fuzzy (files only).
    index: Vec<IndexedFile>,
    /// Generation counter — ignore stale async results after reopen/close.
    index_gen: u64,
    index_rx: Option<Receiver<(u64, Vec<IndexedFile>)>>,
    /// True while a background index job is in flight.
    pub indexing: bool,
    /// Non-empty → fuzzy mode (flat list).
    query: String,
    fuzzy_hits: Vec<FuzzyHit>,
    cursor: usize,
    scroll: usize,
    pub preview: PreviewState,
    pub open_confirm: Option<OpenConfirm>,
    /// When true, right panel (info / Quick Look) owns focus chrome.
    pub right_focused: bool,
    /// FAR/MC-style multi-select (Insert). Operations use marks, else the cursor row.
    marked: HashSet<PathBuf>,
    /// Recursive dir sizes measured via Space Quick Look.
    dir_sizes: HashMap<PathBuf, u64>,
    pub sort: SortMode,
}

impl Default for Explorer {
    fn default() -> Self {
        Self {
            open: false,
            root: PathBuf::from("."),
            rows: Vec::new(),
            index: Vec::new(),
            index_gen: 0,
            index_rx: None,
            indexing: false,
            query: String::new(),
            fuzzy_hits: Vec::new(),
            cursor: 0,
            scroll: 0,
            preview: PreviewState::default(),
            open_confirm: None,
            right_focused: false,
            marked: HashSet::new(),
            dir_sizes: HashMap::new(),
            sort: SortMode::Name,
        }
    }
}

impl Explorer {
    pub fn open_at(&mut self, root: PathBuf) {
        self.open = true;
        self.chdir(root, None);
    }

    /// Change panel directory; optional `select_name` places the cursor on that child.
    fn chdir(&mut self, root: PathBuf, select_name: Option<String>) {
        self.root = root;
        self.rows.clear();
        self.query.clear();
        self.fuzzy_hits.clear();
        self.cursor = 0;
        self.scroll = 0;
        self.preview = PreviewState::default();
        self.open_confirm = None;
        self.right_focused = false;
        self.marked.clear();
        self.dir_sizes.clear();
        self.rebuild_tree();
        self.start_index_job();
        if let Some(name) = select_name {
            if let Some(i) = self
                .rows
                .iter()
                .position(|e| e.name == name && e.is_dir && e.name != "..")
            {
                self.cursor = i;
            }
        }
    }

    /// Cycle Name → Size → Mtime and rebuild the visible tree.
    pub fn cycle_sort(&mut self) -> SortMode {
        self.sort = self.sort.next();
        let select = self
            .current_path()
            .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()));
        let root = self.root.clone();
        let marked = std::mem::take(&mut self.marked);
        let dir_sizes = std::mem::take(&mut self.dir_sizes);
        self.rows.clear();
        self.query.clear();
        self.fuzzy_hits.clear();
        self.cursor = 0;
        self.scroll = 0;
        self.preview = PreviewState::default();
        self.open_confirm = None;
        self.right_focused = false;
        self.rebuild_tree();
        self.start_index_job();
        self.marked = marked.into_iter().filter(|p| p.exists()).collect();
        self.dir_sizes = dir_sizes
            .into_iter()
            .filter(|(p, _)| p.exists())
            .collect();
        if let Some(name) = select {
            if let Some(i) = self.rows.iter().position(|e| e.name == name) {
                self.cursor = i;
            }
        }
        let _ = root;
        self.sort
    }

    /// Status-bar fragment for the cursor row (mtime · size · perms).
    pub fn format_current_status(&self) -> Option<String> {
        let path = self.current_path()?;
        let dir_bytes = if path.is_dir() {
            self.dir_sizes.get(&path).copied()
        } else {
            None
        };
        Some(format_entry_status_ex(&path, dir_bytes))
    }

    fn rebuild_tree(&mut self) {
        self.rows.clear();
        if let Some(parent) = parent_dir(&self.root) {
            self.rows.push(Entry {
                path: parent,
                name: "..".into(),
                is_dir: true,
                depth: 0,
                expanded: false,
                is_exec: false,
                is_hidden: false,
            });
        }
        let insert_at = self.rows.len();
        self.load_children(&self.root.clone(), 0, insert_at);
    }

    /// Go to the parent of the current root (FAR `..` / Backspace). Returns false at FS root.
    pub fn go_parent(&mut self) -> bool {
        let old = self.root.clone();
        let Some(parent) = parent_dir(&old) else {
            return false;
        };
        let select = old
            .file_name()
            .map(|n| n.to_string_lossy().into_owned());
        self.chdir(parent, select);
        true
    }

    /// Enter the directory under the cursor as the new panel root.
    pub fn enter_dir(&mut self) -> bool {
        if self.filtering() {
            return false;
        }
        let Some(entry) = self.rows.get(self.cursor).cloned() else {
            return false;
        };
        if entry.name == ".." {
            return self.go_parent();
        }
        if !entry.is_dir {
            return false;
        }
        self.chdir(entry.path, None);
        true
    }

    fn is_parent_row(&self) -> bool {
        !self.filtering() && self.rows.get(self.cursor).is_some_and(|e| e.name == "..")
    }

    pub fn close(&mut self) {
        self.open = false;
        self.query.clear();
        self.fuzzy_hits.clear();
        self.preview = PreviewState::default();
        self.open_confirm = None;
        self.right_focused = false;
        // Bump gen so any in-flight job is ignored when it finishes.
        self.index_gen = self.index_gen.wrapping_add(1);
        self.index_rx = None;
        self.indexing = false;
    }

    fn start_index_job(&mut self) {
        self.index.clear();
        self.index_gen = self.index_gen.wrapping_add(1);
        let job_id = self.index_gen;
        let root = self.root.clone();
        let (tx, rx) = mpsc::channel();
        self.index_rx = Some(rx);
        self.indexing = true;
        thread::spawn(move || {
            let idx = build_file_index(&root);
            let _ = tx.send((job_id, idx));
        });
    }

    /// Apply finished index jobs. Returns true when a fresh index landed.
    pub fn poll_index(&mut self) -> bool {
        let Some(rx) = &self.index_rx else {
            return false;
        };
        match rx.try_recv() {
            Ok((job_id, idx)) if job_id == self.index_gen => {
                self.index = idx;
                self.index_rx = None;
                self.indexing = false;
                if self.filtering() {
                    self.recompute_fuzzy();
                }
                true
            }
            Ok(_) => false, // stale generation
            Err(TryRecvError::Empty) => false,
            Err(TryRecvError::Disconnected) => {
                self.index_rx = None;
                self.indexing = false;
                false
            }
        }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Path under the cursor (file or dir), if any.
    pub fn current_path(&self) -> Option<PathBuf> {
        if self.filtering() {
            self.fuzzy_hits.get(self.cursor).map(|h| h.path.clone())
        } else {
            self.rows.get(self.cursor).map(|e| e.path.clone())
        }
    }

    pub fn current_is_dir(&self) -> bool {
        if self.filtering() {
            return false;
        }
        self.rows.get(self.cursor).is_some_and(|e| e.is_dir)
    }

    /// Space — toggle Quick Look; on directories, measure recursive size into the cache.
    pub fn toggle_preview(&mut self) {
        let Some(path) = self.current_path() else {
            return;
        };
        if self.preview.open && self.preview.path.as_ref() == Some(&path) {
            self.preview.open = false;
            self.preview.scroll = 0;
            self.right_focused = false;
            return;
        }
        self.preview.open = true;
        self.preview.scroll = 0;
        self.right_focused = true;
        self.preview.path = Some(path.clone());
        self.preview.payload = load_preview_with_skip(&path, 12_000, SKIP_DIRS);
        if path.is_dir() && !self.preview.payload.error {
            self.dir_sizes.insert(path, self.preview.payload.bytes);
        }
    }

    /// Refresh preview if it is open (after ↑/↓ on the left panel).
    pub fn refresh_preview_if_open(&mut self) {
        if !self.preview.open {
            return;
        }
        let Some(path) = self.current_path() else {
            self.preview.open = false;
            return;
        };
        self.preview.scroll = 0;
        self.preview.path = Some(path.clone());
        self.preview.payload = load_preview_with_skip(&path, 12_000, SKIP_DIRS);
        if path.is_dir() && !self.preview.payload.error {
            self.dir_sizes.insert(path, self.preview.payload.bytes);
        }
    }

    pub fn preview_scroll_by(&mut self, delta: isize, view_width: usize, soft_wrap: bool) {
        if !self.preview.open {
            return;
        }
        self.right_focused = true;
        let text_w = view_width.saturating_sub(2).max(1); // borders / pad
        let max = self
            .preview
            .payload
            .visual_line_count(text_w, soft_wrap)
            .saturating_sub(1);
        if delta >= 0 {
            self.preview.scroll = (self.preview.scroll + delta as usize).min(max);
        } else {
            self.preview.scroll = self.preview.scroll.saturating_sub((-delta) as usize);
        }
    }

    pub fn focus_left(&mut self) {
        self.right_focused = false;
    }

    pub fn focus_right(&mut self) {
        self.right_focused = true;
    }

    /// Ask to open `path` if risky; returns `Some(path)` when safe to open immediately.
    pub fn request_open(&mut self, path: PathBuf) -> Option<PathBuf> {
        if let Some(reason) = open_warn(&path) {
            let size = file_risk::file_size(&path).unwrap_or(0);
            self.open_confirm = Some(OpenConfirm {
                path,
                reason,
                size,
                focus_yes: false, // default No — safer
            });
            None
        } else {
            Some(path)
        }
    }

    /// While confirm is open and user browses: retarget warn to current file (or clear).
    pub fn resync_open_confirm(&mut self) {
        if self.open_confirm.is_none() {
            return;
        }
        let focus_yes = self
            .open_confirm
            .as_ref()
            .map(|c| c.focus_yes)
            .unwrap_or(false);
        let Some(path) = self.current_path() else {
            self.open_confirm = None;
            return;
        };
        if path.is_dir() {
            self.open_confirm = None;
            return;
        }
        if let Some(reason) = open_warn(&path) {
            let size = file_risk::file_size(&path).unwrap_or(0);
            self.open_confirm = Some(OpenConfirm {
                path,
                reason,
                size,
                focus_yes,
            });
        } else {
            self.open_confirm = None;
        }
    }

    pub fn dismiss_open_confirm(&mut self) {
        self.open_confirm = None;
    }

    pub fn toggle(&mut self, root: PathBuf) {
        if self.open {
            self.close();
        } else {
            self.open_at(root);
        }
    }

    pub fn filtering(&self) -> bool {
        !self.query.is_empty()
    }

    pub fn query(&self) -> &str {
        &self.query
    }

    pub fn visible_len(&self) -> usize {
        if self.filtering() {
            self.fuzzy_hits.len()
        } else {
            self.rows.len()
        }
    }

    fn load_children(&mut self, dir: &Path, depth: usize, insert_at: usize) {
        let mut kids = read_dir_sorted(dir, self.sort, &self.dir_sizes);
        kids.retain(|e| {
            if e.is_dir {
                !SKIP_DIRS.contains(&e.name.as_str())
            } else {
                true
            }
        });
        for (at, k) in (insert_at..).zip(kids) {
            let is_hidden = is_hidden_name(&k.name);
            let is_exec = is_executable_file(&k.path, k.is_dir);
            self.rows.insert(
                at,
                Entry {
                    path: k.path,
                    name: k.name,
                    is_dir: k.is_dir,
                    depth,
                    expanded: false,
                    is_exec,
                    is_hidden,
                },
            );
        }
    }

    /// Refresh exec flag after chmod / +x on the cursor row.
    pub fn refresh_entry_flags_at_cursor(&mut self) {
        if self.filtering() {
            return;
        }
        let Some(e) = self.rows.get_mut(self.cursor) else {
            return;
        };
        e.is_hidden = is_hidden_name(&e.name);
        e.is_exec = is_executable_file(&e.path, e.is_dir);
    }

    /// Re-read the panel directory after an external shell session (Ctrl+O).
    /// Keeps root, cursor name, fuzzy query, marks, and Quick Look when possible.
    pub fn soft_reload(&mut self) {
        if !self.open {
            return;
        }
        let select = self
            .current_path()
            .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()));
        let preview_open = self.preview.open;
        let preview_scroll = self.preview.scroll;
        let right_focused = self.right_focused;
        let query = std::mem::take(&mut self.query);
        let marked = std::mem::take(&mut self.marked);

        self.rows.clear();
        self.fuzzy_hits.clear();
        self.cursor = 0;
        self.scroll = 0;
        self.open_confirm = None;
        self.rebuild_tree();

        if !query.is_empty() {
            self.query = query;
            self.recompute_fuzzy();
        } else if let Some(name) = select {
            if let Some(i) = self.rows.iter().position(|e| e.name == name) {
                self.cursor = i;
            }
        }

        self.marked = marked
            .into_iter()
            .filter(|p| p.exists())
            .collect();

        if preview_open {
            self.preview.open = true;
            self.preview.scroll = preview_scroll;
            self.right_focused = right_focused;
            self.refresh_preview_if_open();
        } else {
            self.preview = PreviewState::default();
            self.right_focused = false;
        }
    }

    pub fn marked_count(&self) -> usize {
        self.marked.len()
    }

    pub fn is_marked(&self, path: &Path) -> bool {
        self.marked.contains(path)
    }

    pub fn clear_marks(&mut self) {
        self.marked.clear();
    }

    /// Toggle mark on the cursor row (skip `..`), then move down — FAR Insert.
    pub fn toggle_mark_cursor(&mut self) {
        if self.is_parent_row() {
            self.move_down();
            return;
        }
        let Some(path) = self.current_path() else {
            return;
        };
        if !self.marked.remove(&path) {
            self.marked.insert(path);
        }
        self.move_down();
    }

    /// Marked paths, or the single cursor path when nothing is marked.
    pub fn targets_for_op(&self) -> Vec<PathBuf> {
        if !self.marked.is_empty() {
            let mut v: Vec<PathBuf> = self.marked.iter().cloned().collect();
            v.sort();
            return v;
        }
        if self.is_parent_row() {
            return Vec::new();
        }
        self.current_path().into_iter().collect()
    }

    pub fn move_up(&mut self) {
        if self.cursor > 0 {
            self.cursor -= 1;
            self.refresh_preview_if_open();
        }
    }

    pub fn move_down(&mut self) {
        if self.cursor + 1 < self.visible_len() {
            self.cursor += 1;
            self.refresh_preview_if_open();
        }
    }

    pub fn ensure_visible(&mut self, height: usize) {
        if height == 0 {
            return;
        }
        if self.cursor < self.scroll {
            self.scroll = self.cursor;
        } else if self.cursor >= self.scroll + height {
            self.scroll = self.cursor + 1 - height;
        }
    }

    /// Push character into fuzzy query (tree → flat instantly).
    pub fn push_query_char(&mut self, c: char) {
        if c.is_control() {
            return;
        }
        self.query.push(c);
        self.recompute_fuzzy();
    }

    pub fn backspace_query(&mut self) -> bool {
        if self.query.is_empty() {
            return false;
        }
        self.query.pop();
        if self.query.is_empty() {
            self.fuzzy_hits.clear();
            self.cursor = 0;
            self.scroll = 0;
        } else {
            self.recompute_fuzzy();
        }
        true
    }

    /// Clear filter and return to tree. Returns true if had a query.
    pub fn clear_query(&mut self) -> bool {
        if self.query.is_empty() {
            return false;
        }
        self.query.clear();
        self.fuzzy_hits.clear();
        self.cursor = 0;
        self.scroll = 0;
        true
    }

    fn recompute_fuzzy(&mut self) {
        let q = self.query.to_lowercase();
        let mut hits: Vec<FuzzyHit> = self
            .index
            .iter()
            .filter_map(|f| {
                let score = fuzzy_score(&f.rel.to_lowercase(), &f.name.to_lowercase(), &q)?;
                Some(FuzzyHit {
                    path: f.path.clone(),
                    rel: f.rel.clone(),
                    score,
                })
            })
            .collect();
        hits.sort_by(|a, b| {
            b.score
                .cmp(&a.score)
                .then_with(|| a.rel.len().cmp(&b.rel.len()))
        });
        hits.truncate(200);
        self.fuzzy_hits = hits;
        self.cursor = 0;
        self.scroll = 0;
    }

    /// Enter: fuzzy → open file; tree → enter dir (or `..`) / open file.
    /// Directory expand/collapse is Right / Left (tree), not Enter.
    pub fn activate(&mut self) -> Option<PathBuf> {
        if self.filtering() {
            return self.fuzzy_hits.get(self.cursor).map(|h| h.path.clone());
        }
        let entry = self.rows.get(self.cursor).cloned()?;
        if entry.is_dir {
            let _ = self.enter_dir();
            None
        } else {
            Some(entry.path)
        }
    }

    /// Toggle expand/collapse for the directory under the cursor (→ / ←).
    pub fn toggle_expand(&mut self) {
        if self.filtering() || self.is_parent_row() {
            return;
        }
        let Some(entry) = self.rows.get(self.cursor).cloned() else {
            return;
        };
        if !entry.is_dir {
            return;
        }
        if entry.expanded {
            self.collapse_at(self.cursor);
        } else {
            self.expand_at(self.cursor);
        }
    }

    fn expand_at(&mut self, idx: usize) {
        let Some(entry) = self.rows.get(idx).cloned() else {
            return;
        };
        if !entry.is_dir || entry.expanded || entry.name == ".." {
            return;
        }
        self.rows[idx].expanded = true;
        self.load_children(&entry.path, entry.depth + 1, idx + 1);
    }

    fn collapse_at(&mut self, idx: usize) {
        let Some(entry) = self.rows.get(idx).cloned() else {
            return;
        };
        if !entry.is_dir || !entry.expanded {
            return;
        }
        self.rows[idx].expanded = false;
        let depth = entry.depth;
        let mut remove_until = idx + 1;
        while remove_until < self.rows.len() && self.rows[remove_until].depth > depth {
            remove_until += 1;
        }
        self.rows.drain(idx + 1..remove_until);
        if self.cursor >= self.rows.len() {
            self.cursor = self.rows.len().saturating_sub(1);
        }
    }

    pub fn current_is_expanded_dir(&self) -> bool {
        if self.filtering() {
            return false;
        }
        self.rows
            .get(self.cursor)
            .is_some_and(|e| e.is_dir && e.expanded)
    }

    /// Current scroll offset of the visible list (mouse hit-testing).
    pub fn scroll(&self) -> usize {
        self.scroll
    }

    /// Current cursor row index into the visible list (mouse hit-testing).
    pub fn cursor(&self) -> usize {
        self.cursor
    }

    /// Set the cursor to an absolute row in the visible list (mouse click).
    pub fn set_cursor(&mut self, idx: usize) {
        let n = self.visible_len();
        if n == 0 {
            self.cursor = 0;
            return;
        }
        self.cursor = idx.min(n - 1);
        self.refresh_preview_if_open();
    }
}

/// Subsequence fuzzy score; `None` if not a match.
/// Prefers contiguous runs and matches in the file name.
fn fuzzy_score(rel_lower: &str, name_lower: &str, query: &str) -> Option<i32> {
    if query.is_empty() {
        return Some(0);
    }
    let in_name = subsequence_score(name_lower, query);
    let in_rel = subsequence_score(rel_lower, query);
    match (in_name, in_rel) {
        (Some(n), Some(r)) => Some(n.saturating_add(40).max(r)),
        (Some(n), None) => Some(n.saturating_add(40)),
        (None, Some(r)) => Some(r),
        (None, None) => None,
    }
}

fn subsequence_score(hay: &str, needle: &str) -> Option<i32> {
    let hay: Vec<char> = hay.chars().collect();
    let needle: Vec<char> = needle.chars().collect();
    if needle.is_empty() {
        return Some(0);
    }
    let mut score = 0i32;
    let mut hi = 0usize;
    let mut prev_match = None::<usize>;
    for &nc in &needle {
        let mut found = false;
        while hi < hay.len() {
            if hay[hi] == nc {
                score += 10;
                if let Some(p) = prev_match {
                    if hi == p + 1 {
                        score += 25; // contiguous bonus
                    }
                    score += 2_i32.saturating_sub((hi - p) as i32); // proximity
                }
                if hi == 0 || hay[hi - 1] == '/' || hay[hi - 1] == '_' || hay[hi - 1] == '-' {
                    score += 15; // boundary
                }
                prev_match = Some(hi);
                hi += 1;
                found = true;
                break;
            }
            hi += 1;
        }
        if !found {
            return None;
        }
    }
    // Prefer shorter paths
    score += 1000_i32.saturating_sub(hay.len() as i32);
    Some(score)
}

fn build_file_index(root: &Path) -> Vec<IndexedFile> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(rd) = fs::read_dir(&dir) else {
            continue;
        };
        for ent in rd.flatten() {
            let path = ent.path();
            let name = ent.file_name().to_string_lossy().into_owned();
            if path.is_dir() {
                if SKIP_DIRS.contains(&name.as_str()) {
                    continue;
                }
                stack.push(path);
            } else {
                let rel = path
                    .strip_prefix(root)
                    .unwrap_or(&path)
                    .to_string_lossy()
                    .replace('\\', "/");
                out.push(IndexedFile { path, rel, name });
                if out.len() >= MAX_INDEX {
                    return out;
                }
            }
        }
    }
    out.sort_by_key(|a| a.rel.to_lowercase());
    out
}

struct DirEnt {
    path: PathBuf,
    name: String,
    is_dir: bool,
    size: u64,
    mtime: Option<SystemTime>,
}

fn read_dir_sorted(
    dir: &Path,
    sort: SortMode,
    dir_sizes: &HashMap<PathBuf, u64>,
) -> Vec<DirEnt> {
    let Ok(rd) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut v: Vec<DirEnt> = rd
        .flatten()
        .map(|e| {
            let path = e.path();
            let is_dir = path.is_dir();
            let name = e.file_name().to_string_lossy().into_owned();
            let meta = e.metadata().ok();
            let size = if is_dir {
                dir_sizes.get(&path).copied().unwrap_or(0)
            } else {
                meta.as_ref().map(|m| m.len()).unwrap_or(0)
            };
            let mtime = meta.and_then(|m| m.modified().ok());
            DirEnt {
                path,
                name,
                is_dir,
                size,
                mtime,
            }
        })
        .collect();
    v.sort_by(|a, b| {
        match (a.is_dir, b.is_dir) {
            (true, false) => return std::cmp::Ordering::Less,
            (false, true) => return std::cmp::Ordering::Greater,
            _ => {}
        }
        match sort {
            SortMode::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
            SortMode::Size => b
                .size
                .cmp(&a.size)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())),
            SortMode::Mtime => b
                .mtime
                .cmp(&a.mtime)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())),
        }
    });
    v
}

/// Walk up from `start` looking for `.git`; else return `start` (usually cwd).
/// Parent directory suitable for panel `chdir`, or `None` at filesystem root.
fn parent_dir(path: &Path) -> Option<PathBuf> {
    let parent = path.parent()?;
    if parent.as_os_str().is_empty() {
        return None;
    }
    if parent == path {
        return None;
    }
    Some(parent.to_path_buf())
}

pub fn detect_project_root(start: &Path) -> PathBuf {
    let mut cur = start.to_path_buf();
    loop {
        if cur.join(".git").exists() {
            return cur;
        }
        if !cur.pop() {
            break;
        }
    }
    start.to_path_buf()
}

pub struct ExplorerView<'a> {
    pub explorer: &'a Explorer,
    pub theme: &'a Theme,
    pub catalog: &'a Catalog,
    /// Left panel width fraction (0.2‥0.8); mouse-draggable divider.
    pub split: f32,
    /// Soft wrap for Quick Look (same flag as the editor).
    pub soft_wrap: bool,
}

impl Widget for ExplorerView<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        if !self.explorer.open || area.width < 10 || area.height < 3 {
            return;
        }

        // FAR / Norton: always dual panels filling the whole editor field — no white stub.
        Clear.render(area, buf);
        fill_rect(area, buf, panel_base(self.theme));

        let gap = 0u16;
        let split = self.split.clamp(0.2, 0.8);
        let left_w = ((area.width as f32) * split).round() as u16;
        let left_w = left_w.clamp(12, area.width.saturating_sub(12));
        let right_w = area.width.saturating_sub(left_w + gap);
        let left = Rect {
            x: area.x,
            y: area.y,
            width: left_w,
            height: area.height,
        };
        let right = Rect {
            x: area.x + left_w + gap,
            y: area.y,
            width: right_w,
            height: area.height,
        };

        let left_active = !self.explorer.right_focused;
        render_file_panel(
            self.explorer,
            self.theme,
            self.catalog,
            left,
            left_active,
            buf,
        );
        if self.explorer.preview.open {
            render_preview(
                self.explorer,
                self.theme,
                self.catalog,
                right,
                !left_active,
                self.soft_wrap,
                buf,
            );
        } else {
            render_info_panel(
                self.explorer,
                self.theme,
                self.catalog,
                right,
                !left_active,
                buf,
            );
        }

        if let Some(confirm) = &self.explorer.open_confirm {
            render_open_confirm(confirm, self.theme, self.catalog, area, buf);
        }
    }
}

fn fill_rect(area: Rect, buf: &mut Buffer, style: Style) {
    for y in area.top()..area.bottom() {
        for x in area.left()..area.right() {
            buf[(x, y)].set_style(style);
            buf[(x, y)].set_symbol(" ");
        }
    }
}

/// Classic DOS tree prefix: `│ └─` / `├─` based on sibling positions.
fn tree_branch(explorer: &Explorer, idx: usize) -> String {
    let Some(e) = explorer.rows.get(idx) else {
        return String::new();
    };
    if e.depth == 0 {
        return String::new();
    }
    let is_last_sibling = {
        let mut last = true;
        for n in &explorer.rows[idx + 1..] {
            if n.depth < e.depth {
                break;
            }
            if n.depth == e.depth {
                last = false;
                break;
            }
        }
        last
    };
    let mut s = String::new();
    for d in 1..e.depth {
        let ancestor_last = explorer.rows[..=idx]
            .iter()
            .rposition(|p| p.depth == d)
            .map(|ai| {
                let mut last = true;
                for n in &explorer.rows[ai + 1..] {
                    if n.depth < d {
                        break;
                    }
                    if n.depth == d {
                        last = false;
                        break;
                    }
                }
                last
            })
            .unwrap_or(true);
        s.push_str(if ancestor_last { "  " } else { "│ " });
    }
    s.push_str(if is_last_sibling { "└─" } else { "├─" });
    s
}

fn commander_block<'a>(title: Line<'a>, theme: &'a Theme, active: bool) -> Block<'a> {
    Block::default()
        .borders(Borders::ALL)
        .border_type(if active {
            BorderType::Double
        } else {
            BorderType::Plain
        })
        .border_style(if active {
            panel_border_active(theme)
        } else {
            panel_border_inactive(theme)
        })
        .title(title)
        .title_style(if active {
            panel_title(theme)
        } else {
            panel_title(theme).add_modifier(ratatui::style::Modifier::DIM)
        })
        .style(panel_base(theme))
}

fn render_file_panel(
    explorer: &Explorer,
    theme: &Theme,
    catalog: &Catalog,
    area: Rect,
    active: bool,
    buf: &mut Buffer,
) {
    let path_title = if explorer.filtering() {
        format!(" \\ {} ", explorer.query())
    } else {
        let p = explorer.root.display().to_string();
        let short = if p.chars().count() > (area.width as usize).saturating_sub(4) {
            format!(
                "…{}",
                p.chars()
                    .rev()
                    .take(area.width as usize - 5)
                    .collect::<String>()
                    .chars()
                    .rev()
                    .collect::<String>()
            )
        } else {
            p
        };
        format!(" {short} ")
    };
    let block = commander_block(
        Line::from(Span::styled(path_title, panel_title(theme))),
        theme,
        active,
    );
    let inner = block.inner(area);
    block.render(area, buf);

    // List area leaves one row for Commander footer inside the panel.
    let list_h = inner.height.saturating_sub(1) as usize;
    let scroll = explorer.scroll;
    let cursor = explorer.cursor;
    let base = panel_base(theme);
    let cur = panel_cursor(theme);
    let dir_st = panel_dir(theme);

    if explorer.filtering() {
        for row in 0..list_h {
            let idx = scroll + row;
            let y = inner.y + row as u16;
            let Some(hit) = explorer.fuzzy_hits.get(idx) else {
                fill_row(buf, inner.x, y, inner.width, base);
                continue;
            };
            let base_name = hit
                .path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("");
            let hidden = is_hidden_name(base_name);
            let exec = is_executable_file(&hit.path, false);
            let marked = explorer.is_marked(&hit.path);
            let style = if idx == cursor {
                cur
            } else if marked {
                panel_marked(theme)
            } else if hidden && exec {
                panel_hidden_exec(theme)
            } else if hidden {
                panel_hidden(theme)
            } else if exec {
                panel_exec(theme)
            } else {
                base
            };
            let star = if exec { "*" } else { "" };
            let tick = if marked { "•" } else { " " };
            let label = format!("{tick}{}{star}", hit.rel);
            paint_row(buf, inner.x, y, inner.width, &label, style);
        }
    } else {
        for row in 0..list_h {
            let idx = scroll + row;
            let y = inner.y + row as u16;
            let Some(e) = explorer.rows.get(idx) else {
                fill_row(buf, inner.x, y, inner.width, base);
                continue;
            };
            // FAR/NC: +/- expand, │├└ tree, name\ for dirs, name* for executables.
            // `..` is a chdir row, not a tree node — no +/-.
            let mark = if e.name == ".." {
                " "
            } else if e.is_dir {
                if e.expanded {
                    "-"
                } else {
                    "+"
                }
            } else {
                " "
            };
            let name = if e.is_dir {
                format!("{}\\", e.name)
            } else if e.is_exec {
                format!("{}*", e.name)
            } else {
                e.name.clone()
            };
            let tick = if e.name != ".." && explorer.is_marked(&e.path) {
                "•"
            } else {
                " "
            };
            let label = format!("{tick}{mark}{}{name}", tree_branch(explorer, idx));
            let marked = e.name != ".." && explorer.is_marked(&e.path);
            let style = if idx == cursor {
                cur
            } else if marked {
                panel_marked(theme)
            } else if e.is_hidden && e.is_dir {
                panel_hidden_dir(theme)
            } else if e.is_hidden && e.is_exec {
                panel_hidden_exec(theme)
            } else if e.is_hidden {
                panel_hidden(theme)
            } else if e.is_dir {
                dir_st
            } else if e.is_exec {
                panel_exec(theme)
            } else {
                base
            };
            paint_row(buf, inner.x, y, inner.width, &label, style);
        }
    }

    let footer_y = inner.bottom().saturating_sub(1);
    let n = explorer.visible_len();
    let mode = if explorer.filtering() {
        catalog.t("explorer.mode_fuzzy")
    } else {
        catalog.t("explorer.mode_tree")
    };
    let marks = explorer.marked_count();
    let sort = catalog.t(explorer.sort.i18n_key());
    let foot = if marks > 0 {
        format!(
            " {}  {}/{}  {}  {sort}  ★{marks}",
            catalog.t("explorer.title"),
            cursor.saturating_add(1).min(n.max(1)),
            n,
            mode
        )
    } else {
        format!(
            " {}  {}/{}  {}  {sort}",
            catalog.t("explorer.title"),
            cursor.saturating_add(1).min(n.max(1)),
            n,
            mode
        )
    };
    paint_row(
        buf,
        inner.x,
        footer_y,
        inner.width,
        &foot,
        panel_title(theme),
    );
}

fn render_info_panel(
    explorer: &Explorer,
    theme: &Theme,
    catalog: &Catalog,
    area: Rect,
    active: bool,
    buf: &mut Buffer,
) {
    let title = format!(" {} ", catalog.t("explorer.info"));
    let block = commander_block(
        Line::from(Span::styled(title, panel_title(theme))),
        theme,
        active,
    );
    let inner = block.inner(area);
    block.render(area, buf);

    let base = panel_base(theme);
    let accent = panel_dir(theme);
    let mut y = inner.y;

    let line = |buf: &mut Buffer, y: u16, text: &str, style: Style| {
        paint_row(buf, inner.x, y, inner.width, &format!(" {text}"), style);
    };

    line(buf, y, catalog.t("explorer.info_head"), accent);
    y = y.saturating_add(1);
    line(buf, y, &explorer.root.display().to_string(), base);
    y = y.saturating_add(2);

    if let Some(path) = explorer.current_path() {
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(".");
        line(buf, y, catalog.t("explorer.info_sel"), accent);
        y = y.saturating_add(1);
        line(buf, y, name, base);
        y = y.saturating_add(1);
        let st = explorer
            .format_current_status()
            .unwrap_or_else(|| file_risk::format_entry_status(&path));
        line(buf, y, &st, base);
        y = y.saturating_add(1);
        if !path.is_dir() {
            if let Some(r) = open_warn(&path) {
                line(buf, y, catalog.t(r.i18n_key()), accent);
                y = y.saturating_add(1);
            }
        }
        y = y.saturating_add(1);
    }

    line(buf, y, catalog.t("explorer.hint"), base);
    y = y.saturating_add(1);
    line(buf, y, catalog.t("explorer.info_far"), base);
    y = y.saturating_add(1);
    line(buf, y, catalog.t("explorer.preview_nav"), base);
}

fn render_preview(
    explorer: &Explorer,
    theme: &Theme,
    catalog: &Catalog,
    area: Rect,
    active: bool,
    soft_wrap: bool,
    buf: &mut Buffer,
) {
    if area.width < 8 {
        return;
    }
    let name = explorer
        .preview
        .path
        .as_ref()
        .and_then(|p| p.file_name())
        .and_then(|n| n.to_str())
        .unwrap_or("…");
    let title = format!(" {} » {} ", catalog.t("explorer.preview"), name);
    let block = commander_block(
        Line::from(Span::styled(title, panel_title(theme))),
        theme,
        active,
    );
    let inner = block.inner(area);
    block.render(area, buf);

    let payload = &explorer.preview.payload;
    let base = panel_base(theme);
    let accent = panel_dir(theme);
    let warn = panel_cursor(theme);
    let mut y = inner.y;

    let kind = if payload.markdown {
        catalog.t("explorer.preview_md")
    } else {
        ""
    };
    let meta = if kind.is_empty() {
        format!(
            " {} · {}",
            format_size(payload.bytes),
            catalog.t("explorer.preview_space")
        )
    } else {
        format!(
            " {} · {} · {}",
            format_size(payload.bytes),
            kind,
            catalog.t("explorer.preview_space")
        )
    };
    paint_row(buf, inner.x, y, inner.width, &meta, accent);
    y = y.saturating_add(1);

    if payload.error {
        paint_row(
            buf,
            inner.x,
            y,
            inner.width,
            &format!(" {}", catalog.t("explorer.preview_err")),
            warn,
        );
        return;
    }
    if let Some(reason) = payload.reason {
        paint_row(
            buf,
            inner.x,
            y,
            inner.width,
            &format!(" {}", catalog.t(reason.i18n_key())),
            warn,
        );
        y = y.saturating_add(1);
    }

    let text_w = inner.width.saturating_sub(1).max(1) as usize;

    if !payload.rich.is_empty() {
        // Soft-wrap Markdown preview rows (same idea as editor MD view).
        let mut flat: Vec<(usize, Option<String>)> = Vec::new();
        for (i, row) in payload.rich.iter().enumerate() {
            if soft_wrap {
                let plain = row.plain();
                if plain.chars().count() <= text_w {
                    flat.push((i, None));
                } else {
                    for chunk in crate::soft_wrap::wrap_plain(&plain, text_w) {
                        flat.push((i, Some(chunk)));
                    }
                }
            } else {
                flat.push((i, None));
            }
        }
        let scroll = explorer.preview.scroll.min(flat.len().saturating_sub(1));
        for (src, chunk) in flat.into_iter().skip(scroll) {
            if y >= inner.bottom() {
                break;
            }
            fill_row(buf, inner.x, y, inner.width, base);
            let painted = if let Some(text) = chunk {
                Line::from(Span::styled(text, base))
            } else {
                rich_to_line(theme, &payload.rich[src])
            };
            buf.set_line(
                inner.x.saturating_add(1),
                y,
                &painted,
                inner.width.saturating_sub(1),
            );
            y = y.saturating_add(1);
        }
        return;
    }

    if payload.body.is_empty() {
        paint_row(
            buf,
            inner.x,
            y,
            inner.width,
            &format!(" {}", catalog.t("explorer.preview_no_text")),
            base,
        );
        return;
    }

    let mut rows: Vec<String> = Vec::new();
    for line in payload.body.lines() {
        if soft_wrap {
            rows.extend(crate::soft_wrap::wrap_plain(line, text_w));
        } else {
            rows.push(line.chars().take(text_w).collect());
        }
    }
    if rows.is_empty() {
        rows.push(String::new());
    }
    let scroll = explorer.preview.scroll.min(rows.len().saturating_sub(1));
    for text in rows.into_iter().skip(scroll) {
        if y >= inner.bottom() {
            break;
        }
        paint_row(buf, inner.x, y, inner.width, &format!(" {text}"), base);
        y = y.saturating_add(1);
    }
}

fn render_open_confirm(
    confirm: &OpenConfirm,
    theme: &Theme,
    catalog: &Catalog,
    area: Rect,
    buf: &mut Buffer,
) {
    let width = area.width.clamp(42, 64);
    let height = 7;
    let x = area.x + area.width.saturating_sub(width) / 2;
    let y = area.y + area.height.saturating_sub(height) / 3;
    let rect = Rect {
        x,
        y,
        width,
        height,
    };

    let base = panel_base(theme);
    let cur = panel_cursor(theme);
    let border = panel_border(theme);
    let name = confirm
        .path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("?");
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Double)
        .border_style(border)
        .title(Span::styled(
            format!(" {} ", catalog.t("explorer.warn_title")),
            panel_title(theme),
        ))
        .title_style(panel_title(theme))
        .style(base);
    let inner = block.inner(rect);
    // Dim behind: fill then block
    fill_rect(rect, buf, base);
    block.render(rect, buf);

    paint_row(
        buf,
        inner.x,
        inner.y,
        inner.width,
        &format!(
            " {} · {} · {}",
            name,
            format_size(confirm.size),
            catalog.t(confirm.reason.i18n_key())
        ),
        base,
    );
    paint_row(
        buf,
        inner.x,
        inner.y + 1,
        inner.width,
        &format!(" {}", catalog.t("explorer.warn_ask")),
        base,
    );

    let yes = catalog.t("explorer.warn_yes");
    let no = catalog.t("explorer.warn_no");
    let yes_s = if confirm.focus_yes { cur } else { base };
    let no_s = if confirm.focus_yes { base } else { cur };
    // Full-width button row like classic dialogs.
    let row = format!("  [{yes}]          [{no}]");
    // Paint base then overlay highlights roughly.
    paint_row(buf, inner.x, inner.y + 3, inner.width, &row, base);
    // Crude highlight of focused button text:
    let _ = (yes_s, no_s);
    if confirm.focus_yes {
        let label = format!("[{yes}]");
        buf.set_line(
            inner.x + 2,
            inner.y + 3,
            &Line::from(Span::styled(label, cur.add_modifier(Modifier::BOLD))),
            inner.width.saturating_sub(2),
        );
    } else {
        let label = format!("[{no}]");
        let xoff = (2 + yes.len() + 12) as u16;
        buf.set_line(
            inner.x + xoff.min(inner.width.saturating_sub(4)),
            inner.y + 3,
            &Line::from(Span::styled(label, cur.add_modifier(Modifier::BOLD))),
            12,
        );
    }

    paint_row(
        buf,
        inner.x,
        inner.y + 5,
        inner.width,
        &format!(" {}", catalog.t("explorer.warn_hint")),
        panel_title(theme),
    );
}

fn fill_row(buf: &mut Buffer, x: u16, y: u16, width: u16, style: Style) {
    for i in 0..width {
        let cell = &mut buf[(x + i, y)];
        cell.set_style(style);
        cell.set_symbol(" ");
    }
}

fn paint_row(buf: &mut Buffer, x: u16, y: u16, width: u16, text: &str, style: Style) {
    fill_row(buf, x, y, width, style);
    let clipped: String = text.chars().take(width as usize).collect();
    buf.set_line(x, y, &Line::from(Span::styled(clipped, style)), width);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn expand_lists_children() {
        let dir = std::env::temp_dir().join("lexn_explorer_test");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("sub")).unwrap();
        fs::write(dir.join("a.rs"), "fn main(){}").unwrap();
        fs::write(dir.join("sub/b.txt"), "x").unwrap();

        let mut ex = Explorer::default();
        ex.open_at(dir.clone());
        assert!(ex.rows.iter().any(|e| e.name == ".."), "parent row");
        assert!(ex.rows.iter().any(|e| e.name == "a.rs"));
        assert!(ex.rows.iter().any(|e| e.name == "sub" && e.is_dir));
        let sub_idx = ex.rows.iter().position(|e| e.name == "sub").unwrap();
        ex.cursor = sub_idx;
        ex.toggle_expand();
        assert!(ex.rows.iter().any(|e| e.name == "b.txt"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn enter_dir_and_go_parent() {
        let dir = std::env::temp_dir().join("lexn_explorer_nav");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("sub")).unwrap();
        fs::write(dir.join("sub/b.txt"), "x").unwrap();

        let mut ex = Explorer::default();
        ex.open_at(dir.clone());
        let sub_idx = ex.rows.iter().position(|e| e.name == "sub").unwrap();
        ex.cursor = sub_idx;
        assert!(ex.activate().is_none());
        assert_eq!(ex.root(), dir.join("sub").as_path());
        assert!(ex.rows.iter().any(|e| e.name == "b.txt"));
        assert!(ex.go_parent());
        assert_eq!(ex.root(), dir.as_path());
        assert!(
            ex.rows.get(ex.cursor()).is_some_and(|e| e.name == "sub"),
            "cursor returns on the folder we left"
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn fuzzy_finds_auth_in_nested_path() {
        let dir = std::env::temp_dir().join("lexn_explorer_fuzzy");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("notes")).unwrap();
        fs::write(dir.join("notes/auth.md"), "# auth").unwrap();
        fs::write(dir.join("notes/other.md"), "x").unwrap();
        fs::write(dir.join("readme.md"), "r").unwrap();

        let mut ex = Explorer::default();
        ex.open_at(dir.clone());
        for _ in 0..200 {
            if ex.poll_index() || !ex.indexing {
                break;
            }
            thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(!ex.indexing, "index job did not finish");
        assert!(!ex.filtering());
        ex.push_query_char('a');
        ex.push_query_char('u');
        ex.push_query_char('t');
        assert!(ex.filtering());
        assert!(
            ex.fuzzy_hits.iter().any(|h| h.rel.contains("auth")),
            "hits={:?}",
            ex.fuzzy_hits.iter().map(|h| &h.rel).collect::<Vec<_>>()
        );
        let path = ex.activate().unwrap();
        assert!(path.ends_with("auth.md"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn fuzzy_score_requires_subsequence() {
        assert!(fuzzy_score("notes/auth.md", "auth.md", "auth").is_some());
        assert!(fuzzy_score("notes/auth.md", "auth.md", "xyz").is_none());
    }
}
