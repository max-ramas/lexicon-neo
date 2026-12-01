//! Application state and event loop — dispatches via Keymap → Action.

use std::io::{self, Stdout, Write};
use std::panic::{self, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use crossterm::cursor::{Hide, Show};
use crossterm::event::{
    self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEvent, KeyEventKind,
    KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use crossterm::execute;
use crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use lexn_core::{
    BoxPen, Direction, Document, Pocket, TableOp, TableOutcome, char_cells, col_at_cell,
};
use lexn_highlight::{BuiltinTheme, Highlighter, StyleCell, TextEdit, Theme, create_highlighter};
use lexn_i18n::{Catalog, Lang};
use lexn_io::{self as lio};
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;
use ratatui::layout::{Constraint, Direction as Axis, Layout, Rect};
use ratatui::widgets::Clear;

use crate::action::Action;
use crate::clipboard;
use crate::config::{KeymapProfile, UserConfig};
use crate::dialog::{
    Dialog, DialogKind, DialogSubmit, DialogView, THEME_EDIT_SLOTS, ThemeEditTarget, color_name,
    pick_list_item_at, theme_edit_slot_at, theme_palette,
};
use crate::diff_view::{DiffOverlay, DiffView};
use crate::explorer::{Explorer, ExplorerView, detect_project_root};
use crate::format_edit::{self, AlignKind, MarkupKind};
use crate::fs_ops;
use crate::fs_perm;
use crate::gitgutter::GitGutter;
use crate::grep::{GrepOverlay, GrepView};
use crate::gutter::GutterState;
use crate::help::{HelpOverlay, HelpView};
use crate::keymap::{Keymap, ModifierLayer};
use crate::macros::MacroRecorder;
use crate::markup_chord::{self, MarkupContext};
use crate::md_preview::{self, RichLine};
use crate::menu::{
    BufferMenuItem, LotusMenu, MenuBar, MenuChecks, MenuDropdown, MenuEntry, WINDOW_MENU_IDX,
    close_button_range, dropdown_rect, menu_entries, menu_title_hit_ranges,
};
use crate::recovery::Recovery;
use crate::session::Session;
use crate::soft_wrap::{build_visual_rows, line_display, visual_row_index};
use crate::symbols::{SymbolPicker, SymbolView};
use crate::widgets::{EditorView, FKeyBar, StatusBar};
use crate::wiki_panel::{WikiPanel, WikiPanelView};

/// Screen cells taken by chars `from..to` of a line.
fn cells_between(doc: &Document, line: usize, from: usize, to: usize) -> usize {
    line_display(doc, line)
        .chars()
        .skip(from)
        .take(to.saturating_sub(from))
        .map(char_cells)
        .sum()
}

/// Event-loop control (not a keymap action).
pub enum LoopControl {
    Continue,
    Quit,
    /// Leave alternate screen, run `$SHELL`, then resume the TUI.
    SuspendShell,
}

pub struct App {
    pub docs: Vec<Document>,
    pub active: usize,
    pub pocket: Pocket,
    pub theme: Theme,
    pub theme_id: String,
    pub catalog: Catalog,
    pub scroll_y: usize,
    /// Horizontal pan when soft-wrap is off (scrolloff-aware).
    pub scroll_x: usize,
    pub highlighter: Box<dyn Highlighter>,
    pub gutter: GutterState,
    pub git: GitGutter,
    pub status_message: String,
    pub keymap: Keymap,
    pub user_config: UserConfig,
    pub menu: LotusMenu,
    pub explorer: Explorer,
    pub dialog: Dialog,
    pub grep: GrepOverlay,
    pub wiki: WikiPanel,
    symbols: SymbolPicker,
    /// After Save-as from quit-confirm, exit if save succeeded.
    pub quit_after_save: bool,
    /// Close the active document once the save in progress has written it.
    close_after_save: bool,
    /// F-bar layer from held modifiers / Ctrl+K wait.
    pub hint_layer: ModifierLayer,
    pub ctrlk_pending: bool,
    /// Classic F3/Shift+F3: plain arrows extend selection until F4 / clear.
    select_armed: bool,
    /// Editor shows rendered Markdown (not source). Read-only until toggled off.
    pub md_render_view: bool,
    /// Cached rich lines for the active doc while `md_render_view` is on.
    md_rich_cache: Vec<RichLine>,
    /// Dual-panel explorer left-width fraction (0.2‥0.8); mouse-draggable.
    pub explorer_split: f32,
    /// Editor paints a hex+ASCII dump instead of source text.
    pub hex_mode: bool,
    /// Bytes backing the hex view (file on disk, or buffer UTF-8 fallback).
    pub hex_bytes: Vec<u8>,
    pub diff: DiffOverlay,
    pub macros: MacroRecorder,
    pub help: HelpOverlay,
    pub layout_menu: Rect,
    pub layout_editor: Rect,
    pub layout_status: Rect,
    pub layout_fkeys: Rect,
    /// Left-button held over the editor: extend selection on drag.
    mouse_selecting: bool,
    /// Left-button held near the explorer divider: drag-resize split.
    dragging_split: bool,
    /// Last left-click (time, row, col) — approximate double-click detection.
    last_mouse_click: Option<(Instant, u16, u16)>,
    /// When true, draw keeps the cursor inside the viewport (keyboard / click).
    /// Mouse-wheel clears this so the view can scroll past the caret.
    viewport_follow_cursor: bool,
    /// Last editor text area size (for wheel max-scroll without a full redraw).
    last_view_h: usize,
    last_text_w: usize,
    session_path: PathBuf,
    /// Question waiting for an answer in the open pick list.
    pending: Option<Pending>,
    /// A mouse answer finished the quit flow.
    quit_requested: bool,
    recovery: Recovery,
    last_recovery: Instant,
}

#[path = "app_files.rs"]
mod files;
use files::{FmOp, Pending};

impl App {
    pub fn new(docs: Vec<Document>, lang: Lang, theme_id: &str) -> Self {
        let theme = Theme::load_builtin(theme_id)
            .unwrap_or_else(|_| Theme::builtin(BuiltinTheme::LexiconBlue));
        let theme_id = theme.name.clone();
        let active_lang = docs.first().map(|d| d.language.clone()).unwrap_or_default();
        let syntax = docs.first().map(|d| d.syntax_enabled).unwrap_or(false);
        let mut highlighter = create_highlighter(&active_lang, syntax);
        if let Some(doc) = docs.first() {
            highlighter.set_text(&doc.rope.to_string());
        }
        let user_config = UserConfig::load();
        let keymap = Keymap::for_profile(user_config.keymap);
        let mut app = Self {
            docs: if docs.is_empty() {
                vec![Document::new()]
            } else {
                docs
            },
            active: 0,
            pocket: Pocket::new(),
            theme,
            theme_id,
            catalog: Catalog::new(lang),
            scroll_y: 0,
            scroll_x: 0,
            highlighter,
            gutter: GutterState {
                git_markers: true,
                ..GutterState::default()
            },
            git: GitGutter::default(),
            status_message: String::new(),
            keymap,
            user_config,
            menu: LotusMenu::default(),
            explorer: Explorer::default(),
            dialog: Dialog::default(),
            grep: GrepOverlay::default(),
            wiki: WikiPanel::default(),
            symbols: SymbolPicker::default(),
            quit_after_save: false,
            close_after_save: false,
            hint_layer: ModifierLayer::None,
            ctrlk_pending: false,
            select_armed: false,
            md_render_view: false,
            md_rich_cache: Vec::new(),
            explorer_split: 0.5,
            hex_mode: false,
            hex_bytes: Vec::new(),
            diff: DiffOverlay::default(),
            macros: MacroRecorder::default(),
            help: HelpOverlay::default(),
            layout_menu: Rect::default(),
            layout_editor: Rect::default(),
            layout_status: Rect::default(),
            layout_fkeys: Rect::default(),
            mouse_selecting: false,
            dragging_split: false,
            last_mouse_click: None,
            viewport_follow_cursor: true,
            last_view_h: 24,
            last_text_w: 80,
            session_path: PathBuf::new(),
            pending: None,
            quit_requested: false,
            recovery: Recovery::new(Session::config_dir().join("recovery")),
            last_recovery: Instant::now(),
        };
        app.session_path = Session::resolve_path(Some(&app.project_root()));
        app
    }

    fn doc_is_markdown(&self) -> bool {
        let doc = self.doc();
        if doc.language == "markdown" {
            return true;
        }
        doc.path
            .as_ref()
            .is_some_and(|p| md_preview::is_markdown_path(p))
    }

    fn refresh_md_rich_cache(&mut self) {
        if self.md_render_view && self.doc_is_markdown() {
            let src = self.doc().rope.to_string();
            // One cell of left margin; before the first frame the width is unknown.
            let width = match self.layout_editor.width {
                0 => md_preview::DEFAULT_WIDTH,
                w => usize::from(w) - 1,
            };
            self.md_rich_cache = md_preview::render_markdown_at(&src, 8_000, width);
        } else {
            self.md_rich_cache.clear();
        }
    }

    fn open_lang_picker(&mut self) {
        let current = self.catalog.lang();
        let items: Vec<(String, String)> = Lang::ALL
            .iter()
            .map(|l| {
                (
                    l.code().to_string(),
                    self.catalog.t(l.label_key()).to_string(),
                )
            })
            .collect();
        let selected = Lang::ALL.iter().position(|l| *l == current).unwrap_or(0);
        self.dialog
            .open_pick_list("dialog.pick_lang", "lang", items, selected);
        self.status_message = self.catalog.t("dialog.pick_lang").into();
    }

    fn open_theme_picker(&mut self) {
        let mut items: Vec<(String, String)> = BuiltinTheme::all()
            .iter()
            .map(|t| (t.id().to_string(), t.id().to_string()))
            .collect();
        for (name, path) in Session::list_user_themes() {
            items.push((path.display().to_string(), format!("{name} (user)")));
        }
        let selected = items
            .iter()
            .position(|(value, _)| value == &self.theme_id)
            .unwrap_or(0);
        self.dialog
            .open_pick_list("dialog.pick_theme", "theme", items, selected);
        self.status_message = self.catalog.t("dialog.pick_theme").into();
    }

    fn open_keymap_picker(&mut self) {
        let items: Vec<(String, String)> = [KeymapProfile::Modern, KeymapProfile::Classic]
            .into_iter()
            .map(|p| {
                (
                    p.as_str().to_string(),
                    self.catalog.t(p.label_key()).to_string(),
                )
            })
            .collect();
        let selected = match self.user_config.keymap {
            KeymapProfile::Modern => 0,
            KeymapProfile::Classic => 1,
        };
        self.dialog
            .open_pick_list("dialog.pick_keymap", "keymap", items, selected);
        self.status_message = self.catalog.t("dialog.pick_keymap").into();
    }

    fn apply_keymap_profile(&mut self, profile: KeymapProfile) {
        self.user_config.keymap = profile;
        self.keymap = Keymap::for_profile(profile);
        self.select_armed = false;
        let _ = self.user_config.save();
        self.status_message = format!(
            "{}: {}",
            self.catalog.t("status.keymap"),
            self.catalog.t(profile.label_key())
        );
    }

    /// Dismiss overlays / FM so the editor fills the canvas (Alt+F9).
    fn maximize_window(&mut self) {
        self.help.close();
        self.dialog.close();
        self.wiki.close();
        self.grep.close();
        self.diff.close();
        self.menu.close();
        self.symbols.close();
        if self.explorer.open {
            self.explorer.close();
        }
        self.status_message = self.catalog.t("status.maximized").into();
    }

    fn wrap_width(&self) -> usize {
        self.user_config.wrap_width.max(8)
    }

    fn markup_context(&self) -> MarkupContext {
        let (_, col) = self.doc().cursor_line_char_col();
        MarkupContext {
            md_buf: self.doc_is_markdown(),
            md_view: self.md_render_view,
            has_sel: self.doc().primary_linear_range().is_some(),
            at_bol: col == 0,
        }
    }

    fn apply_markup(&mut self, kind: MarkupKind) {
        let prefer_md = self.doc_is_markdown() || self.md_render_view;
        if format_edit::apply_markup(self.doc_mut(), kind, prefer_md) {
            self.status_message = self.catalog.t("status.markup").into();
        } else {
            self.status_message = self.catalog.t("status.no_sel").into();
        }
    }

    fn apply_align(&mut self, kind: AlignKind) {
        let w = self.wrap_width();
        format_edit::apply_align(self.doc_mut(), kind, w);
        let key = match kind {
            AlignKind::Left => "status.align_left",
            AlignKind::Center => "status.centered",
            AlignKind::Right => "status.align_right",
            AlignKind::Justify => "status.align_justify",
            AlignKind::Reflow => "status.paragraph",
        };
        self.status_message = format!("{} ({w})", self.catalog.t(key));
    }

    /// Apply a theme picked either as a built-in id or a JSON file path.
    fn apply_theme_selection(&mut self, value: &str) {
        let as_path = PathBuf::from(value);
        if value.starts_with('/') || value.starts_with('.') || as_path.is_file() {
            match Theme::load_file(&as_path) {
                Ok(theme) => {
                    self.theme_id = theme.name.clone();
                    self.theme = theme;
                    self.status_message = format!("theme: {}", self.theme_id);
                }
                Err(e) => {
                    self.status_message = format!("theme load error: {e}");
                }
            }
        } else {
            self.apply_theme_id(value);
        }
    }

    fn apply_theme_id(&mut self, id: &str) {
        if let Ok(theme) = Theme::load_builtin(id) {
            self.theme_id = theme.name.clone();
            self.theme = theme;
            self.status_message = format!("theme: {}", self.theme_id);
            return;
        }
        // Fall back to a saved user theme matching this name (session restore
        // round-trips the theme *name*, not its on-disk path).
        if let Some((_, path)) = Session::list_user_themes()
            .into_iter()
            .find(|(n, _)| n == id)
        {
            if let Ok(theme) = Theme::load_file(&path) {
                self.theme_id = theme.name.clone();
                self.theme = theme;
                self.status_message = format!("theme: {}", self.theme_id);
                return;
            }
        }
        self.status_message = format!("unknown theme: {id}");
    }

    /// Cycle the color of the currently edited theme slot through the fixed
    /// 16-color palette (live-applied so the editor repaints immediately).
    fn cycle_theme_slot(&mut self, slot: usize, dir: i32) {
        let Some((_, target)) = THEME_EDIT_SLOTS.get(slot) else {
            return;
        };
        let palette = theme_palette();
        let current = match target {
            ThemeEditTarget::Background => self.theme.background,
            ThemeEditTarget::Foreground => self.theme.foreground,
            ThemeEditTarget::Token(tok) => self
                .theme
                .styles
                .get(tok)
                .and_then(|c| c.fg.or(c.bg))
                .unwrap_or(self.theme.foreground),
        };
        let idx = palette.iter().position(|c| *c == current).unwrap_or(0) as i32;
        let n = palette.len() as i32;
        let new_idx = (idx + dir).rem_euclid(n) as usize;
        let new_color = palette[new_idx];
        match target {
            ThemeEditTarget::Background => self.theme.background = new_color,
            ThemeEditTarget::Foreground => self.theme.foreground = new_color,
            ThemeEditTarget::Token(tok) => {
                let cell = self
                    .theme
                    .styles
                    .entry(*tok)
                    .or_insert_with(|| StyleCell::fg(new_color));
                cell.fg = Some(new_color);
            }
        }
        self.status_message = format!(
            "{}: {}",
            self.catalog.t("theme_edit.title"),
            color_name(new_color)
        );
    }

    fn toggle_md_render(&mut self) {
        if !self.doc_is_markdown() {
            self.status_message = self.catalog.t("status.md_only").into();
            self.md_render_view = false;
            self.doc_mut().view_md_render = false;
            self.md_rich_cache.clear();
            return;
        }
        self.md_render_view = !self.md_render_view;
        if self.md_render_view {
            self.hex_mode = false;
            self.hex_bytes.clear();
            self.doc_mut().view_hex = false;
            self.doc_mut().view_md_render = true;
            self.scroll_y = 0;
            self.refresh_md_rich_cache();
            self.status_message = self.catalog.t("status.md_view").into();
        } else {
            self.doc_mut().view_md_render = false;
            self.md_rich_cache.clear();
            self.status_message = self.catalog.t("status.md_source").into();
        }
        self.save_session();
    }

    /// Push active chrome view flags onto the current document (before tab switch).
    fn stash_view_to_doc(&mut self) {
        let md = self.md_render_view;
        let hex = self.hex_mode;
        let scroll = self.scroll_y;
        let doc = self.doc_mut();
        doc.view_md_render = md;
        doc.view_hex = hex;
        doc.view_scroll_y = scroll;
    }

    /// Pull view flags from the active document into App chrome (+ caches).
    fn sync_view_from_doc(&mut self) {
        let want_md = self.doc().view_md_render && self.doc_is_markdown();
        let want_hex = self.doc().view_hex && !want_md;
        self.scroll_y = self.doc().view_scroll_y;
        self.md_render_view = want_md;
        self.hex_mode = want_hex;
        if want_hex {
            self.reload_hex_bytes();
        } else {
            self.hex_bytes.clear();
        }
        if want_md {
            self.refresh_md_rich_cache();
        } else {
            self.md_rich_cache.clear();
        }
    }

    fn reload_hex_bytes(&mut self) {
        let bytes = match self.doc().path.as_ref() {
            Some(path) if path.is_file() => {
                std::fs::read(path).unwrap_or_else(|_| self.doc().rope.to_string().into_bytes())
            }
            _ => self.doc().rope.to_string().into_bytes(),
        };
        self.hex_bytes = bytes;
    }

    fn switch_window(&mut self, next: bool) {
        if self.docs.len() <= 1 {
            return;
        }
        let idx = if next {
            (self.active + 1) % self.docs.len()
        } else if self.active == 0 {
            self.docs.len() - 1
        } else {
            self.active - 1
        };
        self.activate_window(idx);
    }

    fn activate_window(&mut self, idx: usize) {
        if idx >= self.docs.len() || idx == self.active {
            return;
        }
        self.stash_view_to_doc();
        self.active = idx;
        self.rebind_highlighter();
        if let Some(p) = self.doc().path.clone() {
            self.git.refresh(&p);
        }
        self.refresh_git_gutter();
        self.sync_view_from_doc();
        self.status_message = format!(
            "{} {}/{}",
            self.catalog.t("status.window"),
            self.active + 1,
            self.docs.len()
        );
    }

    /// File name of buffer `index`, or the untitled mark.
    fn doc_title(&self, index: usize) -> String {
        self.docs[index]
            .path
            .as_ref()
            .and_then(|p| p.file_name())
            .and_then(|n| n.to_str())
            .map(str::to_string)
            .unwrap_or_else(|| "[new]".into())
    }

    fn buffer_menu_items(&self) -> Vec<BufferMenuItem> {
        self.docs
            .iter()
            .enumerate()
            .map(|(i, doc)| BufferMenuItem {
                doc_idx: i,
                title: self.doc_title(i),
                active: i == self.active,
                dirty: doc.dirty,
            })
            .collect()
    }

    fn current_menu_entries(&self) -> Vec<MenuEntry> {
        menu_entries(self.menu.menu_idx, &self.buffer_menu_items())
    }

    /// Drain background jobs (explorer fuzzy index, wiki scan) without blocking UI.
    fn poll_background(&mut self) {
        self.tick_recovery();
        if self.explorer.poll_index() {
            self.status_message = self.catalog.t("status.index_ready").into();
        }
        if self.wiki.poll_rebuild() {
            self.status_message = self.catalog.t("status.wiki_ready").into();
        }
    }

    fn any_dirty(&self) -> bool {
        self.docs.iter().any(|d| d.dirty)
    }

    /// Quit path: confirm if dirty, else exit.
    fn request_quit(&mut self) -> LoopControl {
        if self.any_dirty() {
            self.abort_after_save();
            self.menu.close();
            self.help.close();
            self.explorer.close();
            self.grep.close();
            self.dialog.open_kind(DialogKind::QuitConfirm);
            self.status_message = self.catalog.t("dialog.quit_title").into();
            LoopControl::Continue
        } else {
            self.finish_quit()
        }
    }

    fn project_root(&self) -> PathBuf {
        let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        project_root_for(self.doc().path.as_deref(), &cwd)
    }

    /// Working directory for Ctrl+O subshell: FM panel root, else parent of the active file.
    fn shell_cwd(&self) -> PathBuf {
        if self.explorer.open {
            return self.explorer.root().to_path_buf();
        }
        if let Some(parent) = self.doc().path.as_ref().and_then(|p| p.parent()) {
            if !parent.as_os_str().is_empty() {
                return parent.to_path_buf();
            }
        }
        std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
    }

    /// After returning from `$SHELL`: refresh FM + pick up external buffer edits.
    fn after_shell_resume(&mut self) {
        self.explorer.soft_reload();
        self.sync_buffers_from_disk();
    }

    /// Quietly reload clean buffers that changed on disk; warn when dirty ones diverge.
    fn sync_buffers_from_disk(&mut self) {
        let mut reloaded = 0usize;
        let mut conflicts: Vec<String> = Vec::new();
        for i in 0..self.docs.len() {
            let Some(path) = self.docs[i].path.clone() else {
                continue;
            };
            if !lio::changed_on_disk(&self.docs[i], &path) {
                continue;
            }
            if self.docs[i].dirty {
                conflicts.push(path.display().to_string());
                continue;
            }
            if self.reload_buffer(i, None).is_ok() {
                reloaded += 1;
            }
        }
        if reloaded > 0 {
            self.rebind_highlighter();
            if let Some(p) = self.doc().path.clone() {
                self.git.refresh(&p);
                self.refresh_git_gutter();
            }
            if self.md_render_view {
                self.refresh_md_rich_cache();
            }
        }
        if !conflicts.is_empty() {
            self.status_message = format!(
                "{} {}",
                self.catalog.t("status.disk_changed"),
                conflicts.join(", ")
            );
        } else if reloaded > 0 {
            self.status_message = format!("{} ({reloaded})", self.catalog.t("status.reloaded"));
        } else {
            self.status_message = self.catalog.t("status.shell_return").into();
        }
    }

    fn sync_highlighter(&mut self) {
        let enabled = self.doc().syntax_enabled;
        if !enabled {
            return;
        }
        let lang = self.doc().language.clone();
        let mismatch = self.highlighter.language() != lang;
        if mismatch {
            self.highlighter = create_highlighter(&lang, true);
        }
        let pending = self.doc_mut().take_pending_edit();
        if !mismatch {
            if let Some(edit) = pending {
                self.highlighter.on_edit(TextEdit {
                    start_byte: edit.start_byte,
                    old_end_byte: edit.old_end_byte,
                    new_end_byte: edit.new_end_byte,
                    new_text: &edit.new_text,
                });
                return;
            }
        }
        let text = self.doc().rope.to_string();
        self.highlighter.set_text(&text);
    }

    fn rebind_highlighter(&mut self) {
        let lang = self.doc().language.clone();
        let enabled = self.doc().syntax_enabled;
        let text = self.doc().rope.to_string();
        self.highlighter = create_highlighter(&lang, enabled);
        if enabled {
            self.highlighter.set_text(&text);
        }
    }

    pub fn doc(&self) -> &Document {
        &self.docs[self.active]
    }

    pub fn doc_mut(&mut self) -> &mut Document {
        &mut self.docs[self.active]
    }

    pub fn cycle_theme(&mut self) {
        // Kept for scripts/tests; UI uses the pick-list.
        let all = BuiltinTheme::all();
        let idx = all
            .iter()
            .position(|b| b.id() == self.theme_id)
            .map(|i| (i + 1) % all.len())
            .unwrap_or(0);
        self.apply_theme_id(all[idx].id());
    }

    /// Max `scroll_y` so the last rows stay reachable (independent of caret).
    fn max_scroll_y(&self, view_h: usize, text_w: usize) -> usize {
        let view_h = view_h.max(1);
        if self.md_render_view && !self.md_rich_cache.is_empty() {
            return self.md_rich_cache.len().saturating_sub(view_h);
        }
        if self.hex_mode {
            let rows = self.hex_bytes.len().div_ceil(16).max(1);
            return rows.saturating_sub(view_h);
        }
        let rows = build_visual_rows(self.doc(), text_w.max(1), self.user_config.soft_wrap);
        rows.len().saturating_sub(view_h)
    }

    fn clamp_scroll_max(&mut self, view_h: usize, text_w: usize) {
        let max = self.max_scroll_y(view_h, text_w);
        if self.scroll_y > max {
            self.scroll_y = max;
        }
    }

    fn ensure_cursor_visible(&mut self, view_h: usize, text_w: usize) {
        if self.md_render_view && !self.md_rich_cache.is_empty() {
            self.clamp_scroll_max(view_h, text_w);
            return;
        }
        if self.hex_mode {
            self.clamp_scroll_max(view_h, text_w);
            return;
        }
        let soft = self.user_config.soft_wrap;
        let tw = text_w.max(1);
        let (line, col) = self.doc().cursor_line_char_col();
        let rows = build_visual_rows(self.doc(), tw, soft);
        let vrow = visual_row_index(&rows, line, col);
        if vrow < self.scroll_y {
            self.scroll_y = vrow;
        } else if vrow >= self.scroll_y + view_h {
            self.scroll_y = vrow + 1 - view_h;
        }
        // Horizontal follow for rows that pan (scrolloff = 2).
        if rows.get(vrow).is_some_and(|r| r.pan) {
            const OFF: usize = 2;
            let width = tw.max(OFF * 2 + 1);
            let cell = cells_between(self.doc(), line, 0, col);
            if cell < self.scroll_x + OFF {
                self.scroll_x = cell.saturating_sub(OFF);
            } else if cell + OFF >= self.scroll_x + width {
                self.scroll_x = cell + OFF + 1 - width;
            }
        } else {
            self.scroll_x = 0;
        }
    }

    pub fn handle_key(&mut self, key: KeyEvent) -> LoopControl {
        // Keyboard navigation resumes caret-follow (wheel had unlocked free scroll).
        self.viewport_follow_cursor = true;
        // Update F-bar layer from modifiers (FAR-style live strip).
        if self.ctrlk_pending {
            self.hint_layer = ModifierLayer::CtrlK;
        } else {
            self.hint_layer = ModifierLayer::from_modifiers(key.modifiers);
        }

        // Modal priority: help → dialog → wiki → grep → diff → Lotus menu → explorer → editor.
        // Menu sits above FM so F9 from the file manager can open the Lotus bar.
        if self.help.open {
            return self.handle_help_key(key);
        }
        if self.dialog.open {
            return self.handle_dialog_key(key);
        }
        if self.symbols.open {
            return self.handle_symbol_key(key);
        }
        if self.wiki.open {
            return self.handle_wiki_key(key);
        }
        if self.grep.open {
            return self.handle_grep_key(key);
        }
        if self.diff.open {
            return self.handle_diff_key(key);
        }
        if self.menu.open {
            return self.handle_menu_key(key);
        }
        if self.explorer.open {
            return self.handle_explorer_key(key);
        }

        let pending = self.ctrlk_pending;
        // Word/Notion chords + Ctrl+I/Tab nuance before the static keymap.
        let action = if pending {
            None
        } else {
            markup_chord::resolve_markup_chord(key, self.markup_context())
        }
        .or_else(|| self.keymap.resolve(key, pending));
        if pending {
            self.ctrlk_pending = false;
            if self.hint_layer == ModifierLayer::CtrlK {
                self.hint_layer = ModifierLayer::from_modifiers(key.modifiers);
            }
        }

        match action.map(|a| self.box_pen_action(a)) {
            Some(a) => self.run_editor_action(a),
            None => LoopControl::Continue,
        }
    }

    /// Run an action on the buffer: view switching, macros, highlighting.
    fn run_editor_action(&mut self, a: Action) -> LoopControl {
        let drawing =
            matches!(a, Action::DrawBox(..) | Action::EraseBox(_)) && self.doc().box_draw_mode;
        let structural = a.is_editing()
            || matches!(
                a,
                Action::Undo
                    | Action::Redo
                    | Action::PocketCut
                    | Action::PocketPaste
                    | Action::PocketPasteLinear
                    | Action::PocketPasteRect
                    | Action::ShiftBlockLeft
                    | Action::ShiftBlockRight
                    | Action::InsertBoxH
                    | Action::InsertBoxV
            )
            || a.is_table_edit()
            || drawing;
        let format_edit = a.is_format_edit();
        // Typing / pocket / undo leave rendered MD view → source.
        // Format/markup keep the preview and refresh the rich cache below.
        if self.md_render_view && structural {
            self.md_render_view = false;
            self.md_rich_cache.clear();
            self.doc_mut().view_md_render = false;
        }
        // Closing asks questions, so it is not something to replay.
        if self.macros.recording && a != Action::CloseDocument {
            self.macros.push(&a);
        }
        let ctrl = self.dispatch(a);
        if structural || format_edit {
            self.sync_highlighter();
        }
        if self.md_render_view {
            self.refresh_md_rich_cache();
        }
        ctrl
    }

    fn handle_symbol_key(&mut self, key: KeyEvent) -> LoopControl {
        match key.code {
            KeyCode::Esc => self.symbols.close(),
            KeyCode::Up => self.symbols.move_by(-1),
            KeyCode::Down => self.symbols.move_by(1),
            KeyCode::PageUp => self.symbols.move_by(-10),
            KeyCode::PageDown => self.symbols.move_by(10),
            KeyCode::Enter => return self.insert_symbol(),
            KeyCode::Backspace => self.symbols.erase(),
            KeyCode::Char(c)
                if !key
                    .modifiers
                    .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) =>
            {
                self.symbols.type_char(c);
            }
            _ => {}
        }
        LoopControl::Continue
    }

    fn insert_symbol(&mut self) -> LoopControl {
        let Some(symbol) = self.symbols.selected() else {
            return LoopControl::Continue;
        };
        self.symbols.close();
        self.run_editor_action(Action::InsertText(symbol.glyph.to_string()))
    }

    /// In box-drawing mode Tab picks the pen, and with the pen down the plain
    /// arrows draw or erase.
    fn box_pen_action(&self, action: Action) -> Action {
        let doc = self.doc();
        if !doc.box_draw_mode {
            return action;
        }
        let direction = match action {
            Action::InsertTab => return Action::CycleBoxPen,
            Action::MoveUp => Direction::Up,
            Action::MoveRight => Direction::Right,
            Action::MoveDown => Direction::Down,
            Action::MoveLeft => Direction::Left,
            _ => return action,
        };
        match doc.box_pen {
            _ if self.md_render_view || self.select_armed => action,
            BoxPen::Up => action,
            BoxPen::Single => Action::DrawBox(direction, false),
            BoxPen::Double => Action::DrawBox(direction, true),
            BoxPen::Eraser => Action::EraseBox(direction),
        }
    }

    fn handle_help_key(&mut self, key: KeyEvent) -> LoopControl {
        match key.code {
            KeyCode::Esc | KeyCode::Enter | KeyCode::F(1) | KeyCode::Char('q') => {
                self.help.close();
            }
            KeyCode::Up | KeyCode::PageUp => self.help.scroll_by(-1),
            KeyCode::Down | KeyCode::PageDown => self.help.scroll_by(1),
            KeyCode::Home => self.help.scroll = 0,
            KeyCode::End => {
                self.help.scroll = crate::help::HELP_ROWS.len().saturating_sub(1);
            }
            _ => {}
        }
        LoopControl::Continue
    }

    fn handle_dialog_key(&mut self, key: KeyEvent) -> LoopControl {
        if let Some(submit) = self.dialog.handle_key(key) {
            return self.apply_dialog_submit(submit);
        }
        // Esc cancelled a question: nothing waits for it any more.
        if !self.dialog.open {
            self.pending = None;
            self.abort_after_save();
        }
        LoopControl::Continue
    }

    /// Mouse on an open dialog (PickList / ThemeEdit / dismissible cards).
    fn handle_dialog_click(&mut self, col: u16, row: u16) {
        let area = self.layout_editor;
        match self.dialog.kind {
            Some(DialogKind::PickList) => {
                if let Some(idx) = pick_list_item_at(area, &self.dialog, col, row) {
                    if let Some(submit) = self.dialog.pick_click(idx) {
                        if matches!(self.apply_dialog_submit(submit), LoopControl::Quit) {
                            self.quit_requested = true;
                        }
                    }
                } else {
                    // Click outside the list frame → cancel (Esc).
                    self.cancel_dialog();
                }
            }
            Some(DialogKind::ThemeEdit) => {
                if let Some(idx) = theme_edit_slot_at(area, &self.dialog, col, row) {
                    self.dialog.theme_slot = idx;
                }
            }
            Some(DialogKind::About) => {
                self.dialog.close();
            }
            _ => {}
        }
    }

    /// Dismiss a dialog without an answer: nothing pending, no quit in progress.
    fn cancel_dialog(&mut self) {
        self.dialog.close();
        self.pending = None;
        self.abort_after_save();
    }

    /// Forget that quitting or closing was waiting for a save.
    fn abort_after_save(&mut self) {
        self.quit_after_save = false;
        self.close_after_save = false;
    }

    fn handle_wiki_key(&mut self, key: KeyEvent) -> LoopControl {
        use crossterm::event::KeyModifiers;
        match key.code {
            KeyCode::Esc => self.wiki.close(),
            KeyCode::Tab => self.wiki.toggle_tab(),
            KeyCode::Up => self.wiki.move_up(),
            KeyCode::Down => self.wiki.move_down(),
            KeyCode::Enter => {
                if let Some(hit) = self.wiki.current_hit().cloned() {
                    self.open_path(hit.path.clone());
                    let line = hit.line.saturating_sub(1);
                    self.doc_mut().set_line_char_col(line, 0);
                    self.scroll_y = line.saturating_sub(3);
                    self.wiki.close();
                }
            }
            KeyCode::Char('b') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.wiki.close();
            }
            _ => {}
        }
        LoopControl::Continue
    }

    fn handle_grep_key(&mut self, key: KeyEvent) -> LoopControl {
        use crossterm::event::KeyModifiers;
        match key.code {
            KeyCode::Esc => {
                self.grep.close();
            }
            KeyCode::Tab => {
                self.grep.toggle_replace_mode();
            }
            KeyCode::F(8) => self.run_grep_replace_all(),
            KeyCode::Enter if key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.run_grep_replace_all();
            }
            KeyCode::Up => self.grep.move_up(),
            KeyCode::Down => self.grep.move_down(),
            KeyCode::Enter => {
                if let Some(hit) = self.grep.current().cloned() {
                    self.open_path(hit.path.clone());
                    // Jump to line (1-based → 0-based).
                    let line = hit.line.saturating_sub(1);
                    self.doc_mut().set_line_char_col(line, 0);
                    self.scroll_y = line.saturating_sub(3);
                    self.grep.close();
                    self.status_message = format!("{}:{}", hit.path.display(), hit.line);
                }
            }
            KeyCode::Backspace => {
                let _ = self.grep.backspace();
            }
            KeyCode::Char(c)
                if key.modifiers.is_empty() || key.modifiers == KeyModifiers::SHIFT =>
            {
                self.grep.push_char(c);
            }
            _ => {}
        }
        LoopControl::Continue
    }

    fn handle_diff_key(&mut self, key: KeyEvent) -> LoopControl {
        match key.code {
            KeyCode::Esc => self.diff.close(),
            KeyCode::Up => self.diff.scroll_by(-1),
            KeyCode::Down => self.diff.scroll_by(1),
            KeyCode::PageUp => self.diff.scroll_by(-20),
            KeyCode::PageDown => self.diff.scroll_by(20),
            _ => {}
        }
        LoopControl::Continue
    }

    fn open_diff(&mut self) {
        self.menu.close();
        let Some(path) = self.doc().path.clone() else {
            self.status_message = self.catalog.t("status.diff_no_path").into();
            return;
        };
        let buffer = self.doc().rope.to_string();
        self.diff.open_git_vs_buffer(&path, &buffer);
        self.status_message = self.catalog.t("status.diff_opened").into();
    }

    fn toggle_hex(&mut self) {
        self.menu.close();
        if self.hex_mode {
            self.hex_mode = false;
            self.hex_bytes.clear();
            self.doc_mut().view_hex = false;
            self.status_message = self.catalog.t("status.hex_off").into();
            self.save_session();
            return;
        }
        self.reload_hex_bytes();
        self.hex_mode = true;
        self.md_render_view = false;
        self.md_rich_cache.clear();
        self.doc_mut().view_hex = true;
        self.doc_mut().view_md_render = false;
        self.scroll_y = 0;
        self.status_message = self.catalog.t("status.hex_on").into();
        self.save_session();
    }

    fn apply_dialog_submit(&mut self, submit: DialogSubmit) -> LoopControl {
        match submit.kind {
            DialogKind::Find => {
                let q = submit.input;
                if q.is_empty() {
                    self.status_message = self.catalog.t("dialog.empty").into();
                    return LoopControl::Continue;
                }
                let from = self
                    .dialog
                    .last_find_from
                    .max(self.doc().cursor.byte.saturating_add(1));
                // First Enter after open starts from cursor.
                let start = if self.dialog.last_find_from == 0 {
                    self.doc().cursor.byte
                } else {
                    from
                };
                if let Some(pos) = self.doc().find_next_ci(&q, start) {
                    self.doc_mut().cursor.byte = pos;
                    self.doc_mut().clear_selection();
                    self.dialog.last_find_from = pos;
                    let (line, _) = self.doc().cursor_line_col();
                    self.scroll_y = line.saturating_sub(3);
                    self.status_message = format!("{} @ {pos}", self.catalog.t("dialog.found"));
                } else {
                    self.status_message = self.catalog.t("dialog.not_found").into();
                }
                LoopControl::Continue
            }
            DialogKind::Replace => {
                let q = submit.input;
                if q.is_empty() {
                    self.status_message = self.catalog.t("dialog.empty").into();
                    return LoopControl::Continue;
                }
                let n = self.doc_mut().replace_all(&q, &submit.replace_with);
                self.sync_highlighter();
                self.status_message = format!("{}: {n}", self.catalog.t("dialog.replaced"));
                LoopControl::Continue
            }
            DialogKind::SaveAs => {
                let path = PathBuf::from(submit.input.trim());
                if path.as_os_str().is_empty() {
                    self.abort_after_save();
                    self.status_message = self.catalog.t("dialog.empty").into();
                    return LoopControl::Continue;
                }
                if lio::detect_kind(&path) == lio::FileKind::Lex {
                    self.ask_save_encoding(path, false);
                    return LoopControl::Continue;
                }
                self.save_and_continue(path, false)
            }
            DialogKind::Chmod => {
                let path = PathBuf::from(submit.replace_with.trim());
                let Some(mode) = fs_perm::parse_octal_mode(&submit.input) else {
                    self.status_message = self.catalog.t("dialog.chmod_bad").into();
                    return LoopControl::Continue;
                };
                match fs_perm::set_mode(&path, mode) {
                    Ok(m) => {
                        self.status_message = format!(
                            "{} {} ({})",
                            self.catalog.t("status.chmod_ok"),
                            fs_perm::mode_octal(m),
                            path.display()
                        );
                        if self.explorer.open {
                            self.explorer.refresh_entry_flags_at_cursor();
                        }
                    }
                    Err(e) => {
                        self.status_message = fs_perm::describe_io(&self.catalog, &e, Some(&path));
                    }
                }
                LoopControl::Continue
            }
            DialogKind::FmCopy => {
                self.apply_fm_transfer(FmOp::Copy, &submit.input);
                LoopControl::Continue
            }
            DialogKind::FmRename => {
                self.apply_fm_transfer(FmOp::Move, &submit.input);
                LoopControl::Continue
            }
            DialogKind::FmMkDir => {
                self.apply_fm_mkdir(&submit.input);
                LoopControl::Continue
            }
            DialogKind::FmDelete => {
                self.apply_fm_delete();
                LoopControl::Continue
            }
            DialogKind::GotoLine => {
                let Ok(n) = submit.input.trim().parse::<usize>() else {
                    self.status_message = self.catalog.t("dialog.bad_line").into();
                    return LoopControl::Continue;
                };
                let line = n.saturating_sub(1);
                self.doc_mut().set_line_char_col(line, 0);
                self.doc_mut().clear_selection();
                self.scroll_y = line.saturating_sub(3);
                self.status_message = format!("line {n}");
                LoopControl::Continue
            }
            DialogKind::QuitConfirm => match submit.input.as_str() {
                "yes" => self.quit_save_all(),
                "no" => {
                    self.quit_after_save = false;
                    self.finish_quit()
                }
                _ => LoopControl::Continue,
            },
            DialogKind::PickList => {
                match submit.tag.as_str() {
                    "confirm" => return self.resolve_pending(&submit.input),
                    "enc" => return self.apply_encoding_choice(&submit.input),
                    "lang" => {
                        if let Some(lang) = Lang::parse(&submit.input) {
                            self.catalog.set_lang(lang);
                            self.status_message = format!(
                                "{}: {}",
                                self.catalog.t("dialog.pick_lang"),
                                self.catalog.t(lang.label_key())
                            );
                            self.save_session();
                        }
                    }
                    "theme" => {
                        self.apply_theme_selection(&submit.input);
                        self.save_session();
                    }
                    "keymap" => {
                        if let Some(p) = KeymapProfile::parse(&submit.input) {
                            self.apply_keymap_profile(p);
                        }
                    }
                    other => {
                        self.status_message = format!("pick[{other}]: {}", submit.input);
                    }
                }
                LoopControl::Continue
            }
            DialogKind::About => LoopControl::Continue,
            DialogKind::ThemeEdit => {
                match submit.input.as_str() {
                    "prev" | "next" => {
                        // Dialog stays open (Left/Right don't close it) — live-apply.
                        let slot: usize = submit.replace_with.parse().unwrap_or(0);
                        let dir = if submit.input == "prev" { -1 } else { 1 };
                        self.cycle_theme_slot(slot, dir);
                    }
                    "save" => {
                        let name = if submit.replace_with.trim().is_empty() {
                            self.theme_id.clone()
                        } else {
                            submit.replace_with.clone()
                        };
                        self.theme.name = name.clone();
                        self.theme_id = name.clone();
                        let path = Session::themes_dir().join(format!("{name}.json"));
                        match self.theme.save_file(&path) {
                            Ok(()) => {
                                self.status_message = format!("theme saved: {}", path.display());
                            }
                            Err(e) => {
                                self.status_message =
                                    format!("{}: {e}", self.catalog.t("error.io"));
                            }
                        }
                    }
                    _ => {}
                }
                LoopControl::Continue
            }
        }
    }

    /// Right-panel text width for Quick Look scroll math (mirrors ExplorerView split).
    fn preview_view_width(&self) -> usize {
        let area = self.layout_editor;
        if area.width < 10 {
            return 40;
        }
        let split = self.explorer_split.clamp(0.2, 0.8);
        let left_w = ((area.width as f32) * split).round() as u16;
        let left_w = left_w.clamp(12, area.width.saturating_sub(12));
        area.width.saturating_sub(left_w) as usize
    }

    fn preview_scroll(&mut self, delta: isize) {
        self.explorer.preview_scroll_by(
            delta,
            self.preview_view_width(),
            self.user_config.soft_wrap,
        );
    }

    /// Path for chmod: FM selection when open, else active buffer path.
    fn chmod_target_path(&self) -> Option<PathBuf> {
        if self.explorer.open {
            let p = self.explorer.current_path()?;
            if p.file_name().and_then(|n| n.to_str()) == Some("..") {
                return None;
            }
            return Some(p);
        }
        self.doc().path.clone()
    }

    fn open_chmod_dialog(&mut self) {
        let Some(path) = self.chmod_target_path() else {
            self.status_message = self.catalog.t("status.chmod_no_file").into();
            return;
        };
        let octal = fs_perm::read_mode(&path)
            .map(fs_perm::mode_octal)
            .unwrap_or_else(|| "644".into());
        self.dialog.open_chmod(&path, &octal);
        self.status_message = format!("{} {}", self.catalog.t("dialog.chmod"), path.display());
    }

    fn open_fm_copy_dialog(&mut self) {
        let targets = self.explorer.targets_for_op();
        if targets.is_empty() {
            self.status_message = self.catalog.t("status.fm_no_target").into();
            return;
        }
        let prefill = if targets.len() == 1 {
            self.explorer
                .root()
                .join(targets[0].file_name().unwrap_or_default())
                .display()
                .to_string()
        } else {
            self.explorer.root().display().to_string()
        };
        self.dialog.open_fm_input(DialogKind::FmCopy, &prefill);
        self.status_message = format!("{} ({})", self.catalog.t("dialog.fm_copy"), targets.len());
    }

    fn open_fm_rename_dialog(&mut self) {
        let targets = self.explorer.targets_for_op();
        if targets.is_empty() {
            self.status_message = self.catalog.t("status.fm_no_target").into();
            return;
        }
        if targets.len() == 1 {
            let name = targets[0]
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            self.dialog.open_fm_input(DialogKind::FmRename, &name);
        } else {
            self.dialog.open_fm_input(
                DialogKind::FmRename,
                &self.explorer.root().display().to_string(),
            );
        }
        self.status_message = format!("{} ({})", self.catalog.t("dialog.fm_rename"), targets.len());
    }

    fn open_fm_mkdir_dialog(&mut self) {
        self.dialog.open_fm_input(DialogKind::FmMkDir, "");
        self.status_message = self.catalog.t("dialog.fm_mkdir").into();
    }

    fn open_fm_delete_dialog(&mut self) {
        let targets = self.explorer.targets_for_op();
        if targets.is_empty() {
            self.status_message = self.catalog.t("status.fm_no_target").into();
            return;
        }
        let summary = if targets.len() == 1 {
            targets[0].display().to_string()
        } else {
            format!("{} {}", targets.len(), self.catalog.t("status.fm_items"))
        };
        self.dialog.open_fm_delete(&summary);
        self.status_message = self.catalog.t("dialog.fm_delete").into();
    }

    fn apply_fm_mkdir(&mut self, typed: &str) {
        if typed.trim().is_empty() {
            self.status_message = self.catalog.t("dialog.empty").into();
            return;
        }
        let path = fs_ops::join_dest(self.explorer.root(), typed);
        match fs_ops::mkdir_path(&path) {
            Ok(()) => {
                self.status_message = format!(
                    "{} {}",
                    self.catalog.t("status.fm_mkdir_ok"),
                    path.display()
                );
                self.explorer.clear_marks();
                self.explorer.soft_reload();
            }
            Err(e) => {
                self.status_message = fs_perm::describe_io(&self.catalog, &e, Some(&path));
            }
        }
    }

    fn apply_fm_delete(&mut self) {
        let targets = self.explorer.targets_for_op();
        if targets.is_empty() {
            self.status_message = self.catalog.t("status.fm_no_target").into();
            return;
        }
        let mut ok = 0usize;
        let mut err: Option<(PathBuf, std::io::Error)> = None;
        for src in &targets {
            match fs_ops::remove_path(src) {
                Ok(()) => ok += 1,
                Err(e) => {
                    err = Some((src.clone(), e));
                    break;
                }
            }
        }
        self.finish_fm_op(ok, err, "status.fm_deleted");
    }

    fn finish_fm_op(&mut self, ok: usize, err: Option<(PathBuf, std::io::Error)>, ok_key: &str) {
        if let Some((path, e)) = err {
            self.status_message = if ok > 0 {
                format!(
                    "{ok} ok · {}",
                    fs_perm::describe_io(&self.catalog, &e, Some(&path))
                )
            } else {
                fs_perm::describe_io(&self.catalog, &e, Some(&path))
            };
        } else {
            self.status_message = format!("{} ({ok})", self.catalog.t(ok_key));
        }
        self.explorer.clear_marks();
        self.explorer.soft_reload();
    }

    fn toggle_execute_target(&mut self) {
        let Some(path) = self.chmod_target_path() else {
            self.status_message = self.catalog.t("status.chmod_no_file").into();
            return;
        };
        match fs_perm::toggle_execute(&path) {
            Ok(m) => {
                let on = m & 0o111 != 0;
                let label = if on {
                    self.catalog.t("status.chmod_x_on")
                } else {
                    self.catalog.t("status.chmod_x_off")
                };
                self.status_message =
                    format!("{label} {} ({})", fs_perm::mode_octal(m), path.display());
                if self.explorer.open {
                    self.explorer.refresh_entry_flags_at_cursor();
                }
            }
            Err(e) => {
                self.status_message = fs_perm::describe_io(&self.catalog, &e, Some(&path));
            }
        }
    }

    fn refresh_git_gutter(&mut self) {
        self.gutter.marks.clear();
        let path = self.doc().path.clone();
        let Some(p) = path else {
            return;
        };
        self.git.ensure(&p);
        if let Some(map) = self.git.line_marks(&p) {
            for (&line1, &mark) in map {
                if line1 > 0 {
                    self.gutter.marks.insert(line1 - 1, mark);
                }
            }
        }
    }

    fn handle_explorer_key(&mut self, key: KeyEvent) -> LoopControl {
        use crossterm::event::KeyModifiers;

        // Open-confirm steals only Y/N/←/→/Enter/Esc; ↑↓ still browse underneath.
        if self.explorer.open_confirm.is_some() {
            match key.code {
                KeyCode::Esc
                | KeyCode::Char('n')
                | KeyCode::Char('N')
                | KeyCode::Char('н')
                | KeyCode::Char('Н') => {
                    self.explorer.dismiss_open_confirm();
                    return LoopControl::Continue;
                }
                KeyCode::Char('y')
                | KeyCode::Char('Y')
                | KeyCode::Char('д')
                | KeyCode::Char('Д') => {
                    if let Some(c) = self.explorer.open_confirm.take() {
                        self.open_path(c.path);
                        self.explorer.close();
                    }
                    return LoopControl::Continue;
                }
                KeyCode::Left | KeyCode::Right => {
                    if let Some(c) = self.explorer.open_confirm.as_mut() {
                        c.focus_yes = !c.focus_yes;
                    }
                    return LoopControl::Continue;
                }
                KeyCode::Enter => {
                    if let Some(c) = self.explorer.open_confirm.take() {
                        if c.focus_yes {
                            self.open_path(c.path);
                            self.explorer.close();
                        }
                        // No → dismiss, keep browsing
                    }
                    return LoopControl::Continue;
                }
                KeyCode::Up => {
                    self.explorer.move_up();
                    self.explorer.resync_open_confirm();
                    return LoopControl::Continue;
                }
                KeyCode::Down => {
                    self.explorer.move_down();
                    self.explorer.resync_open_confirm();
                    return LoopControl::Continue;
                }
                KeyCode::Char('k') if !self.explorer.filtering() && key.modifiers.is_empty() => {
                    self.explorer.move_up();
                    self.explorer.resync_open_confirm();
                    return LoopControl::Continue;
                }
                KeyCode::Char('j') if !self.explorer.filtering() && key.modifiers.is_empty() => {
                    self.explorer.move_down();
                    self.explorer.resync_open_confirm();
                    return LoopControl::Continue;
                }
                // Other keys ignored while confirm is up (focus trap for dialog keys only).
                _ => return LoopControl::Continue,
            }
        }

        match key.code {
            KeyCode::Esc => {
                if self.explorer.preview.open {
                    self.explorer.preview.open = false;
                    self.explorer.focus_left();
                } else if !self.explorer.clear_query() {
                    self.explorer.close();
                }
                LoopControl::Continue
            }
            KeyCode::Char('e') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.explorer.close();
                LoopControl::Continue
            }
            KeyCode::Char('o') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                LoopControl::SuspendShell
            }
            // Preview scroll (Mac-friendly: no PgUp/Dn needed).
            // Right-focused: ↑↓ line, Alt/Ctrl+↑↓ page; Tab / ← back to list.
            KeyCode::PageDown if self.explorer.preview.open => {
                self.preview_scroll(10);
                LoopControl::Continue
            }
            KeyCode::PageUp if self.explorer.preview.open => {
                self.preview_scroll(-10);
                LoopControl::Continue
            }
            KeyCode::Down
                if self.explorer.preview.open
                    && (key.modifiers.contains(KeyModifiers::ALT)
                        || key.modifiers.contains(KeyModifiers::CONTROL)) =>
            {
                self.preview_scroll(10);
                LoopControl::Continue
            }
            KeyCode::Up
                if self.explorer.preview.open
                    && (key.modifiers.contains(KeyModifiers::ALT)
                        || key.modifiers.contains(KeyModifiers::CONTROL)) =>
            {
                self.preview_scroll(-10);
                LoopControl::Continue
            }
            KeyCode::Tab if self.explorer.preview.open => {
                if self.explorer.right_focused {
                    self.explorer.focus_left();
                } else {
                    self.explorer.focus_right();
                }
                LoopControl::Continue
            }
            KeyCode::Up if self.explorer.preview.open && self.explorer.right_focused => {
                self.preview_scroll(-1);
                LoopControl::Continue
            }
            KeyCode::Down if self.explorer.preview.open && self.explorer.right_focused => {
                self.preview_scroll(1);
                LoopControl::Continue
            }
            KeyCode::Char('k')
                if self.explorer.preview.open
                    && self.explorer.right_focused
                    && key.modifiers.is_empty() =>
            {
                self.preview_scroll(-1);
                LoopControl::Continue
            }
            KeyCode::Char('j')
                if self.explorer.preview.open
                    && self.explorer.right_focused
                    && key.modifiers.is_empty() =>
            {
                self.preview_scroll(1);
                LoopControl::Continue
            }
            KeyCode::Up => {
                self.explorer.focus_left();
                self.explorer.move_up();
                self.explorer.refresh_preview_if_open();
                LoopControl::Continue
            }
            KeyCode::Down => {
                self.explorer.focus_left();
                self.explorer.move_down();
                self.explorer.refresh_preview_if_open();
                LoopControl::Continue
            }
            KeyCode::Char('k') if !self.explorer.filtering() && key.modifiers.is_empty() => {
                self.explorer.focus_left();
                self.explorer.move_up();
                self.explorer.refresh_preview_if_open();
                LoopControl::Continue
            }
            KeyCode::Char('j') if !self.explorer.filtering() && key.modifiers.is_empty() => {
                self.explorer.focus_left();
                self.explorer.move_down();
                self.explorer.refresh_preview_if_open();
                LoopControl::Continue
            }
            KeyCode::F(3) if key.modifiers.contains(KeyModifiers::CONTROL) => {
                let mode = self.explorer.cycle_sort();
                self.status_message = format!(
                    "{}: {}",
                    self.catalog.t("status.fm_sort"),
                    self.catalog.t(mode.i18n_key())
                );
                LoopControl::Continue
            }
            KeyCode::Char(' ') if key.modifiers.is_empty() => {
                self.explorer.toggle_preview();
                LoopControl::Continue
            }
            KeyCode::Enter => {
                self.explorer_try_open();
                LoopControl::Continue
            }
            KeyCode::Right if !self.explorer.filtering() => {
                if self.explorer.current_is_dir() {
                    self.explorer.toggle_expand();
                } else {
                    self.explorer_try_open();
                }
                LoopControl::Continue
            }
            KeyCode::Left if !self.explorer.filtering() => {
                if self.explorer.preview.open && self.explorer.right_focused {
                    // First ← leaves Quick Look focus; second ← / Esc closes it.
                    self.explorer.focus_left();
                } else if self.explorer.current_is_expanded_dir() {
                    self.explorer.toggle_expand();
                } else if self.explorer.preview.open {
                    self.explorer.preview.open = false;
                    self.explorer.focus_left();
                } else if !self.explorer.go_parent() {
                    // Already at FS root — Esc still closes; ← alone stays.
                }
                LoopControl::Continue
            }
            KeyCode::Backspace => {
                if !self.explorer.backspace_query() {
                    let _ = self.explorer.go_parent();
                }
                LoopControl::Continue
            }
            KeyCode::F(1) => {
                self.help.open();
                self.status_message = self.catalog.t("help.title").into();
                LoopControl::Continue
            }
            KeyCode::F(2) => {
                // New — leave FM for an untitled buffer (classic «новый»).
                self.explorer.close();
                LoopControl::Continue
            }
            KeyCode::F(3) => {
                self.explorer.toggle_preview();
                LoopControl::Continue
            }
            KeyCode::F(4) => {
                self.explorer_try_open();
                LoopControl::Continue
            }
            KeyCode::Insert => {
                self.explorer.toggle_mark_cursor();
                LoopControl::Continue
            }
            KeyCode::Char('t')
                if key.modifiers.contains(KeyModifiers::CONTROL) && !self.explorer.filtering() =>
            {
                // Terminals without Insert (macOS): Ctrl+T toggles mark.
                self.explorer.toggle_mark_cursor();
                LoopControl::Continue
            }
            KeyCode::F(5) => {
                self.open_fm_copy_dialog();
                LoopControl::Continue
            }
            KeyCode::Char('a') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.open_chmod_dialog();
                LoopControl::Continue
            }
            KeyCode::Char('x') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.toggle_execute_target();
                LoopControl::Continue
            }
            KeyCode::F(6) => {
                self.open_fm_rename_dialog();
                LoopControl::Continue
            }
            KeyCode::F(7) => {
                self.open_fm_mkdir_dialog();
                LoopControl::Continue
            }
            KeyCode::F(8) => {
                self.open_fm_delete_dialog();
                LoopControl::Continue
            }
            KeyCode::F(9) => {
                self.menu.open = true;
                self.menu.menu_idx = 0;
                self.menu.item_idx = 0;
                LoopControl::Continue
            }
            KeyCode::F(10) => self.request_quit(),
            KeyCode::Char(c)
                if key.modifiers.is_empty() || key.modifiers == KeyModifiers::SHIFT =>
            {
                self.explorer.push_query_char(c);
                LoopControl::Continue
            }
            _ => LoopControl::Continue,
        }
    }

    /// Expand dir or open file (with size/image/binary confirm when needed).
    fn explorer_try_open(&mut self) {
        if let Some(path) = self.explorer.activate() {
            if let Some(path) = self.explorer.request_open(path) {
                self.open_path(path);
                self.explorer.close();
            } else {
                self.status_message = self.catalog.t("explorer.warn_title").into();
            }
        }
    }

    /// Bare launch: open project file manager over empty untitled.
    pub fn open_startup_explorer(&mut self) {
        let root = self.project_root();
        self.explorer.open_at(root);
        self.status_message = self.catalog.t("explorer.startup").into();
    }

    /// Index of the open buffer that holds the file at `path`.
    fn buffer_for(&self, path: &std::path::Path) -> Option<usize> {
        self.docs.iter().position(|d| {
            d.path
                .as_deref()
                .is_some_and(|open| fs_ops::same_file(open, path))
        })
    }

    fn open_path(&mut self, path: PathBuf) {
        // Reuse existing tab if already open.
        if let Some(idx) = self.buffer_for(&path) {
            self.active = idx;
            self.rebind_highlighter();
            self.git.refresh(&path);
            self.refresh_git_gutter();
            if self.md_render_view {
                if self.doc_is_markdown() {
                    self.scroll_y = 0;
                    self.refresh_md_rich_cache();
                } else {
                    self.md_render_view = false;
                    self.md_rich_cache.clear();
                }
            }
            self.status_message = format!("ok {}", path.display());
            return;
        }
        if self.docs.len() >= lexn_core::MAX_OPEN_DOCS {
            // Replace active untitled if possible, else refuse.
            if self.doc().path.is_none() && !self.doc().dirty {
                match lio::load_path(&path) {
                    Ok(doc) => {
                        self.docs[self.active] = doc;
                        self.rebind_highlighter();
                        self.git.refresh(&path);
                        self.refresh_git_gutter();
                        if self.md_render_view {
                            if self.doc_is_markdown() {
                                self.scroll_y = 0;
                                self.refresh_md_rich_cache();
                            } else {
                                self.md_render_view = false;
                                self.md_rich_cache.clear();
                            }
                        }
                        self.status_message = self.opened_message();
                    }
                    Err(e) => {
                        self.status_message = fs_perm::describe_lio(&self.catalog, &e, Some(&path));
                    }
                }
                return;
            }
            self.status_message = self.catalog.t("explorer.max_docs").into();
            return;
        }
        match lio::load_path(&path) {
            Ok(doc) => {
                self.docs.push(doc);
                self.active = self.docs.len() - 1;
                self.rebind_highlighter();
                self.git.refresh(&path);
                self.refresh_git_gutter();
                if self.md_render_view {
                    if self.doc_is_markdown() {
                        self.scroll_y = 0;
                        self.refresh_md_rich_cache();
                    } else {
                        self.md_render_view = false;
                        self.md_rich_cache.clear();
                    }
                }
                self.status_message = self.opened_message();
            }
            Err(e) => {
                self.status_message = fs_perm::describe_lio(&self.catalog, &e, Some(&path));
            }
        }
    }

    fn menu_checks(&self) -> MenuChecks {
        MenuChecks {
            explorer: self.explorer.open,
            gutter: self.doc().gutter_visible,
            syntax: self.doc().syntax_enabled,
            md_view: self.md_render_view,
            hex: self.hex_mode,
            soft_wrap: self.user_config.soft_wrap,
            block_rect: self.doc().block_mode.kind == lexn_core::SelectionKind::Rect,
            box_draw: self.doc().box_draw_mode,
            macro_rec: self.macros.recording,
        }
    }

    fn handle_menu_key(&mut self, key: KeyEvent) -> LoopControl {
        match key.code {
            KeyCode::Esc | KeyCode::F(10) => {
                self.menu.close();
                LoopControl::Continue
            }
            KeyCode::F(1) => {
                self.menu.close();
                self.dispatch(Action::Help)
            }
            KeyCode::Left => {
                self.menu.left();
                LoopControl::Continue
            }
            KeyCode::Right => {
                self.menu.right();
                LoopControl::Continue
            }
            KeyCode::Up => {
                let n = self.current_menu_entries().len();
                self.menu.up_n(n);
                LoopControl::Continue
            }
            KeyCode::Down => {
                let n = self.current_menu_entries().len();
                self.menu.down_n(n);
                LoopControl::Continue
            }
            KeyCode::Enter => {
                let entries = self.current_menu_entries();
                let Some(entry) = entries.get(self.menu.item_idx).cloned() else {
                    return LoopControl::Continue;
                };
                self.menu.close();
                self.dispatch_menu_entry(&entry)
            }
            // Digits 1–9 jump to buffer N in Window menu (or anytime with Alt? keep Window-only).
            KeyCode::Char(c) if self.menu.menu_idx == WINDOW_MENU_IDX && c.is_ascii_digit() => {
                let n = c.to_digit(10).unwrap_or(0) as usize;
                if n >= 1 && n <= self.docs.len() {
                    self.menu.close();
                    self.activate_window(n - 1);
                }
                LoopControl::Continue
            }
            _ => LoopControl::Continue,
        }
    }

    fn dispatch_menu_entry(&mut self, entry: &MenuEntry) -> LoopControl {
        match entry {
            MenuEntry::Action(item) => self.dispatch_menu_item(item),
            MenuEntry::Buffer(b) => {
                self.activate_window(b.doc_idx);
                LoopControl::Continue
            }
        }
    }

    fn dispatch_menu_item(&mut self, item: &str) -> LoopControl {
        let action = match item {
            "menu.item.quit" => Action::Quit,
            "menu.item.close" => Action::CloseDocument,
            "menu.item.save" => Action::Save,
            "menu.item.save_as" => Action::SaveAs,
            "menu.item.encoding" => Action::PickEncoding,
            "menu.item.chmod" => Action::ChmodAttr,
            "menu.item.open" => Action::ToggleExplorer,
            "menu.item.explorer" => Action::ToggleExplorer,
            "menu.item.shell" => Action::SuspendShell,
            "menu.item.undo" => Action::Undo,
            "menu.item.redo" => Action::Redo,
            "menu.item.cut" => Action::PocketCut,
            "menu.item.copy" => Action::PocketCopy,
            "menu.item.paste" => Action::PocketPaste,
            "menu.item.select_all" => Action::SelectAll,
            "menu.item.search" => Action::Search,
            "menu.item.replace" => Action::Replace,
            "menu.item.goto" => Action::GotoLine,
            "menu.item.grep" => Action::ProjectGrep,
            "menu.item.wikilink" => Action::FollowWikilink,
            "menu.item.symbols" => Action::PickSymbol,
            "menu.item.wiki_panel" => Action::ToggleWikiPanel,
            "menu.item.table_align" => Action::TableAlign,
            "menu.item.table_row" => Action::TableInsertRow,
            "menu.item.table_col" => Action::TableInsertColumn,
            "menu.item.table_row_del" => Action::TableDeleteRow,
            "menu.item.table_col_del" => Action::TableDeleteColumn,
            "menu.item.block_mode" => Action::ToggleBlockMode,
            "menu.item.box_draw" => Action::ToggleBoxDraw,
            "menu.item.bold" => Action::MarkupBold,
            "menu.item.italic" => Action::MarkupItalic,
            "menu.item.underline" => Action::MarkupUnderline,
            "menu.item.code" => Action::MarkupCode,
            "menu.item.align_left" => Action::AlignLeft,
            "menu.item.align_center" => Action::CenterLine,
            "menu.item.align_right" => Action::AlignRight,
            "menu.item.align_justify" => Action::AlignJustify,
            "menu.item.reflow" => Action::FormatParagraph,
            "menu.item.gutter" => Action::ToggleGutter,
            "menu.item.soft_wrap" => Action::ToggleSoftWrap,
            "menu.item.syntax" => Action::ToggleSyntax,
            "menu.item.theme" => Action::PickTheme,
            "menu.item.theme_edit" => Action::EditTheme,
            "menu.item.ui_lang" => Action::PickUiLang,
            "menu.item.keymap" => Action::PickKeymap,
            "menu.item.md_view" => Action::ToggleMdRender,
            "menu.item.hex" => Action::ToggleHex,
            "menu.item.diff" => Action::DiffGit,
            "menu.item.macro_rec" => Action::MacroToggleRecord,
            "menu.item.macro_play" => Action::MacroPlay,
            "menu.item.next_win" => Action::NextWindow,
            "menu.item.prev_win" => Action::PrevWindow,
            "menu.item.help" => Action::Help,
            "menu.item.about" => Action::About,
            _ => {
                self.status_message = item.into();
                return LoopControl::Continue;
            }
        };
        self.dispatch(action)
    }

    pub fn dispatch(&mut self, action: Action) -> LoopControl {
        match action {
            Action::Quit => return self.request_quit(),
            Action::Save => {
                self.abort_after_save();
                self.save();
            }
            Action::CloseDocument => self.request_close(),
            Action::ChmodAttr => self.open_chmod_dialog(),
            Action::ToggleExecute => self.toggle_execute_target(),
            Action::Undo => self.doc_mut().undo(),
            Action::Redo => self.doc_mut().redo(),
            Action::ToggleGutter => {
                let doc = self.doc_mut();
                doc.gutter_visible = !doc.gutter_visible;
                self.save_session();
            }
            Action::ToggleSoftWrap => {
                self.user_config.soft_wrap = !self.user_config.soft_wrap;
                self.scroll_x = 0;
                let _ = self.user_config.save();
                self.status_message = if self.user_config.soft_wrap {
                    self.catalog.t("status.wrap_on").into()
                } else {
                    self.catalog.t("status.wrap_off").into()
                };
            }
            Action::PickTheme => self.open_theme_picker(),
            Action::PickUiLang => self.open_lang_picker(),
            Action::PickEncoding => self.open_encoding_picker(),
            Action::PickKeymap => {
                self.menu.close();
                self.open_keymap_picker();
            }
            Action::ToggleMdRender => self.toggle_md_render(),
            Action::EditTheme => {
                self.menu.close();
                let name = self.theme_id.clone();
                self.dialog.open_theme_edit(&name);
                self.status_message = self.catalog.t("theme_edit.title").into();
            }
            Action::DiffGit => self.open_diff(),
            Action::ToggleHex => self.toggle_hex(),
            Action::MacroToggleRecord => {
                let rec = self.macros.toggle_record();
                self.status_message = if rec {
                    self.catalog.t("status.macro_rec_on").into()
                } else {
                    format!(
                        "{}: {}",
                        self.catalog.t("status.macro_rec_off"),
                        self.macros.len()
                    )
                };
            }
            Action::MacroPlay => {
                let tape = self.macros.play();
                if tape.is_empty() {
                    self.status_message = self.catalog.t("status.macro_empty").into();
                } else {
                    let n = tape.len();
                    for act in tape {
                        self.dispatch(act);
                    }
                    self.sync_highlighter();
                    self.status_message = format!("{}: {n}", self.catalog.t("status.macro_played"));
                }
            }
            Action::About => {
                self.dialog.open_about();
                self.status_message = self.catalog.t("about.title").into();
            }
            Action::ToggleMenu => self.menu.toggle(),
            Action::CloseMenu => self.menu.close(),
            Action::PrefixCtrlK => {
                self.ctrlk_pending = true;
                self.hint_layer = ModifierLayer::CtrlK;
                self.status_message = self.catalog.t("status.ctrlk").into();
            }
            Action::MoveLeft => {
                // In MD view, plain arrows scroll/no-op; armed F3 selection still extends source.
                if self.select_armed {
                    self.doc_mut().move_left_select(true);
                } else if self.md_render_view {
                } else {
                    self.doc_mut().clear_extra_carets();
                    self.doc_mut().move_left_select(false);
                }
            }
            Action::MoveRight => {
                if self.select_armed {
                    self.doc_mut().move_right_select(true);
                } else if self.md_render_view {
                } else {
                    self.doc_mut().clear_extra_carets();
                    self.doc_mut().move_right_select(false);
                }
            }
            Action::MoveUp => {
                if self.select_armed {
                    self.doc_mut().move_up_select(true);
                } else if self.md_render_view {
                    self.scroll_y = self.scroll_y.saturating_sub(1);
                } else {
                    self.doc_mut().clear_extra_carets();
                    self.doc_mut().move_up_select(false);
                }
            }
            Action::MoveDown => {
                if self.select_armed {
                    self.doc_mut().move_down_select(true);
                } else if self.md_render_view {
                    let max = self.md_rich_cache.len().saturating_sub(1);
                    self.scroll_y = (self.scroll_y + 1).min(max);
                } else {
                    self.doc_mut().clear_extra_carets();
                    self.doc_mut().move_down_select(false);
                }
            }
            Action::AddCursorDown => {
                self.doc_mut().add_cursor_down();
                let n = self.doc().extra_cursors.len() + 1;
                self.status_message = format!("carets: {n}");
            }
            Action::AddNextMatch => {
                if self.doc_mut().add_next_match_selection() {
                    let n = 1 + self.doc().extra_selections.len();
                    self.status_message = format!("matches: {n}");
                } else {
                    self.status_message = self.catalog.t("status.no_match").into();
                }
            }
            Action::ClearExtraCarets => {
                self.doc_mut().clear_extra_carets();
                self.status_message = self.catalog.t("status.carets_cleared").into();
            }
            Action::SelectLeft => self.doc_mut().move_left_select(true),
            Action::SelectRight => self.doc_mut().move_right_select(true),
            Action::SelectUp => self.doc_mut().move_up_select(true),
            Action::SelectDown => self.doc_mut().move_down_select(true),
            Action::MoveLineStart => {
                let (line, _) = self.doc().cursor_line_char_col();
                self.doc_mut().set_line_char_col(line, 0);
                self.doc_mut().clear_selection();
            }
            Action::MoveLineEnd => {
                let (line, _) = self.doc().cursor_line_char_col();
                self.doc_mut().set_line_char_col(line, usize::MAX / 4);
                self.doc_mut().clear_selection();
            }
            Action::ShiftBlockLeft => self.doc_mut().shift_selection(-1),
            Action::ShiftBlockRight => self.doc_mut().shift_selection(1),
            Action::InsertChar(c) => {
                self.select_armed = false;
                if self.doc().box_draw_mode {
                    match c {
                        '-' => self.doc_mut().insert_box_stroke(lexn_core::BoxStroke::H),
                        '|' => self.doc_mut().insert_box_stroke(lexn_core::BoxStroke::V),
                        '+' => self
                            .doc_mut()
                            .insert_box_stroke(lexn_core::BoxStroke::Cross),
                        _ => self.doc_mut().insert(&c.to_string()),
                    }
                } else {
                    self.doc_mut().insert(&c.to_string());
                }
            }
            Action::InsertBoxH => {
                self.doc_mut().insert_box_stroke(lexn_core::BoxStroke::H);
            }
            Action::InsertBoxV => {
                self.doc_mut().insert_box_stroke(lexn_core::BoxStroke::V);
            }
            Action::InsertText(text) => {
                self.select_armed = false;
                self.doc_mut().insert(&text);
            }
            Action::PickSymbol => {
                self.menu.close();
                self.symbols.open();
                self.status_message = self.catalog.t("symbols.title").into();
            }
            Action::InsertNewline => {
                self.select_armed = false;
                self.doc_mut().insert("\n");
            }
            Action::InsertTab => {
                self.select_armed = false;
                // In a Markdown table Tab walks the cells.
                let plain_caret =
                    self.doc().extra_cursors.is_empty() && !self.markup_context().has_sel;
                if !plain_caret
                    || self.doc_mut().edit_table(TableOp::NextCell) == TableOutcome::NoTable
                {
                    self.doc_mut().insert("    ");
                }
            }
            Action::TablePrevCell => {
                self.doc_mut().edit_table(TableOp::PrevCell);
            }
            Action::TableAlign => self.table_command(TableOp::Align),
            Action::TableInsertRow => self.table_command(TableOp::InsertRow),
            Action::TableDeleteRow => self.table_command(TableOp::DeleteRow),
            Action::TableInsertColumn => self.table_command(TableOp::InsertColumn),
            Action::TableDeleteColumn => self.table_command(TableOp::DeleteColumn),
            Action::Backspace => {
                self.select_armed = false;
                self.doc_mut().backspace();
            }
            Action::Delete => {
                self.select_armed = false;
                self.doc_mut().delete_forward();
            }
            Action::ToggleSyntax => {
                // If language was never detected (unknown ext / toggled before open),
                // retry from path so HL can actually attach.
                if self.doc().language.is_empty() {
                    if let Some(path) = self.doc().path.clone() {
                        if let Some(lang) = lio::detect_language(&path) {
                            self.doc_mut().language = lang;
                        }
                    }
                }
                let doc = self.doc_mut();
                doc.syntax_enabled = !doc.syntax_enabled;
                let on = doc.syntax_enabled;
                let lang = doc.language.clone();
                self.rebind_highlighter();
                self.status_message = if !on {
                    self.catalog.t("status.syntax_off").into()
                } else if lang.is_empty() {
                    self.catalog.t("status.syntax_no_lang").into()
                } else if !lexn_highlight::supported_language(&lang) {
                    format!("{}: {lang}", self.catalog.t("status.syntax_no_engine"))
                } else {
                    format!("{}: {lang}", self.catalog.t("status.syntax_on"))
                };
                self.save_session();
            }
            Action::ToggleBlockMode => {
                self.doc_mut().toggle_block_mode();
                let kind = self.doc().block_mode.kind;
                self.status_message = format!(
                    "block: {}",
                    match kind {
                        lexn_core::SelectionKind::Linear => "linear",
                        lexn_core::SelectionKind::Rect => "rect",
                    }
                );
            }
            Action::ToggleBoxDraw => {
                self.menu.close();
                let doc = self.doc_mut();
                doc.box_draw_mode = !doc.box_draw_mode;
                doc.box_pen = BoxPen::Up;
                let key = if doc.box_draw_mode {
                    "status.box_on"
                } else {
                    "status.box_off"
                };
                self.status_message = self.catalog.t(key).into();
            }
            Action::CycleBoxPen => {
                let doc = self.doc_mut();
                doc.box_pen = doc.box_pen.next();
                let key = match doc.box_pen {
                    BoxPen::Up => "status.pen_up",
                    BoxPen::Single => "status.pen_single",
                    BoxPen::Double => "status.pen_double",
                    BoxPen::Eraser => "status.pen_eraser",
                };
                self.status_message = self.catalog.t(key).into();
            }
            Action::DrawBox(direction, double) => {
                if self.doc().box_draw_mode {
                    self.select_armed = false;
                    self.doc_mut().draw_box_line(direction, double);
                } else {
                    self.status_message = self.catalog.t("status.box_hint").into();
                }
            }
            Action::EraseBox(direction) => {
                if self.doc().box_draw_mode {
                    self.doc_mut().erase_box_cell(direction);
                }
            }
            Action::PocketCopy => self.pocket_copy(false),
            Action::PocketCut => self.pocket_copy(true),
            Action::PocketPaste => self.pocket_paste_as(None),
            Action::PocketPasteLinear => self.pocket_paste_as(Some(false)),
            Action::PocketPasteRect => self.pocket_paste_as(Some(true)),
            Action::BeginLinearSelect => {
                self.doc_mut().begin_linear_select();
                self.select_armed = true;
                self.status_message = self.catalog.t("status.select_linear").into();
            }
            Action::BeginRectSelect => {
                self.doc_mut().begin_rect_select();
                self.select_armed = true;
                self.status_message = self.catalog.t("status.select_rect").into();
            }
            Action::ClearSelection => {
                self.doc_mut().clear_selection();
                self.select_armed = false;
            }
            Action::SelectAll => {
                self.menu.close();
                self.doc_mut().select_all();
                self.select_armed = false;
                // Also push to clipboard: on macOS Terminal.app, ⌘A/⌘C are often
                // stolen for «select/copy screen», so Ctrl+A alone must be enough.
                let text = self.doc().to_string_doc();
                self.pocket
                    .store(text.clone(), lexn_core::MarkupSpans::new(), false);
                let _ = clipboard::osc52_copy(&text);
                let _ = clipboard::system_clipboard_write(&text);
                self.status_message = self.catalog.t("status.select_all").into();
            }
            a @ (Action::MarkupBold
            | Action::MarkupItalic
            | Action::MarkupUnderline
            | Action::MarkupCode) => {
                if let Some(kind) = a.as_markup_kind() {
                    self.apply_markup(kind);
                }
            }
            Action::ActivateWindow(idx) => self.activate_window(idx),
            Action::MaximizeWindow => self.maximize_window(),
            a @ (Action::CenterLine
            | Action::AlignLeft
            | Action::AlignRight
            | Action::AlignJustify
            | Action::FormatParagraph) => {
                if let Some(kind) = a.as_align_kind() {
                    self.apply_align(kind);
                }
            }
            Action::NextWindow => self.switch_window(true),
            Action::PrevWindow => self.switch_window(false),
            Action::Help => {
                self.menu.close();
                self.help.open();
                self.status_message = self.catalog.t("help.title").into();
            }
            Action::ToggleExplorer | Action::OpenFile => {
                self.menu.close();
                let root = self.project_root();
                self.explorer.toggle(root);
                if self.explorer.open {
                    self.status_message = if self.explorer.indexing {
                        self.catalog.t("status.indexing").into()
                    } else {
                        self.catalog.t("explorer.opened").into()
                    };
                }
            }
            Action::SuspendShell => {
                self.menu.close();
                return LoopControl::SuspendShell;
            }
            Action::SaveAs => {
                self.abort_after_save();
                self.menu.close();
                self.dialog.open_kind(DialogKind::SaveAs);
                if let Some(p) = self.doc().path.clone() {
                    self.dialog.input = p.display().to_string();
                }
                self.status_message = self.catalog.t("dialog.save_as").into();
            }
            Action::Search => {
                self.menu.close();
                self.dialog.open_kind(DialogKind::Find);
                self.status_message = self.catalog.t("dialog.find").into();
            }
            Action::Replace => {
                self.menu.close();
                self.dialog.open_kind(DialogKind::Replace);
                self.status_message = self.catalog.t("dialog.replace").into();
            }
            Action::GotoLine => {
                self.menu.close();
                self.dialog.open_kind(DialogKind::GotoLine);
                self.status_message = self.catalog.t("dialog.goto").into();
            }
            Action::ProjectGrep => {
                self.menu.close();
                let root = self.project_root();
                self.grep.open_at(root);
                self.status_message = self.catalog.t("grep.opened").into();
            }
            Action::FollowWikilink => self.follow_wikilink(),
            Action::ToggleWikiPanel => {
                self.menu.close();
                if self.wiki.open {
                    self.wiki.close();
                } else {
                    let root = self.project_root();
                    let path = self.doc().path.clone();
                    self.wiki.open_for(root, path.as_deref());
                    self.status_message = if self.wiki.scanning {
                        self.catalog.t("status.wiki_scan").into()
                    } else {
                        self.catalog.t("wiki.opened").into()
                    };
                }
            }
            Action::MenuLeft
            | Action::MenuRight
            | Action::MenuUp
            | Action::MenuDown
            | Action::MenuActivate => {}
        }
        LoopControl::Continue
    }

    /// A table command from a key or the menu: say why nothing happened.
    fn table_command(&mut self, op: TableOp) {
        self.menu.close();
        self.select_armed = false;
        // From the menu the Markdown view may still be on: show what changed.
        if self.md_render_view {
            self.md_render_view = false;
            self.md_rich_cache.clear();
            self.doc_mut().view_md_render = false;
        }
        let message = match self.doc_mut().edit_table(op) {
            TableOutcome::Done => "",
            TableOutcome::NoTable => self.catalog.t("status.no_table"),
            TableOutcome::Refused => self.catalog.t("status.table_keep"),
        };
        self.status_message = message.into();
        self.sync_highlighter();
    }

    fn follow_wikilink(&mut self) {
        let text = self.doc().to_string_doc();
        let byte = self.doc().cursor.byte;
        let Some(link) = lexn_core::link_at(&text, byte) else {
            self.status_message = self.catalog.t("wiki.none").into();
            return;
        };
        let root = self.project_root();
        let target = link.target.trim();
        // Resolve: exact path, then target.md / target.lex under project root.
        let candidates = [
            root.join(target),
            root.join(format!("{target}.md")),
            root.join(format!("{target}.lex")),
            root.join("notes").join(format!("{target}.md")),
        ];
        for c in candidates {
            if c.is_file() {
                self.open_path(c);
                return;
            }
        }
        self.status_message = format!("{}: {target}", self.catalog.t("wiki.missing"));
    }

    fn save(&mut self) {
        match self.doc().path.clone() {
            Some(path) => {
                self.save_and_continue(path, false);
            }
            None => {
                // Untitled → Save as dialog.
                self.dialog.open_kind(DialogKind::SaveAs);
                self.status_message = self.catalog.t("status.no_path").into();
            }
        }
    }

    fn pocket_copy(&mut self, cut: bool) {
        let Some(frag) = self.doc().selection_fragment() else {
            self.status_message = self.catalog.t("status.no_sel").into();
            return;
        };
        let rectangular = frag.kind == lexn_core::SelectionKind::Rect;
        let text = frag.text.clone();
        self.pocket
            .store(frag.text, lexn_core::MarkupSpans::new(), rectangular);
        // Pocket text only — OSC 52 for remote TTYs + native OS clipboard.
        let _ = clipboard::osc52_copy(&text);
        let _ = clipboard::system_clipboard_write(&text);
        if cut {
            self.doc_mut().delete_selection();
            self.status_message = self.catalog.t("status.pocket_cut").into();
        } else {
            self.status_message = self.catalog.t("status.pocket_copy").into();
        }
    }

    /// Paste pocket; `force_rect` overrides pocket rectangular flag (Lexicon Ctrl/Shift+F4).
    fn pocket_paste_as(&mut self, force_rect: Option<bool>) {
        if self.pocket.is_empty() {
            // Fall back to OS clipboard (OSC 52 read is not portable).
            if let Some(clip) = clipboard::system_clipboard_read() {
                self.pocket
                    .store(clip, lexn_core::MarkupSpans::new(), false);
            } else {
                self.status_message = self.catalog.t("status.pocket_empty").into();
                return;
            }
        }
        let text = self.pocket.text().to_string();
        let rectangular = force_rect.unwrap_or(self.pocket.rectangular);
        if rectangular {
            // Insert each line at successive rows, same char column.
            let (line0, col0) = self.doc().cursor_line_char_col();
            for (i, line) in text.lines().enumerate() {
                let line_idx = line0 + i;
                while self.doc().len_lines() <= line_idx {
                    let end = self.doc().len_bytes();
                    self.doc_mut().cursor.byte = end;
                    self.doc_mut().insert("\n");
                }
                self.doc_mut().set_line_char_col(line_idx, col0);
                self.doc_mut().insert(line);
            }
        } else {
            self.doc_mut().insert(&text);
        }
        self.status_message = self.catalog.t("status.pocket_paste").into();
    }

    /// Snapshot open files / cursors / chrome into a serializable [`Session`].
    fn capture_session(&self) -> Session {
        // Mirror active chrome onto the active doc so per-file flags are current.
        let active_md = self.md_render_view;
        let active_hex = self.hex_mode;
        let mut files = Vec::new();
        let mut active = 0usize;
        let mut any_md = active_md;
        for (i, doc) in self.docs.iter().enumerate() {
            let Some(path) = doc.path.clone() else {
                continue;
            };
            if i == self.active {
                active = files.len();
            }
            let md = if i == self.active {
                active_md
            } else {
                doc.view_md_render
            };
            let hex = if i == self.active {
                active_hex
            } else {
                doc.view_hex
            };
            let scroll = if i == self.active {
                self.scroll_y
            } else {
                doc.view_scroll_y
            };
            any_md |= md;
            files.push(crate::session::SessionFile {
                path,
                cursor_byte: doc.cursor.byte,
                scroll_y: scroll,
                md_render: md,
                hex,
                gutter_visible: doc.gutter_visible,
                syntax_enabled: Some(doc.syntax_enabled),
            });
        }
        Session {
            theme: self.theme_id.clone(),
            lang: self.catalog.lang().code().to_string(),
            active,
            files,
            explorer_split: self.explorer_split,
            // Legacy field: any buffer still wants MD view.
            md_render_view: any_md,
        }
    }

    /// Persist the current session; best-effort, never blocks quit on failure.
    fn save_session(&self) {
        let _ = self.capture_session().save(&self.session_path);
    }

    /// Re-open files / chrome from a loaded [`Session`]. Returns `true` when
    /// at least one file was reopened.
    fn restore_session(&mut self, session: &Session) -> bool {
        if !session.theme.is_empty() {
            self.apply_theme_selection(&session.theme);
        }
        if let Some(lang) = Lang::parse(&session.lang) {
            self.catalog.set_lang(lang);
        }
        self.explorer_split = session.explorer_split.clamp(0.2, 0.8);

        let mut opened = 0usize;
        let mut opened_meta: Vec<&crate::session::SessionFile> = Vec::new();
        for f in &session.files {
            if !f.path.is_file() {
                continue;
            }
            if let Ok(mut doc) = lio::load_path(&f.path) {
                doc.cursor.byte = doc.snap_byte(f.cursor_byte);
                doc.view_md_render = f.md_render;
                doc.view_hex = f.hex && !f.md_render;
                doc.view_scroll_y = f.scroll_y;
                doc.gutter_visible = f.gutter_visible;
                if let Some(syn) = f.syntax_enabled {
                    doc.syntax_enabled = syn;
                }
                self.docs.push(doc);
                opened_meta.push(f);
                opened += 1;
            }
        }
        if opened == 0 {
            return false;
        }
        // Drop the initial blank untitled buffer created by `App::new` once
        // real files are restored.
        if self.docs[0].path.is_none() && !self.docs[0].dirty && self.docs[0].is_empty() {
            self.docs.remove(0);
        }
        // Map session.active (index into session.files) → opened docs index.
        let mut active = 0usize;
        let mut seen = 0usize;
        for (i, f) in session.files.iter().enumerate() {
            if !f.path.is_file() {
                continue;
            }
            // Only count files that actually opened (same order as push).
            if opened_meta.iter().any(|m| m.path == f.path) {
                if i == session.active {
                    active = seen;
                }
                seen += 1;
            }
        }
        self.active = active.min(self.docs.len().saturating_sub(1));

        // Legacy sessions: only top-level md_render_view was set.
        let any_per_file_md = self.docs.iter().any(|d| d.view_md_render);
        if session.md_render_view && !any_per_file_md && self.doc_is_markdown() {
            self.doc_mut().view_md_render = true;
        }

        self.rebind_highlighter();
        if let Some(p) = self.doc().path.clone() {
            self.git.refresh(&p);
        }
        self.refresh_git_gutter();
        self.sync_view_from_doc();
        self.status_message = self.catalog.t("status.session_restored").into();
        true
    }

    /// Try to restore the last session from disk. Returns `true` when at
    /// least one file was reopened (callers can then skip startup FM).
    pub fn try_restore_session(&mut self) -> bool {
        let Some(session) = Session::load_for(&self.session_path, &self.project_root()) else {
            return false;
        };
        if session.files.is_empty() {
            return false;
        }
        self.restore_session(&session)
    }

    /// Command-line `--lang` / `--theme` win over what a restored session says.
    pub fn set_lang(&mut self, lang: Lang) {
        self.catalog.set_lang(lang);
    }

    pub fn set_builtin_theme(&mut self, id: &str) {
        self.apply_theme_selection(id);
    }

    /// Mouse entry point from the event loop. Priority mirrors keyboard
    /// handling: dialog/wiki/grep/diff/menu capture clicks before the
    /// explorer, which captures them before the plain editor.
    pub fn handle_mouse(&mut self, m: MouseEvent) {
        match m.kind {
            // Standard: ScrollUp → earlier content (decrease scroll_y).
            MouseEventKind::ScrollUp => {
                self.mouse_scroll(-3);
                return;
            }
            MouseEventKind::ScrollDown => {
                self.mouse_scroll(3);
                return;
            }
            _ => {}
        }

        match m.kind {
            MouseEventKind::Down(MouseButton::Left) => self.mouse_down(m.column, m.row),
            MouseEventKind::Drag(MouseButton::Left) => self.mouse_drag(m.column, m.row),
            MouseEventKind::Up(MouseButton::Left) => {
                self.mouse_selecting = false;
                self.dragging_split = false;
            }
            _ => {}
        }
    }

    fn mouse_scroll(&mut self, delta: isize) {
        if self.symbols.open {
            self.symbols.move_by(delta);
            return;
        }
        if self.help.open {
            self.help.scroll_by(delta);
            return;
        }
        if self.dialog.open {
            if let Some(DialogKind::PickList | DialogKind::ThemeEdit) = self.dialog.kind {
                // Same list-wheel invert as Lotus menu (editor scroll stays standard).
                if delta < 0 {
                    self.dialog.list_move_by(1);
                } else {
                    self.dialog.list_move_by(-1);
                }
            }
            return;
        }
        if self.menu.open {
            // up_n/down_n take item *count* (same as ↑↓), not wheel delta.
            // Wheel direction is opposite to editor scroll_y: ScrollUp → later items
            // (matches trackpad natural feel for discrete list selection).
            let n = self.current_menu_entries().len();
            if delta < 0 {
                self.menu.down_n(n);
            } else {
                self.menu.up_n(n);
            }
            return;
        }
        if self.wiki.open {
            if delta < 0 {
                for _ in 0..(-delta) {
                    self.wiki.move_up();
                }
            } else {
                for _ in 0..delta {
                    self.wiki.move_down();
                }
            }
            return;
        }
        if self.grep.open {
            if delta < 0 {
                for _ in 0..(-delta) {
                    self.grep.move_up();
                }
            } else {
                for _ in 0..delta {
                    self.grep.move_down();
                }
            }
            return;
        }
        if self.diff.open {
            self.diff.scroll_by(delta);
            return;
        }
        if self.explorer.open {
            if self.explorer.preview.open && self.explorer.right_focused {
                self.preview_scroll(delta);
            } else if self.explorer.preview.open && !self.explorer.right_focused {
                // Left panel focused: wheel browses the tree; refresh QL if open.
                if delta < 0 {
                    for _ in 0..(-delta) {
                        self.explorer.move_up();
                    }
                } else {
                    for _ in 0..delta {
                        self.explorer.move_down();
                    }
                }
                self.explorer.refresh_preview_if_open();
            } else if delta < 0 {
                for _ in 0..(-delta) {
                    self.explorer.move_up();
                }
            } else {
                for _ in 0..delta {
                    self.explorer.move_down();
                }
            }
            return;
        }
        // Editor / MD / hex: wheel scrolls the viewport freely (caret may leave the screen).
        self.viewport_follow_cursor = false;
        let max = self.max_scroll_y(self.last_view_h, self.last_text_w);
        if delta < 0 {
            self.scroll_y = self.scroll_y.saturating_sub((-delta) as usize);
        } else {
            self.scroll_y = (self.scroll_y + delta as usize).min(max);
        }
    }

    fn mouse_down(&mut self, col: u16, row: u16) {
        // F-key strip: click runs the F1–F10 action shown on the bar.
        if point_in_rect(col, row, self.layout_fkeys) {
            self.mouse_fkey(col);
            return;
        }
        // Menu bar strip always wins (even over an open dropdown).
        if point_in_rect(col, row, self.layout_menu) {
            // A question left behind would be answered for another document.
            if self.dialog.open {
                self.cancel_dialog();
            }
            self.symbols.close();
            let close =
                close_button_range(&self.catalog, self.layout_menu.x, self.layout_menu.width);
            if close.is_some_and(|(x0, x1)| col >= x0 && col < x1) {
                self.menu.close();
                self.help.close();
                self.dispatch(Action::CloseDocument);
                return;
            }
            let ranges =
                menu_title_hit_ranges(&self.catalog, self.layout_menu.x, self.layout_menu.width);
            let idx = ranges
                .iter()
                .find(|(_, x0, x1)| col >= *x0 && col < *x1)
                .map(|(i, _, _)| *i)
                .unwrap_or_else(|| {
                    // Click on separator / padding → nearest title.
                    ranges
                        .iter()
                        .min_by_key(|(_, x0, x1)| {
                            let mid = (*x0 as i32 + *x1 as i32) / 2;
                            (col as i32 - mid).unsigned_abs()
                        })
                        .map(|(i, _, _)| *i)
                        .unwrap_or(0)
                });
            self.menu.open = true;
            self.menu.menu_idx = idx;
            self.menu.item_idx = 0;
            return;
        }
        if self.menu.open {
            if let Some(idx) = self.dropdown_item_at(col, row) {
                self.menu.item_idx = idx;
                let entries = self.current_menu_entries();
                if let Some(entry) = entries.get(idx).cloned() {
                    self.menu.close();
                    self.dispatch_menu_entry(&entry);
                }
            } else {
                self.menu.close();
            }
            return;
        }
        // Modal priority: help → dialog → wiki → grep → diff → explorer → editor.
        if self.help.open {
            return;
        }
        if self.dialog.open {
            self.handle_dialog_click(col, row);
            return;
        }
        if self.symbols.open {
            // A click picks a row; outside the frame it closes the list.
            if let Some(index) = self.symbols.item_at(self.layout_editor, col, row) {
                self.symbols.cursor = index;
                self.insert_symbol();
            } else if !point_in_rect(col, row, SymbolPicker::rect(self.layout_editor)) {
                self.symbols.close();
            }
            return;
        }
        if self.wiki.open || self.grep.open || self.diff.open {
            return;
        }
        if self.explorer.open {
            self.handle_explorer_click(col, row);
            return;
        }
        if self.md_render_view || self.hex_mode {
            return;
        }
        if point_in_rect(col, row, self.layout_editor) {
            self.mouse_place_cursor(col, row, true);
            self.mouse_selecting = true;
        }
    }

    fn mouse_drag(&mut self, col: u16, row: u16) {
        if self.symbols.open {
            return;
        }
        if self.dragging_split && self.explorer.open {
            let area = self.layout_editor;
            let width = area.width.max(1) as f32;
            let rel = col.saturating_sub(area.x) as f32;
            self.explorer_split = (rel / width).clamp(0.2, 0.8);
            return;
        }
        if !self.mouse_selecting || self.md_render_view || self.hex_mode {
            return;
        }
        if !point_in_rect(col, row, self.layout_editor) {
            return;
        }
        self.mouse_place_cursor(col, row, false);
    }

    /// Map screen cell → logical (line, col), respecting soft-wrap / scroll_x.
    fn mouse_place_cursor(&mut self, col: u16, row: u16, clear_sel: bool) {
        self.viewport_follow_cursor = true;
        let gw = crate::gutter::gutter_width(self.doc());
        let row_off = row.saturating_sub(self.layout_editor.y) as usize;
        let col_off = col.saturating_sub(self.layout_editor.x).saturating_sub(gw) as usize;
        let tw = self.layout_editor.width.saturating_sub(gw) as usize;
        let soft = self.user_config.soft_wrap;
        let rows = build_visual_rows(self.doc(), tw.max(1), soft);
        let vidx = self.scroll_y + row_off;
        let (line, char_col) = if let Some(vr) = rows.get(vidx) {
            let cell = if vr.pan {
                self.scroll_x + col_off
            } else {
                col_off
            };
            let text = line_display(self.doc(), vr.line);
            let row = text
                .chars()
                .skip(vr.start_col)
                .take(vr.end_col.saturating_sub(vr.start_col));
            (vr.line, vr.start_col + col_at_cell(row, cell))
        } else {
            (self.scroll_y + row_off, col_off)
        };
        self.doc_mut().clear_extra_carets();
        self.doc_mut().set_line_char_col(line, char_col);
        if clear_sel {
            self.doc_mut().clear_selection();
            self.doc_mut().extend_selection_to_cursor();
        } else {
            self.doc_mut().extend_selection_to_cursor();
        }
    }

    /// Hit-test the open Lotus dropdown (mirrors `MenuDropdown`'s layout math).
    fn dropdown_item_at(&self, col: u16, row: u16) -> Option<usize> {
        let entries = self.current_menu_entries();
        let checks = self.menu_checks();
        let drop = dropdown_rect(
            self.layout_editor,
            self.menu.menu_idx,
            &entries,
            &self.catalog,
            &checks,
            self.layout_menu.x,
            self.layout_menu.width,
        );
        if col < drop.x || col >= drop.right() || row <= drop.y || row >= drop.bottom() - 1 {
            return None;
        }
        let idx = (row - drop.y - 1) as usize;
        if idx < entries.len() { Some(idx) } else { None }
    }

    /// Click F1–F10 strip using the currently displayed modifier layer.
    fn mouse_fkey(&mut self, col: u16) {
        let cell_w = (self.layout_fkeys.width / 10).max(1);
        let idx = ((col.saturating_sub(self.layout_fkeys.x)) / cell_w).min(9);
        let n = (idx + 1) as u8;
        let mods = match self.hint_layer {
            ModifierLayer::Alt => KeyModifiers::ALT,
            ModifierLayer::Shift => KeyModifiers::SHIFT,
            ModifierLayer::None | ModifierLayer::CtrlK => KeyModifiers::NONE,
        };
        let key = KeyEvent::new(KeyCode::F(n), mods);
        let _ = self.handle_key(key);
    }

    /// Hit-test the dual-panel explorer: divider drag, row click, or
    /// approximate double-click (same cell within ~450ms) to open/expand.
    fn handle_explorer_click(&mut self, col: u16, row: u16) {
        let area = self.layout_editor;
        if area.width < 10 || area.height < 3 {
            return;
        }
        let split = self.explorer_split.clamp(0.2, 0.8);
        let left_w = ((area.width as f32) * split).round() as u16;
        let left_w = left_w.clamp(12, area.width.saturating_sub(12));
        let divider_x = area.x + left_w;
        if col.abs_diff(divider_x) <= 1 {
            self.dragging_split = true;
            return;
        }
        // Right panel click → focus Quick Look / info (wheel scrolls preview).
        if col > divider_x && col < area.right() {
            self.explorer.focus_right();
            return;
        }
        if col < area.x || col >= divider_x {
            return;
        }
        self.explorer.focus_left();
        let list_top = area.y + 1; // top border row
        let list_bottom = area.y + area.height - 1 - 1; // bottom border, footer row
        if row < list_top || row >= list_bottom {
            return;
        }
        let row_idx = self.explorer.scroll() + (row - list_top) as usize;
        let now = Instant::now();
        let is_double = self
            .last_mouse_click
            .map(|(t, r, c)| r == row && c == col && now.duration_since(t).as_millis() < 450)
            .unwrap_or(false);
        self.explorer.set_cursor(row_idx);
        if is_double {
            self.last_mouse_click = None;
            self.explorer_try_open();
        } else {
            self.last_mouse_click = Some((now, row, col));
        }
    }

    pub fn draw(&mut self, frame: &mut ratatui::Frame<'_>) {
        let area = frame.area();
        let chunks = Layout::default()
            .direction(Axis::Vertical)
            .constraints([
                Constraint::Length(1), // menu bar
                Constraint::Min(1),    // editor
                Constraint::Length(1), // status
                Constraint::Length(1), // F1–F10
            ])
            .split(area);

        self.layout_menu = chunks[0];
        self.layout_editor = chunks[1];
        self.layout_status = chunks[2];
        self.layout_fkeys = chunks[3];

        frame.render_widget(Clear, area);
        frame.render_widget(
            MenuBar {
                theme: &self.theme,
                catalog: &self.catalog,
                menu: &self.menu,
            },
            chunks[0],
        );

        let view_h = chunks[1].height as usize;
        let gw = crate::gutter::gutter_width(self.doc());
        let text_w = chunks[1].width.saturating_sub(gw) as usize;
        self.last_view_h = view_h.max(1);
        self.last_text_w = text_w.max(1);
        if self.md_render_view {
            self.refresh_md_rich_cache();
        }
        // Wheel may leave the caret off-screen; only follow after keyboard/click.
        if self.viewport_follow_cursor {
            self.ensure_cursor_visible(self.last_view_h, self.last_text_w);
        } else {
            self.clamp_scroll_max(self.last_view_h, self.last_text_w);
        }

        // Refresh git markers lazily when path changes / once per draw is fine.
        self.refresh_git_gutter();

        let md_rich = if self.md_render_view && !self.md_rich_cache.is_empty() {
            Some(self.md_rich_cache.as_slice())
        } else {
            None
        };
        let hex = if self.hex_mode {
            Some(self.hex_bytes.as_slice())
        } else {
            None
        };
        frame.render_widget(
            EditorView {
                doc: self.doc(),
                theme: &self.theme,
                highlighter: self.highlighter.as_ref(),
                scroll_y: self.scroll_y,
                scroll_x: self.scroll_x,
                soft_wrap: self.user_config.soft_wrap,
                gutter: &self.gutter,
                md_rich,
                hex,
            },
            chunks[1],
        );

        // Panels first — Lotus dropdown must paint *after* FM/grep/wiki/diff
        // or ExplorerView::Clear wipes the menu (Soft wrap / View looked “missing”).
        {
            let h = chunks[1].height.saturating_sub(1) as usize;
            self.explorer.ensure_visible(h.max(1));
        }
        frame.render_widget(
            ExplorerView {
                explorer: &self.explorer,
                theme: &self.theme,
                catalog: &self.catalog,
                split: self.explorer_split,
                soft_wrap: self.user_config.soft_wrap,
            },
            chunks[1],
        );

        {
            let h = chunks[1].height.saturating_sub(2) as usize;
            self.grep.ensure_visible(h.max(1));
        }
        frame.render_widget(
            GrepView {
                grep: &self.grep,
                theme: &self.theme,
                catalog: &self.catalog,
            },
            chunks[1],
        );

        {
            let h = chunks[1].height.saturating_sub(2) as usize;
            self.wiki.ensure_visible(h.max(1));
        }
        frame.render_widget(
            WikiPanelView {
                panel: &self.wiki,
                theme: &self.theme,
                catalog: &self.catalog,
            },
            chunks[1],
        );

        frame.render_widget(
            DiffView {
                diff: &self.diff,
                theme: &self.theme,
                catalog: &self.catalog,
            },
            chunks[1],
        );

        let menu_checks = self.menu_checks();
        let menu_rows = self.current_menu_entries();
        self.menu.clamp_item(menu_rows.len());
        frame.render_widget(
            MenuDropdown {
                theme: &self.theme,
                catalog: &self.catalog,
                menu: &self.menu,
                checks: &menu_checks,
                entries: &menu_rows,
                menu_bar_x: self.layout_menu.x,
                menu_bar_width: self.layout_menu.width,
            },
            chunks[1],
        );

        frame.render_widget(
            DialogView {
                dialog: &self.dialog,
                theme: &self.theme,
                catalog: &self.catalog,
            },
            chunks[1],
        );

        frame.render_widget(
            SymbolView {
                picker: &self.symbols,
                theme: &self.theme,
                catalog: &self.catalog,
            },
            chunks[1],
        );

        frame.render_widget(
            HelpView {
                help: &self.help,
                theme: &self.theme,
                catalog: &self.catalog,
            },
            chunks[1],
        );

        let modal = self.menu.open
            || self.explorer.open
            || self.dialog.open
            || self.help.open
            || self.grep.open
            || self.wiki.open
            || self.diff.open
            || self.symbols.open
            || self.md_render_view
            || self.hex_mode;
        if !modal {
            let gw = crate::gutter::gutter_width(self.doc());
            let tw = chunks[1].width.saturating_sub(gw) as usize;
            let (line, col) = self.doc().cursor_line_char_col();
            let rows = build_visual_rows(self.doc(), tw.max(1), self.user_config.soft_wrap);
            let vrow = visual_row_index(&rows, line, col);
            let cursor_y = chunks[1].y + (vrow.saturating_sub(self.scroll_y)) as u16;
            let col_in_row = match rows.get(vrow) {
                Some(r) if r.pan => {
                    cells_between(self.doc(), line, 0, col).saturating_sub(self.scroll_x)
                }
                Some(r) => cells_between(self.doc(), line, r.start_col, col),
                None => col,
            };
            let cursor_x = chunks[1].x + gw + col_in_row as u16;
            if cursor_y < chunks[1].bottom() && cursor_x < chunks[1].right() {
                frame.set_cursor_position((cursor_x, cursor_y));
            }
        }

        let status_text_extra = self.status_message.clone();
        let fm_path = if self.explorer.open {
            self.explorer.current_path()
        } else {
            None
        };
        let fm_entry = if self.explorer.open {
            self.explorer.format_current_status()
        } else {
            None
        };
        frame.render_widget(
            StatusBar {
                doc: self.doc(),
                theme: &self.theme,
                catalog: &self.catalog,
                theme_name: &self.theme_id,
                message: &status_text_extra,
                fm_path: fm_path.as_deref(),
                fm_entry: fm_entry.as_deref(),
                md_render: self.md_render_view && self.doc_is_markdown(),
                soft_wrap: self.user_config.soft_wrap,
                win_idx: self.active,
                win_count: self.docs.len(),
            },
            chunks[2],
        );

        frame.render_widget(
            FKeyBar {
                theme: &self.theme,
                catalog: &self.catalog,
                layer: self.hint_layer,
                file_manager: self.explorer.open,
                keymap_profile: self.user_config.keymap,
            },
            chunks[3],
        );
    }
}

