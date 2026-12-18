//! Lotus-style top menu (opened with F10 / Esc).

use lexn_highlight::{Theme, ThemeToken};
use lexn_i18n::Catalog;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Modifier;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Paragraph, Widget};

use crate::paint::theme_style;

pub const MENU_IDS: [&str; 7] = [
    "menu.file",
    "menu.edit",
    "menu.text",
    "menu.block",
    "menu.view",
    "menu.window",
    "menu.help",
];

/// Index of the Window top-level menu (open-buffer list lives here).
pub const WINDOW_MENU_IDX: usize = 5;

/// One open buffer row for the Window menu.
#[derive(Debug, Clone)]
pub struct BufferMenuItem {
    pub doc_idx: usize,
    pub title: String,
    pub active: bool,
    pub dirty: bool,
}

/// Resolved dropdown row (static i18n action or buffer switch).
#[derive(Debug, Clone)]
pub enum MenuEntry {
    Action(&'static str),
    Buffer(BufferMenuItem),
}

/// Static items under each top-level menu (Window list is appended dynamically).
pub fn menu_items(menu_idx: usize) -> &'static [&'static str] {
    match menu_idx {
        0 => &[
            "menu.item.explorer",
            "menu.item.open",
            "menu.item.shell",
            "menu.item.save",
            "menu.item.save_as",
            "menu.item.encoding",
            "menu.item.chmod",
            "menu.item.close",
            "menu.item.quit",
        ],
        1 => &[
            "menu.item.undo",
            "menu.item.redo",
            "menu.item.select_all",
            "menu.item.cut",
            "menu.item.copy",
            "menu.item.paste",
        ],
        2 => &[
            "menu.item.search",
            "menu.item.replace",
            "menu.item.goto",
            "menu.item.grep",
            "menu.item.wikilink",
            "menu.item.wiki_panel",
            "menu.item.symbols",
            "menu.item.table_align",
            "menu.item.table_row",
            "menu.item.table_col",
            "menu.item.table_row_del",
            "menu.item.table_col_del",
        ],
        3 => &[
            "menu.item.block_mode",
            "menu.item.box_draw",
            "menu.item.pocket",
            "menu.item.bold",
            "menu.item.italic",
            "menu.item.underline",
            "menu.item.code",
            "menu.item.align_left",
            "menu.item.align_center",
            "menu.item.align_right",
            "menu.item.align_justify",
            "menu.item.reflow",
        ],
        4 => &[
            "menu.item.explorer",
            "menu.item.soft_wrap",
            "menu.item.md_view",
            "menu.item.gutter",
            "menu.item.syntax",
            "menu.item.theme",
            "menu.item.theme_edit",
            "menu.item.hex",
            "menu.item.diff",
            "menu.item.macro_rec",
            "menu.item.macro_play",
            "menu.item.ui_lang",
            "menu.item.keymap",
        ],
        WINDOW_MENU_IDX => &[
            "menu.item.next_win",
            "menu.item.prev_win",
            "menu.item.close",
        ],
        _ => &["menu.item.help", "menu.item.about"],
    }
}

/// Full dropdown rows for `menu_idx` (Window: buffers first, then Next/Prev).
pub fn menu_entries(menu_idx: usize, buffers: &[BufferMenuItem]) -> Vec<MenuEntry> {
    if menu_idx == WINDOW_MENU_IDX {
        let mut rows: Vec<MenuEntry> = buffers.iter().cloned().map(MenuEntry::Buffer).collect();
        for key in menu_items(WINDOW_MENU_IDX) {
            rows.push(MenuEntry::Action(key));
        }
        return rows;
    }
    menu_items(menu_idx)
        .iter()
        .copied()
        .map(MenuEntry::Action)
        .collect()
}

/// Live on/off state for toggleable menu rows (✓ when active).
#[derive(Debug, Clone, Default)]
pub struct MenuChecks {
    pub explorer: bool,
    pub gutter: bool,
    pub syntax: bool,
    pub md_view: bool,
    pub hex: bool,
    pub soft_wrap: bool,
    pub block_rect: bool,
    pub box_draw: bool,
    pub macro_rec: bool,
}

