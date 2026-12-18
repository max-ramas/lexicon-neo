//! Modal input dialogs: find, replace, save-as, goto line, quit confirm.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use lexn_highlight::{ColorSpec, Theme, ThemeToken};
use lexn_i18n::Catalog;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Widget};

use crate::paint::theme_style;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DialogKind {
    Find,
    Replace,
    SaveAs,
    GotoLine,
    /// Dirty-buffer quit: Y save / N discard / Esc cancel.
    QuitConfirm,
    /// Scrollable pick list (`list_items` / `list_cursor`); Enter → value in `input`.
    PickList,
    /// RMS Digital Services About card.
    About,
    /// Interactive theme color editor (slots + palette).
    ThemeEdit,
    /// File mode (chmod): `input` = octal, `replace_with` = path.
    Chmod,
    /// FM copy: `input` = destination path.
    FmCopy,
    /// FM rename/move: `input` = new name or destination path.
    FmRename,
    /// FM mkdir: `input` = directory name (under panel root).
    FmMkDir,
    /// FM delete confirm: Enter deletes; Esc cancels. `input` = count label.
    FmDelete,
}

#[derive(Debug, Clone, Default)]
pub struct Dialog {
    pub open: bool,
    pub kind: Option<DialogKind>,
    /// Primary field (query / path / line number).
    pub input: String,
    /// Secondary field for Replace.
    pub replace_with: String,
    /// 0 = input, 1 = replace_with.
    pub focus: usize,
    /// Last find start for "find next".
    pub last_find_from: usize,
    /// PickList rows: `(value, label)`.
    pub list_items: Vec<(String, String)>,
    pub list_cursor: usize,
    /// Optional title override for PickList (i18n key).
    pub list_title_key: Option<&'static str>,
    /// PickList identity preserved across submit (`lang` / `theme` / …).
    pub pick_tag: Option<&'static str>,
    /// ThemeEdit: which slot is focused.
    pub theme_slot: usize,
    /// ThemeEdit: working copy name.
    pub theme_edit_name: String,
}

impl Dialog {
    pub fn open_kind(&mut self, kind: DialogKind) {
        self.open = true;
        self.kind = Some(kind);
        self.input.clear();
        self.replace_with.clear();
        self.focus = 0;
        self.last_find_from = 0;
        self.list_items.clear();
        self.list_cursor = 0;
        self.list_title_key = None;
        self.pick_tag = None;
        self.theme_slot = 0;
        self.theme_edit_name.clear();
    }

    /// Open a scalable pick-list modal (languages, themes, …).
    pub fn open_pick_list(
        &mut self,
        title_key: &'static str,
        pick_tag: &'static str,
        items: Vec<(String, String)>,
        selected: usize,
    ) {
        self.open_kind(DialogKind::PickList);
        self.list_title_key = Some(title_key);
        self.pick_tag = Some(pick_tag);
        self.list_cursor = selected.min(items.len().saturating_sub(1));
        self.list_items = items;
    }

    pub fn open_about(&mut self) {
        self.open_kind(DialogKind::About);
    }

    pub fn open_theme_edit(&mut self, name: &str) {
        self.open_kind(DialogKind::ThemeEdit);
        self.theme_edit_name = name.to_string();
        self.theme_slot = 0;
    }

    pub fn close(&mut self) {
        self.open = false;
        self.kind = None;
        self.input.clear();
        self.replace_with.clear();
        self.focus = 0;
        self.list_items.clear();
        self.list_cursor = 0;
        self.list_title_key = None;
        self.pick_tag = None;
        self.theme_slot = 0;
        self.theme_edit_name.clear();
    }