pub fn run(mut app: App) -> io::Result<()> {
    let stop = termination_flag()?;
    restore_terminal_on_panic();
    app.offer_recovery();

    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let result = panic::catch_unwind(AssertUnwindSafe(|| {
        event_loop(&mut terminal, &mut app, &stop)
    }));
    let result = match result {
        Ok(result) => result,
        Err(payload) => {
            app.snapshot_recovery();
            panic::resume_unwind(payload);
        }
    };
    // Lost terminal or a termination signal: keep the unsaved text first.
    if result.is_err() || stop.load(Ordering::Relaxed) {
        app.snapshot_recovery();
    }
    let restored = leave_terminal();
    result.and(restored)
}

/// Give the shell back its terminal: cooked mode, main screen, visible cursor.
fn leave_terminal() -> io::Result<()> {
    disable_raw_mode()?;
    execute!(
        io::stdout(),
        DisableMouseCapture,
        LeaveAlternateScreen,
        Show
    )
}

/// Print panic messages on a usable screen. Only the UI thread owns the terminal.
fn restore_terminal_on_panic() {
    let ui_thread = std::thread::current().id();
    let previous = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        if std::thread::current().id() == ui_thread {
            let _ = leave_terminal();
        }
        previous(info);
    }));
}

/// Set when the process is asked to end (closed terminal, `kill`).
fn termination_flag() -> io::Result<Arc<AtomicBool>> {
    let flag = Arc::new(AtomicBool::new(false));
    #[cfg(unix)]
    for signal in [signal_hook::consts::SIGHUP, signal_hook::consts::SIGTERM] {
        signal_hook::flag::register(signal, Arc::clone(&flag))?;
    }
    Ok(flag)
}