impl MenuChecks {
    /// `Some(true)` = show ✓; `Some(false)` = toggleable but off; `None` = not a toggle.
    pub fn mark(&self, item_key: &str) -> Option<bool> {
        match item_key {
            "menu.item.explorer" => Some(self.explorer),
            "menu.item.gutter" => Some(self.gutter),
            "menu.item.syntax" => Some(self.syntax),
            "menu.item.md_view" => Some(self.md_view),
            "menu.item.hex" => Some(self.hex),
            "menu.item.soft_wrap" => Some(self.soft_wrap),
            "menu.item.block_mode" => Some(self.block_rect),
            "menu.item.box_draw" => Some(self.box_draw),
            "menu.item.macro_rec" => Some(self.macro_rec),
            _ => None,
        }
    }
}

/// Label with optional ✓ activity mark (stable 2-char prefix for toggles).
pub fn menu_item_label(catalog: &Catalog, item_key: &str, checks: &MenuChecks) -> String {
    let text = catalog.t(item_key);
    match checks.mark(item_key) {
        Some(true) => format!("✓ {text}"),
        Some(false) => format!("  {text}"),
        None => text.to_string(),
    }
}

pub fn buffer_menu_label(item: &BufferMenuItem) -> String {
    let mark = if item.active { "✓" } else { " " };
    let dirty = if item.dirty { "*" } else { " " };
    let n = item.doc_idx + 1;
    let title = truncate_chars(&item.title, 28);
    format!("{mark} {n}:{title}{dirty}")
}

pub fn menu_entry_label(catalog: &Catalog, entry: &MenuEntry, checks: &MenuChecks) -> String {
    match entry {
        MenuEntry::Action(key) => menu_item_label(catalog, key, checks),
        MenuEntry::Buffer(b) => buffer_menu_label(b),
    }
}

fn truncate_chars(s: &str, max: usize) -> String {
    let count = s.chars().count();
    if count <= max {
        return s.to_string();
    }
    let keep = max.saturating_sub(1);
    let mut out: String = s.chars().take(keep).collect();
    out.push('…');
    out
}

#[derive(Debug, Clone, Default)]
pub struct LotusMenu {
    pub open: bool,
    pub menu_idx: usize,
    pub item_idx: usize,
}

impl LotusMenu {
    pub fn toggle(&mut self) {
        self.open = !self.open;
        if self.open {
            self.item_idx = 0;
        }
    }

    pub fn close(&mut self) {
        self.open = false;
    }

    pub fn left(&mut self) {
        if self.menu_idx == 0 {
            self.menu_idx = MENU_IDS.len() - 1;
        } else {
            self.menu_idx -= 1;
        }
        self.item_idx = 0;
    }

    pub fn right(&mut self) {
        self.menu_idx = (self.menu_idx + 1) % MENU_IDS.len();
        self.item_idx = 0;
    }

    pub fn up_n(&mut self, n: usize) {
        if n == 0 {
            return;
        }
        if self.item_idx == 0 {
            self.item_idx = n - 1;
        } else {
            self.item_idx -= 1;
        }
    }

    pub fn down_n(&mut self, n: usize) {
        if n == 0 {
            return;
        }
        self.item_idx = (self.item_idx + 1) % n;
    }

    pub fn clamp_item(&mut self, n: usize) {
        if n == 0 {
            self.item_idx = 0;
        } else if self.item_idx >= n {
            self.item_idx = n - 1;
        }
    }

    /// Currently highlighted item i18n key (non-Window menus / static rows).
    pub fn active_item(&self) -> Option<&'static str> {
        menu_items(self.menu_idx).get(self.item_idx).copied()
    }
}

pub struct MenuBar<'a> {
    pub theme: &'a Theme,
    pub catalog: &'a Catalog,
    pub menu: &'a LotusMenu,
}

/// Separator between Lotus titles; shrinks when the strip would overflow.
fn menu_bar_sep(catalog: &Catalog, area_width: u16) -> &'static str {
    let padded: usize = MENU_IDS
        .iter()
        .map(|k| catalog.t(k).chars().count() + 2) // " title "
        .sum();
    let n = MENU_IDS.len().saturating_sub(1);
    if padded + n * 3 <= area_width as usize {
        " │ "
    } else if padded + n <= area_width as usize {
        "│"
    } else {
        "" // last resort: titles abut; still clickable via hit ranges
    }
}