    pub fn title_key(&self) -> &'static str {
        match self.kind {
            Some(DialogKind::Find) => "dialog.find",
            Some(DialogKind::Replace) => "dialog.replace",
            Some(DialogKind::SaveAs) => "dialog.save_as",
            Some(DialogKind::GotoLine) => "dialog.goto",
            Some(DialogKind::QuitConfirm) => "dialog.quit_title",
            Some(DialogKind::PickList) => self.list_title_key.unwrap_or("dialog.pick"),
            Some(DialogKind::About) => "about.title",
            Some(DialogKind::ThemeEdit) => "theme_edit.title",
            Some(DialogKind::Chmod) => "dialog.chmod",
            Some(DialogKind::FmCopy) => "dialog.fm_copy",
            Some(DialogKind::FmRename) => "dialog.fm_rename",
            Some(DialogKind::FmMkDir) => "dialog.fm_mkdir",
            Some(DialogKind::FmDelete) => "dialog.fm_delete",
            None => "dialog.prompt",
        }
    }

    /// Attr / chmod: edit octal mode for `path` (pre-filled).
    pub fn open_chmod(&mut self, path: &std::path::Path, octal: &str) {
        self.open_kind(DialogKind::Chmod);
        self.input = octal.to_string();
        self.replace_with = path.display().to_string();
    }

    /// FM path prompt (copy / rename / mkdir) with prefilled `input`.
    pub fn open_fm_input(&mut self, kind: DialogKind, prefill: &str) {
        self.open_kind(kind);
        self.input = prefill.to_string();
    }

    /// FM delete confirmation — Enter confirms.
    pub fn open_fm_delete(&mut self, summary: &str) {
        self.open_kind(DialogKind::FmDelete);
        self.input = summary.to_string();
    }

    fn handle_fm_delete(&mut self, key: KeyEvent) -> Option<DialogSubmit> {
        match key.code {
            KeyCode::Esc | KeyCode::Char('n') | KeyCode::Char('N') => {
                self.close();
                None
            }
            KeyCode::Enter | KeyCode::Char('y') | KeyCode::Char('Y') => {
                let submit = DialogSubmit {
                    kind: DialogKind::FmDelete,
                    input: self.input.clone(),
                    replace_with: String::new(),
                    tag: String::new(),
                };
                self.close();
                Some(submit)
            }
            _ => None,
        }
    }

    pub fn is_quit_confirm(&self) -> bool {
        self.kind == Some(DialogKind::QuitConfirm)
    }

    /// Handle a key while the dialog is open.
    /// Returns `Some(DialogSubmit)` when the user confirms.
    pub fn handle_key(&mut self, key: KeyEvent) -> Option<DialogSubmit> {
        if self.kind == Some(DialogKind::QuitConfirm) {
            return self.handle_quit_confirm(key);
        }
        if self.kind == Some(DialogKind::PickList) {
            return self.handle_pick_list(key);
        }
        if self.kind == Some(DialogKind::About) {
            return self.handle_about(key);
        }
        if self.kind == Some(DialogKind::ThemeEdit) {
            return self.handle_theme_edit(key);
        }
        if self.kind == Some(DialogKind::FmDelete) {
            return self.handle_fm_delete(key);
        }

        match key.code {
            KeyCode::Esc => {
                self.close();
                None
            }
            KeyCode::Enter => {
                let kind = self.kind?;
                let submit = DialogSubmit {
                    kind,
                    input: self.input.clone(),
                    replace_with: self.replace_with.clone(),
                    tag: String::new(),
                };
                // Keep Find open for repeated Enter = find next.
                if kind != DialogKind::Find {
                    self.close();
                }
                Some(submit)
            }
            KeyCode::Tab | KeyCode::BackTab => {
                if self.kind == Some(DialogKind::Replace) {
                    self.focus = 1 - self.focus;
                }
                None
            }
            KeyCode::Backspace => {
                let field = self.active_mut();
                field.pop();
                None
            }
            KeyCode::Char('u') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.active_mut().clear();
                None
            }
            KeyCode::Char(c)
                if self.kind == Some(DialogKind::Chmod)
                    && (key.modifiers.is_empty() || key.modifiers == KeyModifiers::SHIFT) =>
            {
                // Octal digits only (max 4).
                if matches!(c, '0'..='7') && self.input.len() < 4 {
                    self.input.push(c);
                }
                None
            }
            KeyCode::Char(c)
                if key.modifiers.is_empty() || key.modifiers == KeyModifiers::SHIFT =>
            {
                self.active_mut().push(c);
                None
            }
            _ => None,
        }
    }

    fn handle_pick_list(&mut self, key: KeyEvent) -> Option<DialogSubmit> {
        match key.code {
            KeyCode::Esc => {
                self.close();
                None
            }
            KeyCode::Up | KeyCode::Char('k') => {
                self.list_move_by(-1);
                None
            }
            KeyCode::Down | KeyCode::Char('j') => {
                self.list_move_by(1);
                None
            }
            KeyCode::Home => {
                self.list_cursor = 0;
                None
            }
            KeyCode::End => {
                self.list_cursor = self.list_items.len().saturating_sub(1);
                None
            }
            KeyCode::Enter => self.confirm_pick(),
            // Digit jump 1..9 when few items.
            KeyCode::Char(c) if c.is_ascii_digit() && c != '0' => {
                let idx = (c as u8 - b'1') as usize;
                if idx < self.list_items.len() {
                    self.list_cursor = idx;
                }
                None
            }
            _ => None,
        }
    }

    fn handle_quit_confirm(&mut self, key: KeyEvent) -> Option<DialogSubmit> {
        match key.code {
            KeyCode::Esc => {
                self.close();
                None
            }
            KeyCode::Char('y') | KeyCode::Char('Y') | KeyCode::Enter => {
                self.close();
                Some(DialogSubmit {
                    kind: DialogKind::QuitConfirm,
                    input: "yes".into(),
                    replace_with: String::new(),
                    tag: String::new(),
                })
            }
            KeyCode::Char('n') | KeyCode::Char('N') => {
                self.close();
                Some(DialogSubmit {
                    kind: DialogKind::QuitConfirm,
                    input: "no".into(),
                    replace_with: String::new(),
                    tag: String::new(),
                })
            }
            // Cyrillic mnemonics (ru UI): Д/д = да, Н/н = нет
            KeyCode::Char('д') | KeyCode::Char('Д') => {
                self.close();
                Some(DialogSubmit {
                    kind: DialogKind::QuitConfirm,
                    input: "yes".into(),
                    replace_with: String::new(),
                    tag: String::new(),
                })
            }
            KeyCode::Char('н') | KeyCode::Char('Н') => {
                self.close();
                Some(DialogSubmit {
                    kind: DialogKind::QuitConfirm,
                    input: "no".into(),
                    replace_with: String::new(),
                    tag: String::new(),
                })
            }
            _ => None,
        }
    }

    fn handle_about(&mut self, key: KeyEvent) -> Option<DialogSubmit> {
        match key.code {
            KeyCode::Esc | KeyCode::Enter | KeyCode::Char(' ') => {
                self.close();
                None
            }
            _ => None,
        }
    }

    fn handle_theme_edit(&mut self, key: KeyEvent) -> Option<DialogSubmit> {
        const SLOTS: usize = 10;
        match key.code {
            KeyCode::Esc => {
                self.close();
                None
            }
            KeyCode::Up | KeyCode::Char('k') => {
                if self.theme_slot > 0 {
                    self.theme_slot -= 1;
                }
                None
            }
            KeyCode::Down | KeyCode::Char('j') => {
                if self.theme_slot + 1 < SLOTS {
                    self.theme_slot += 1;
                }
                None
            }
            KeyCode::Left => Some(DialogSubmit {
                kind: DialogKind::ThemeEdit,
                input: "prev".into(),
                replace_with: self.theme_slot.to_string(),
                tag: "theme_edit".into(),
            }),
            KeyCode::Right | KeyCode::Char(' ') => Some(DialogSubmit {
                kind: DialogKind::ThemeEdit,
                input: "next".into(),
                replace_with: self.theme_slot.to_string(),
                tag: "theme_edit".into(),
            }),
            KeyCode::Enter | KeyCode::Char('s') | KeyCode::Char('S') => {
                let name = self.theme_edit_name.clone();
                self.close();
                Some(DialogSubmit {
                    kind: DialogKind::ThemeEdit,
                    input: "save".into(),
                    replace_with: name,
                    tag: "theme_edit".into(),
                })
            }
            _ => None,
        }
    }

    fn active_mut(&mut self) -> &mut String {
        if self.focus == 1 && self.kind == Some(DialogKind::Replace) {
            &mut self.replace_with
        } else {
            &mut self.input
        }
    }

    /// Move PickList / ThemeEdit cursor by `delta` (negative = earlier).
    pub fn list_move_by(&mut self, delta: isize) {
        match self.kind {
            Some(DialogKind::PickList) => {
                if delta < 0 {
                    self.list_cursor = self.list_cursor.saturating_sub((-delta) as usize);
                } else if !self.list_items.is_empty() {
                    let max = self.list_items.len() - 1;
                    self.list_cursor = (self.list_cursor + delta as usize).min(max);
                }
            }
            Some(DialogKind::ThemeEdit) => {
                let max = THEME_EDIT_SLOTS.len().saturating_sub(1);
                if delta < 0 {
                    self.theme_slot = self.theme_slot.saturating_sub((-delta) as usize);
                } else {
                    self.theme_slot = (self.theme_slot + delta as usize).min(max);
                }
            }
            _ => {}
        }
    }

    /// Confirm the highlighted PickList row (same as Enter).
    pub fn confirm_pick(&mut self) -> Option<DialogSubmit> {
        if self.kind != Some(DialogKind::PickList) {
            return None;
        }
        let value = self
            .list_items
            .get(self.list_cursor)
            .map(|(v, _)| v.clone())
            .unwrap_or_default();
        let tag = self.pick_tag.unwrap_or("").to_string();
        self.close();
        Some(DialogSubmit {
            kind: DialogKind::PickList,
            input: value,
            replace_with: String::new(),
            tag,
        })
    }

    /// Click on PickList: first click selects; click on already-selected row confirms.
    pub fn pick_click(&mut self, idx: usize) -> Option<DialogSubmit> {
        if self.kind != Some(DialogKind::PickList) || idx >= self.list_items.len() {
            return None;
        }
        if self.list_cursor == idx {
            return self.confirm_pick();
        }
        self.list_cursor = idx;
        None
    }
}