fn event_loop(
    terminal: &mut Terminal<CrosstermBackend<Stdout>>,
    app: &mut App,
    stop: &AtomicBool,
) -> io::Result<()> {
    while !stop.load(Ordering::Relaxed) {
        app.poll_background();
        terminal.draw(|f| app.draw(f))?;
        if event::poll(Duration::from_millis(50))? {
            match event::read()? {
                Event::Key(key) if key.kind == KeyEventKind::Press => {
                    // Modifier-only presses still refresh the F-bar layer.
                    if matches!(key.code, KeyCode::Modifier(_) | KeyCode::Null) {
                        app.hint_layer = if app.ctrlk_pending {
                            ModifierLayer::CtrlK
                        } else {
                            ModifierLayer::from_modifiers(key.modifiers)
                        };
                        continue;
                    }
                    match app.handle_key(key) {
                        LoopControl::Quit => break,
                        LoopControl::SuspendShell => {
                            // Never tear down the whole TUI on a resume glitch.
                            if let Err(e) = suspend_and_resume(terminal, app) {
                                app.status_message = format!("shell resume: {e}");
                            }
                        }
                        LoopControl::Continue => {}
                    }
                }
                Event::Key(key) if key.kind == KeyEventKind::Release => {
                    // When Alt/Shift released, snap F-bar back to base (unless Ctrl+K).
                    if !app.ctrlk_pending {
                        app.hint_layer = ModifierLayer::from_modifiers(key.modifiers);
                    }
                }
                Event::Mouse(m) => {
                    app.handle_mouse(m);
                    if app.quit_requested {
                        break;
                    }
                }
                Event::Resize(_, _) => {}
                _ => {}
            }
        }
    }
    Ok(())
}