/// Inclusive-exclusive screen X range for each top-level menu title (matches paint).
pub fn menu_title_hit_ranges(
    catalog: &Catalog,
    area_x: u16,
    area_width: u16,
) -> Vec<(usize, u16, u16)> {
    let sep = menu_bar_sep(catalog, area_width);
    let sep_w = sep.chars().count() as u16;
    let mut x = area_x;
    let mut out = Vec::with_capacity(MENU_IDS.len());
    for (i, k) in MENU_IDS.iter().enumerate() {
        if i > 0 {
            x = x.saturating_add(sep_w);
        }
        let label = format!(" {} ", catalog.t(k));
        let w = label.chars().count() as u16;
        out.push((i, x, x.saturating_add(w)));
        x = x.saturating_add(w);
    }
    out
}

/// Clickable "close document" mark at the right end of the menu bar.
const CLOSE_BUTTON: &str = "[×]";

/// Screen X range of the close button; `None` when the titles leave no room.
pub fn close_button_range(catalog: &Catalog, area_x: u16, area_width: u16) -> Option<(u16, u16)> {
    let titles_end = menu_title_hit_ranges(catalog, area_x, area_width)
        .last()
        .map(|(_, _, x1)| *x1)
        .unwrap_or(area_x);
    let x1 = area_x.saturating_add(area_width).saturating_sub(1);
    let x0 = x1.saturating_sub(CLOSE_BUTTON.chars().count() as u16);
    (x0 > titles_end).then_some((x0, x1))
}

/// Left edge X of the dropdown for `menu_idx` (aligned under the title).
pub fn menu_dropdown_x(catalog: &Catalog, area_x: u16, area_width: u16, menu_idx: usize) -> u16 {
    menu_title_hit_ranges(catalog, area_x, area_width)
        .into_iter()
        .find(|(i, _, _)| *i == menu_idx)
        .map(|(_, x0, _)| x0)
        .unwrap_or(area_x)
}

impl Widget for MenuBar<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let normal = theme_style(self.theme, ThemeToken::Menu);
        let selected = theme_style(self.theme, ThemeToken::MenuSelected);
        // Full-width white Lotus strip — never leave blue tail after «Help».
        for y in area.top()..area.bottom() {
            for x in area.left()..area.right() {
                let cell = &mut buf[(x, y)];
                cell.set_style(normal);
                cell.set_symbol(" ");
            }
        }
        let sep = menu_bar_sep(self.catalog, area.width);
        let mut spans = Vec::new();
        for (i, k) in MENU_IDS.iter().enumerate() {
            if i > 0 && !sep.is_empty() {
                spans.push(Span::styled(sep, normal));
            }
            let style = if self.menu.open && i == self.menu.menu_idx {
                selected.add_modifier(Modifier::BOLD)
            } else {
                normal
            };
            spans.push(Span::styled(format!(" {} ", self.catalog.t(k)), style));
        }
        Paragraph::new(Line::from(spans))
            .style(normal)
            .render(area, buf);
        if let Some((x0, _)) = close_button_range(self.catalog, area.x, area.width) {
            buf.set_string(x0, area.y, CLOSE_BUTTON, normal);
        }
    }
}

/// Dropdown under the active menu title.
pub struct MenuDropdown<'a> {
    pub theme: &'a Theme,
    pub catalog: &'a Catalog,
    pub menu: &'a LotusMenu,
    pub checks: &'a MenuChecks,
    pub entries: &'a [MenuEntry],
    /// Absolute X of the menu bar (for title-aligned dropdown).
    pub menu_bar_x: u16,
    /// Full menu-bar width (compact separators match [`MenuBar`] paint).
    pub menu_bar_width: u16,
}