/// Outer frame of the PickList modal (mirrors [`render_pick_list`]).
pub fn pick_list_rect(area: Rect, item_count: usize) -> Rect {
    let n = item_count.max(1);
    let width = area.width.clamp(28, 48);
    let height = (n as u16)
        .saturating_add(3)
        .clamp(5, area.height.saturating_sub(2).max(5));
    let x = area.x + area.width.saturating_sub(width) / 2;
    let y = area.y + area.height.saturating_sub(height) / 3;
    Rect {
        x,
        y,
        width,
        height,
    }
}

/// Map screen cell → PickList item index (None if outside the list rows).
pub fn pick_list_item_at(area: Rect, dialog: &Dialog, col: u16, row: u16) -> Option<usize> {
    if dialog.kind != Some(DialogKind::PickList) || dialog.list_items.is_empty() {
        return None;
    }
    let rect = pick_list_rect(area, dialog.list_items.len());
    if col < rect.x
        || col >= rect.x.saturating_add(rect.width)
        || row < rect.y
        || row >= rect.y.saturating_add(rect.height)
    {
        return None;
    }
    // Inner content (inside borders); last row is the hint.
    let inner_x = rect.x.saturating_add(1);
    let inner_y = rect.y.saturating_add(1);
    let inner_h = rect.height.saturating_sub(2);
    let list_h = inner_h.saturating_sub(1) as usize;
    if list_h == 0 || col < inner_x || row < inner_y {
        return None;
    }
    let row_off = (row - inner_y) as usize;
    if row_off >= list_h {
        return None; // hint row / border
    }
    let scroll = if dialog.list_cursor >= list_h {
        dialog.list_cursor + 1 - list_h
    } else {
        0
    };
    let idx = scroll + row_off;
    if idx < dialog.list_items.len() {
        Some(idx)
    } else {
        None
    }
}