/// Leave the alternate screen, spawn interactive `$SHELL`, then restore the TUI.
///
/// Order matches FAR/MC-style TUI suspend (and gx-tui / ratatui guidance):
/// leave alt-screen → cooked mode → child → raw mode → enter alt-screen →
/// clear/resize → drain input. Draining **before** raw mode can fail on macOS
/// and used to abort the event loop with the TUI never restored.
fn suspend_and_resume(
    terminal: &mut Terminal<CrosstermBackend<Stdout>>,
    app: &mut App,
) -> io::Result<()> {
    app.snapshot_recovery();
    // 1. Give the real terminal back (alt-screen first, then cooked mode).
    execute!(
        io::stdout(),
        DisableMouseCapture,
        LeaveAlternateScreen,
        Show
    )?;
    io::stdout().flush()?;
    disable_raw_mode()?;
    io::stdout().flush()?;

    // 2. Interactive shell (errors reported after we restore the TUI).
    let cwd = app.shell_cwd();
    let shell_err = crate::suspend::run_interactive_shell(&cwd).err();

    // 3. Always re-acquire the TUI — even if the shell failed.
    enable_raw_mode()?;
    execute!(io::stdout(), EnterAlternateScreen, EnableMouseCapture, Hide)?;
    io::stdout().flush()?;
    terminal.clear()?;
    // Invalidate ratatui's diff buffer so the next draw is a full frame.
    if let Ok(size) = terminal.size() {
        let _ = terminal.resize(Rect {
            x: 0,
            y: 0,
            width: size.width,
            height: size.height,
        });
    }

    // 4. Drop keystrokes typed while the shell was exiting (raw mode is on).
    while event::poll(Duration::from_millis(0)).unwrap_or(false) {
        let _ = event::read();
    }

    app.after_shell_resume();
    if let Some(e) = shell_err {
        app.status_message = format!("shell: {e}");
    }
    Ok(())
}