impl Widget for MenuDropdown<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        if !self.menu.open || self.entries.is_empty() {
            return;
        }
        let width = self
            .entries
            .iter()
            .map(|e| {
                menu_entry_label(self.catalog, e, self.checks)
                    .chars()
                    .count()
            })
            .max()
            .unwrap_or(8)
            .max(12) as u16
            + 4;
        let height = (self.entries.len() as u16) + 2;
        // Align under the painted menu title (absolute X from menu bar).
        let x = menu_dropdown_x(
            self.catalog,
            self.menu_bar_x,
            self.menu_bar_width,
            self.menu.menu_idx,
        );
        let drop = Rect {
            x: x.min(area.right().saturating_sub(width)),
            y: area.y,
            width: width.min(area.width),
            height: height.min(area.height),
        };
        Clear.render(drop, buf);
        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(theme_style(self.theme, ThemeToken::Border))
            .style(theme_style(self.theme, ThemeToken::Menu));
        let inner = block.inner(drop);
        block.render(drop, buf);

        let normal = theme_style(self.theme, ThemeToken::Menu);
        let selected = theme_style(self.theme, ThemeToken::MenuSelected);
        for (i, entry) in self.entries.iter().enumerate() {
            if i as u16 >= inner.height {
                break;
            }
            let style = if i == self.menu.item_idx {
                selected
            } else {
                normal
            };
            let label = format!(" {} ", menu_entry_label(self.catalog, entry, self.checks));
            buf.set_line(
                inner.x,
                inner.y + i as u16,
                &Line::from(Span::styled(label, style)),
                inner.width,
            );
        }
    }
}

/// Dropdown geometry for mouse hit-testing (mirrors [`MenuDropdown`] layout).
pub fn dropdown_rect(
    area: Rect,
    menu_idx: usize,
    entries: &[MenuEntry],
    catalog: &Catalog,
    checks: &MenuChecks,
    menu_bar_x: u16,
    menu_bar_width: u16,
) -> Rect {
    let width = entries
        .iter()
        .map(|e| menu_entry_label(catalog, e, checks).chars().count())
        .max()
        .unwrap_or(8)
        .max(12) as u16
        + 4;
    let height = (entries.len() as u16) + 2;
    let x = menu_dropdown_x(catalog, menu_bar_x, menu_bar_width, menu_idx);
    Rect {
        x: x.min(area.right().saturating_sub(width)),
        y: area.y,
        width: width.min(area.width),
        height: height.min(area.height),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lexn_i18n::{Catalog, Lang};

    #[test]
    fn up_down_n_wrap_over_full_menu() {
        let mut m = LotusMenu {
            open: true,
            menu_idx: 4, // View — 13 items
            item_idx: 0,
        };
        let n = menu_items(4).len();
        assert!(n > 3);
        m.down_n(n);
        assert_eq!(m.item_idx, 1);
        for _ in 0..3 {
            m.down_n(n);
        }
        assert_eq!(m.item_idx, 4);
        m.item_idx = n - 1;
        m.down_n(n);
        assert_eq!(m.item_idx, 0);
        m.up_n(n);
        assert_eq!(m.item_idx, n - 1);
    }

    #[test]
    fn check_mark_on_active_toggles() {
        let cat = Catalog::new(Lang::En);
        let on = MenuChecks {
            md_view: true,
            gutter: false,
            ..MenuChecks::default()
        };
        assert!(menu_item_label(&cat, "menu.item.md_view", &on).starts_with('✓'));
        assert!(menu_item_label(&cat, "menu.item.gutter", &on).starts_with("  "));
        assert!(!menu_item_label(&cat, "menu.item.theme", &on).starts_with('✓'));
    }

    #[test]
    fn window_menu_lists_buffers_then_nav() {
        let buffers = vec![
            BufferMenuItem {
                doc_idx: 0,
                title: "a.md".into(),
                active: false,
                dirty: true,
            },
            BufferMenuItem {
                doc_idx: 1,
                title: "b.rs".into(),
                active: true,
                dirty: false,
            },
        ];
        let rows = menu_entries(WINDOW_MENU_IDX, &buffers);
        assert_eq!(rows.len(), 5);
        match &rows[0] {
            MenuEntry::Buffer(b) => {
                assert_eq!(b.title, "a.md");
                assert!(buffer_menu_label(b).contains('*'));
            }
            _ => panic!("expected buffer"),
        }
        match &rows[1] {
            MenuEntry::Buffer(b) => assert!(buffer_menu_label(b).starts_with('✓')),
            _ => panic!("expected active buffer"),
        }
        assert!(matches!(rows[2], MenuEntry::Action("menu.item.next_win")));
        assert!(matches!(rows[3], MenuEntry::Action("menu.item.prev_win")));
        assert!(matches!(rows[4], MenuEntry::Action("menu.item.close")));
    }
}