/// Theme-edit slot under the cursor, if any.
pub fn theme_edit_slot_at(area: Rect, dialog: &Dialog, col: u16, row: u16) -> Option<usize> {
    if dialog.kind != Some(DialogKind::ThemeEdit) {
        return None;
    }
    let width = area.width.clamp(40, 56);
    let height = (THEME_EDIT_SLOTS.len() as u16 + 4).min(area.height.saturating_sub(2).max(12));
    let x = area.x + area.width.saturating_sub(width) / 2;
    let y = area.y + area.height.saturating_sub(height) / 4;
    let rect = Rect {
        x,
        y,
        width,
        height,
    };
    if col < rect.x
        || col >= rect.x.saturating_add(rect.width)
        || row < rect.y
        || row >= rect.y.saturating_add(rect.height)
    {
        return None;
    }
    let inner_y = rect.y.saturating_add(1);
    let inner_bottom = rect.y.saturating_add(rect.height).saturating_sub(1);
    if row < inner_y || row >= inner_bottom.saturating_sub(1) {
        return None; // border / hint
    }
    let idx = (row - inner_y) as usize;
    if idx < THEME_EDIT_SLOTS.len() {
        Some(idx)
    } else {
        None
    }
}

#[derive(Debug, Clone)]
pub struct DialogSubmit {
    pub kind: DialogKind,
    pub input: String,
    pub replace_with: String,
    /// PickList tag (`lang`, `theme`, …).
    pub tag: String,
}