/// Project root for the buffer at `file` (or for `cwd` without one). Always
/// absolute: walking up a relative `src/main.rs` would end at an empty path.
fn project_root_for(file: Option<&std::path::Path>, cwd: &std::path::Path) -> PathBuf {
    let start = match file.and_then(|f| f.parent()) {
        // `join` keeps an absolute parent as it is.
        Some(parent) => cwd.join(parent),
        None => cwd.to_path_buf(),
    };
    // Drop the trailing separator that joining an empty parent leaves behind.
    detect_project_root(&start.components().collect::<PathBuf>())
}

fn point_in_rect(col: u16, row: u16, rect: Rect) -> bool {
    col >= rect.x && col < rect.right() && row >= rect.y && row < rect.bottom()
}

#[cfg(test)]
mod quit_flow_tests {
    use super::*;

    #[test]
    fn relative_file_arguments_find_an_absolute_project_root() {
        let repo = std::env::temp_dir().join(format!("lexn-root-{}", std::process::id()));
        std::fs::create_dir_all(repo.join(".git")).unwrap();
        std::fs::create_dir_all(repo.join("src")).unwrap();
        for file in ["src/main.rs", "README.md"] {
            let root = project_root_for(Some(std::path::Path::new(file)), &repo);
            assert_eq!(root, repo, "{file}");
        }
        assert_eq!(project_root_for(None, &repo), repo);
        let _ = std::fs::remove_dir_all(&repo);
    }