pub struct DialogView<'a> {
    pub dialog: &'a Dialog,
    pub theme: &'a Theme,
    pub catalog: &'a Catalog,
}

impl Widget for DialogView<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        if !self.dialog.open {
            return;
        }

        if self.dialog.kind == Some(DialogKind::QuitConfirm) {
            render_quit_confirm(self.dialog, self.theme, self.catalog, area, buf);
            return;
        }
        if self.dialog.kind == Some(DialogKind::About) {
            render_about(self.theme, self.catalog, area, buf);
            return;
        }
        if self.dialog.kind == Some(DialogKind::ThemeEdit) {
            render_theme_edit(self.dialog, self.theme, self.catalog, area, buf);
            return;
        }
        if self.dialog.kind == Some(DialogKind::PickList) {
            render_pick_list(self.dialog, self.theme, self.catalog, area, buf);
            return;
        }

        let width = area.width.clamp(20, 60);
        let height = match self.dialog.kind {
            Some(DialogKind::Replace | DialogKind::Chmod) => 5,
            Some(DialogKind::FmDelete) => 4,
            _ => 3,
        };
        let x = area.x + area.width.saturating_sub(width) / 2;
        let y = area.y + area.height.saturating_sub(height) / 3;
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

        let title = self.catalog.t(self.dialog.title_key());
        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(border)
            .title(Span::styled(format!(" {title} "), menu))
            .style(menu);
        let inner = block.inner(rect);
        block.render(rect, buf);

        let input_style = if self.dialog.focus == 0 {
            selected
        } else {
            menu
        };
        let line1 = format!("> {}", self.dialog.input);
        buf.set_line(
            inner.x,
            inner.y,
            &Line::from(Span::styled(line1, input_style)),
            inner.width,
        );

        if self.dialog.kind == Some(DialogKind::Replace) && inner.height > 1 {
            let repl_style = if self.dialog.focus == 1 {
                selected
            } else {
                menu
            };
            let line2 = format!("= {}", self.dialog.replace_with);
            buf.set_line(
                inner.x,
                inner.y + 1,
                &Line::from(Span::styled(line2, repl_style)),
                inner.width,
            );
            if inner.height > 2 {
                let hint = self.catalog.t("dialog.replace_hint");
                buf.set_line(
                    inner.x,
                    inner.y + 2,
                    &Line::from(Span::styled(hint, menu)),
                    inner.width,
                );
            }
        } else if self.dialog.kind == Some(DialogKind::Chmod) && inner.height > 1 {
            let path = &self.dialog.replace_with;
            let short: String = path.chars().rev().take(inner.width as usize).collect();
            let short: String = short.chars().rev().collect();
            buf.set_line(
                inner.x,
                inner.y + 1,
                &Line::from(Span::styled(format!(" {short}"), menu)),
                inner.width,
            );
            if inner.height > 2 {
                let hint = self.catalog.t("dialog.chmod_hint");
                buf.set_line(
                    inner.x,
                    inner.y + 2,
                    &Line::from(Span::styled(format!(" {hint}"), menu)),
                    inner.width,
                );
            }
        } else if self.dialog.kind == Some(DialogKind::FmDelete) && inner.height > 1 {
            let hint = self.catalog.t("dialog.fm_delete_hint");
            buf.set_line(
                inner.x,
                inner.y + 1,
                &Line::from(Span::styled(format!(" {hint}"), menu)),
                inner.width,
            );
        } else if inner.height > 1 {
            let hint = self.catalog.t("dialog.hint");
            buf.set_line(
                inner.x,
                inner.y + 1,
                &Line::from(Span::styled(hint, menu)),
                inner.width,
            );
        }
    }
}

/// Slots editable in the theme editor (label key → what to mutate).
pub const THEME_EDIT_SLOTS: &[(&str, ThemeEditTarget)] = &[
    ("theme_edit.bg", ThemeEditTarget::Background),
    ("theme_edit.fg", ThemeEditTarget::Foreground),
    (
        "theme_edit.selection",
        ThemeEditTarget::Token(ThemeToken::Selection),
    ),
    (
        "theme_edit.status",
        ThemeEditTarget::Token(ThemeToken::StatusBar),
    ),
    ("theme_edit.menu", ThemeEditTarget::Token(ThemeToken::Menu)),
    (
        "theme_edit.menu_sel",
        ThemeEditTarget::Token(ThemeToken::MenuSelected),
    ),
    (
        "theme_edit.border",
        ThemeEditTarget::Token(ThemeToken::Border),
    ),
    (
        "theme_edit.keyword",
        ThemeEditTarget::Token(ThemeToken::Keyword),
    ),
    (
        "theme_edit.string",
        ThemeEditTarget::Token(ThemeToken::String),
    ),
    (
        "theme_edit.comment",
        ThemeEditTarget::Token(ThemeToken::Comment),
    ),
];

#[derive(Debug, Clone, Copy)]
pub enum ThemeEditTarget {
    Background,
    Foreground,
    Token(ThemeToken),
}

pub fn theme_palette() -> &'static [ColorSpec] {
    &[
        ColorSpec::Black,
        ColorSpec::Red,
        ColorSpec::Green,
        ColorSpec::Yellow,
        ColorSpec::Blue,
        ColorSpec::Magenta,
        ColorSpec::Cyan,
        ColorSpec::White,
        ColorSpec::BrightBlack,
        ColorSpec::BrightRed,
        ColorSpec::BrightGreen,
        ColorSpec::BrightYellow,
        ColorSpec::BrightBlue,
        ColorSpec::BrightMagenta,
        ColorSpec::BrightCyan,
        ColorSpec::BrightWhite,
    ]
}

pub fn color_name(c: ColorSpec) -> &'static str {
    match c {
        ColorSpec::Black => "black",
        ColorSpec::Red => "red",
        ColorSpec::Green => "green",
        ColorSpec::Yellow => "yellow",
        ColorSpec::Blue => "blue",
        ColorSpec::Magenta => "magenta",
        ColorSpec::Cyan => "cyan",
        ColorSpec::White => "white",
        ColorSpec::BrightBlack => "brightblack",
        ColorSpec::BrightRed => "brightred",
        ColorSpec::BrightGreen => "brightgreen",
        ColorSpec::BrightYellow => "brightyellow",
        ColorSpec::BrightBlue => "brightblue",
        ColorSpec::BrightMagenta => "brightmagenta",
        ColorSpec::BrightCyan => "brightcyan",
        ColorSpec::BrightWhite => "brightwhite",
        ColorSpec::Reset => "reset",
        ColorSpec::Rgb(_, _, _) => "rgb",
    }
}