    #[test]
    fn cancelling_a_question_ends_the_quit_flow() {
        let mut app = App::new(vec![Document::new()], Lang::En, "lexicon-blue");
        app.docs[0].insert("unsaved");
        app.quit_after_save = true;
        app.ask_save_encoding(PathBuf::from("note.lex"), false);
        assert!(app.dialog.open && app.pending.is_some());
        app.cancel_dialog();
        assert!(!app.dialog.open && app.pending.is_none() && !app.quit_after_save);
    }

    #[test]
    fn quitting_asks_before_replacing_a_file_changed_outside() {
        let path = std::env::temp_dir().join(format!("lexn-quit-{}.txt", std::process::id()));
        std::fs::write(&path, "original").unwrap();
        let mut doc = lio::load_path(&path).unwrap();
        doc.insert("mine ");
        let mut app = App::new(vec![doc], Lang::En, "lexicon-blue");
        std::fs::write(&path, "theirs").unwrap();

        assert!(matches!(app.quit_save_all(), LoopControl::Continue));
        assert!(app.dialog.open);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "theirs");

        // Saying yes saves; the session / recovery side effects of quitting are
        // left out by cancelling the quit first.
        app.quit_after_save = false;
        app.dialog.close();
        app.resolve_pending("yes");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "mine original");
        let _ = std::fs::remove_file(&path);
    }
}

#[cfg(test)]
mod box_tests;
#[cfg(test)]
mod close_tests;
#[cfg(test)]
mod symbol_tests;