fn render_theme_edit(
    dialog: &Dialog,
    theme: &Theme,
    catalog: &Catalog,
    area: Rect,
    buf: &mut Buffer,
) {
    let width = area.width.clamp(40, 56);
    let height = (THEME_EDIT_SLOTS.len() as u16 + 4).min(area.height.saturating_sub(2).max(12));
    let x = area.x + area.width.saturating_sub(width) / 2;
    let y = area.y + area.height.saturating_sub(height) / 4;
    let rect = Rect {
        x,
        y,
        width,
        height,
    };
    Clear.render(rect, buf);
    let border = theme_style(theme, ThemeToken::Border);
    let menu = theme_style(theme, ThemeToken::Menu);
    let selected = theme_style(theme, ThemeToken::MenuSelected);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(border)
        .title(Span::styled(
            format!(
                " {} · {} ",
                catalog.t("theme_edit.title"),
                dialog.theme_edit_name
            ),
            selected,
        ))
        .style(menu);
    let inner = block.inner(rect);
    block.render(rect, buf);

    for (i, (key, target)) in THEME_EDIT_SLOTS.iter().enumerate() {
        let y = inner.y + i as u16;
        if y >= inner.bottom().saturating_sub(1) {
            break;
        }
        let color = match target {
            ThemeEditTarget::Background => theme.background,
            ThemeEditTarget::Foreground => theme.foreground,
            ThemeEditTarget::Token(tok) => theme
                .styles
                .get(tok)
                .and_then(|c| c.fg.or(c.bg))
                .unwrap_or(theme.foreground),
        };
        let mark = if i == dialog.theme_slot { "►" } else { " " };
        let line = format!(" {mark} {} = {}", catalog.t(key), color_name(color));
        let style = if i == dialog.theme_slot {
            selected
        } else {
            menu
        };
        buf.set_line(
            inner.x,
            y,
            &Line::from(Span::styled(line, style)),
            inner.width,
        );
    }
    buf.set_line(
        inner.x,
        inner.bottom().saturating_sub(1),
        &Line::from(Span::styled(catalog.t("theme_edit.hint"), menu)),
        inner.width,
    );
}

fn render_about(theme: &Theme, catalog: &Catalog, area: Rect, buf: &mut Buffer) {
    // Compact RMS card — same content family as Switcher / Memory About.
    let width = area.width.clamp(44, 62);
    let height = 16u16.min(area.height.saturating_sub(2).max(12));
    let x = area.x + area.width.saturating_sub(width) / 2;
    let y = area.y + area.height.saturating_sub(height) / 3;
    let rect = Rect {
        x,
        y,
        width,
        height,
    };

    Clear.render(rect, buf);

    let border = theme_style(theme, ThemeToken::Border);
    let menu = theme_style(theme, ThemeToken::Menu);
    let selected = theme_style(theme, ThemeToken::MenuSelected);
    let title = catalog.t("about.title");
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(border)
        .title(Span::styled(format!(" {title} "), selected))
        .style(menu);
    let inner = block.inner(rect);
    block.render(rect, buf);

    let version = env!("CARGO_PKG_VERSION");
    let rows: Vec<(String, bool)> = vec![
        (catalog.t("about.product").to_string(), true),
        (format!("v{version}"), false),
        (String::new(), false),
        (catalog.t("about.tagline").to_string(), false),
        (String::new(), false),
        (catalog.t("about.developer").to_string(), true),
        ("https://rms-ds.com".into(), false),
        ("support@rms-ds.com".into(), false),
        (catalog.t("about.license").to_string(), false),
        (String::new(), false),
        (catalog.t("about.support").to_string(), true),
        ("boosty.to/rmsds · ko-fi.com/maxramas".into(), false),
        (catalog.t("about.hint").to_string(), false),
    ];
    for (i, (text, emph)) in rows.iter().enumerate() {
        let row_y = inner.y + i as u16;
        if row_y >= inner.bottom() {
            break;
        }
        if text.is_empty() {
            continue;
        }
        let style = if *emph { selected } else { menu };
        let pad = format!(" {text}");
        buf.set_line(
            inner.x,
            row_y,
            &Line::from(Span::styled(pad, style)),
            inner.width,
        );
    }
}

fn render_pick_list(
    dialog: &Dialog,
    theme: &Theme,
    catalog: &Catalog,
    area: Rect,
    buf: &mut Buffer,
) {
    let rect = pick_list_rect(area, dialog.list_items.len());

    Clear.render(rect, buf);

    let border = theme_style(theme, ThemeToken::Border);
    let menu = theme_style(theme, ThemeToken::Menu);
    let selected = theme_style(theme, ThemeToken::MenuSelected);
    let title = catalog.t(dialog.title_key());
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(border)
        .title(Span::styled(format!(" {title} "), menu))
        .style(menu);
    let inner = block.inner(rect);
    block.render(rect, buf);

    let list_h = inner.height.saturating_sub(1) as usize;
    let scroll = if dialog.list_cursor >= list_h {
        dialog.list_cursor + 1 - list_h
    } else {
        0
    };
    for row in 0..list_h {
        let idx = scroll + row;
        let y = inner.y + row as u16;
        let Some((value, label)) = dialog.list_items.get(idx) else {
            break;
        };
        let mark = if idx == dialog.list_cursor {
            "►"
        } else {
            " "
        };
        let cur = idx == dialog.list_cursor;
        let line = format!(" {mark} {label}  ({value})");
        buf.set_line(
            inner.x,
            y,
            &Line::from(Span::styled(line, if cur { selected } else { menu })),
            inner.width,
        );
    }
    if inner.height > 0 {
        let hint_y = inner.bottom().saturating_sub(1);
        buf.set_line(
            inner.x,
            hint_y,
            &Line::from(Span::styled(catalog.t("dialog.pick_hint"), menu)),
            inner.width,
        );
    }
}

fn render_quit_confirm(
    dialog: &Dialog,
    theme: &Theme,
    catalog: &Catalog,
    area: Rect,
    buf: &mut Buffer,
) {
    let width = area.width.clamp(40, 64);
    let height = 5;
    let x = area.x + area.width.saturating_sub(width) / 2;
    let y = area.y + area.height.saturating_sub(height) / 3;
    let rect = Rect {
        x,
        y,
        width,
        height,
    };

    Clear.render(rect, buf);

    let border = theme_style(theme, ThemeToken::Border);
    let menu = theme_style(theme, ThemeToken::Menu);
    let selected = theme_style(theme, ThemeToken::MenuSelected);

    let title = catalog.t(dialog.title_key());
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(border)
        .title(Span::styled(format!(" {title} "), selected))
        .style(menu);
    let inner = block.inner(rect);
    block.render(rect, buf);

    let msg = catalog.t("dialog.quit_msg");
    buf.set_line(
        inner.x,
        inner.y,
        &Line::from(Span::styled(msg, menu)),
        inner.width,
    );
    if inner.height > 1 {
        let buttons = catalog.t("dialog.quit_buttons");
        buf.set_line(
            inner.x,
            inner.y + 1,
            &Line::from(Span::styled(buttons, selected)),
            inner.width,
        );
    }
    if inner.height > 2 {
        let hint = catalog.t("dialog.quit_hint");
        buf.set_line(
            inner.x,
            inner.y + 2,
            &Line::from(Span::styled(hint, menu)),
            inner.width,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pick_list_click_select_then_confirm() {
        let mut d = Dialog::default();
        d.open_pick_list(
            "dialog.pick_lang",
            "lang",
            vec![
                ("en".into(), "English".into()),
                ("ru".into(), "Русский".into()),
                ("de".into(), "Deutsch".into()),
            ],
            0,
        );
        assert!(d.pick_click(1).is_none());
        assert_eq!(d.list_cursor, 1);
        let submit = d.pick_click(1).expect("second click confirms");
        assert_eq!(submit.input, "ru");
        assert_eq!(submit.tag, "lang");
        assert!(!d.open);
    }

    #[test]
    fn pick_list_item_at_maps_rows() {
        let mut d = Dialog::default();
        d.open_pick_list(
            "dialog.pick_lang",
            "lang",
            vec![
                ("a".into(), "A".into()),
                ("b".into(), "B".into()),
                ("c".into(), "C".into()),
            ],
            0,
        );
        let area = Rect {
            x: 0,
            y: 0,
            width: 80,
            height: 24,
        };
        let rect = pick_list_rect(area, 3);
        let inner_y = rect.y + 1;
        let mid_x = rect.x + rect.width / 2;
        assert_eq!(pick_list_item_at(area, &d, mid_x, inner_y), Some(0));
        assert_eq!(pick_list_item_at(area, &d, mid_x, inner_y + 1), Some(1));
        assert_eq!(pick_list_item_at(area, &d, 0, 0), None);
    }

    #[test]
    fn list_move_by_clamps() {
        let mut d = Dialog::default();
        d.open_pick_list(
            "dialog.pick",
            "t",
            vec![("0".into(), "0".into()), ("1".into(), "1".into())],
            0,
        );
        d.list_move_by(-1);
        assert_eq!(d.list_cursor, 0);
        d.list_move_by(5);
        assert_eq!(d.list_cursor, 1);
    }
}
