//! Scrollable Help / hotkey reference (F1).

use lexn_highlight::{Theme, ThemeToken};
use lexn_i18n::Catalog;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Widget};

use crate::paint::theme_style;

/// `(chord, i18n description key)`.
pub const HELP_ROWS: &[(&str, &str)] = &[
    ("F1", "help.key.help"),
    ("F2 / Ctrl+E", "help.key.explorer"),
    ("Ctrl+O", "help.key.shell"),
    ("Insert / Ctrl+T", "help.key.fm_mark"),
    ("F5–F8 (FM)", "help.key.fm_ops"),
    ("Ctrl+A (FM)", "help.key.chmod"),
    ("Ctrl+X (FM)", "help.key.chmod_x"),
    ("Space (FM)", "help.key.preview"),
    ("Ctrl+F3 (FM)", "help.key.fm_sort"),
    ("↑↓ / ⌥↑↓ (QL)", "help.key.preview_nav"),
    ("F3", "help.key.save_as"),
    ("F4 / Ctrl+F", "help.key.find"),
    ("F5 / Ctrl+H", "help.key.replace"),
    ("F6 / Ctrl+N", "help.key.windows"),
    ("F7 / F8", "help.key.pocket"),
    ("F8 / Shift+F8", "help.key.paragraph"),
    ("Ctrl+F8", "help.key.paragraph"),
    ("Ctrl+Shift+L/R/J/E", "help.key.align"),
    ("Ctrl/Cmd+B I U", "help.key.markup"),
    ("Ctrl/Cmd+E / Ctrl+`", "help.key.code"),
    ("Tab / Ctrl+I", "help.key.ctrl_i"),
    ("Tab / Shift+Tab", "help.key.table_cells"),
    ("Ctrl+K Tab", "help.key.table_align"),
    ("Ctrl+K ↓ / →", "help.key.table_insert"),
    ("Ctrl+K ⌫ / Del", "help.key.table_delete"),
    ("Alt+F1…F4", "help.key.markup"),
    ("Block menu", "help.key.markup"),
    ("Classic Alt+F6…F8", "help.key.align"),
    ("F9", "help.key.block"),
    ("F10 / Esc", "help.key.menu"),
    ("Alt+1…9 / 0", "help.key.windows"),
    ("Ctrl+N / Ctrl+P", "help.key.windows"),
    ("Alt+F9", "help.key.maximize"),
    ("Ctrl+S", "help.key.save"),
    ("Ctrl+W / [×]", "help.key.close"),
    ("Ctrl+Q", "help.key.quit"),
    ("Ctrl+A", "help.key.select_all"),
    ("Ctrl+C / X / V", "help.key.clipboard"),
    ("Ctrl+Z / Y", "help.key.undo"),
    ("Home / End", "help.key.home_end"),
    ("Ctrl+← / →", "help.key.shift_block"),
    ("Ctrl+G", "help.key.gutter"),
    ("Alt+Z", "help.key.soft_wrap"),
    ("Ctrl+K A", "help.key.chmod"),
    ("Ctrl+K I", "help.key.chmod_x"),
    ("Ctrl+K N", "help.key.encoding"),
    ("Ctrl+K ;", "help.key.symbols"),
    ("Ctrl+K O", "help.key.box_draw"),
    ("Alt(+Shift)+arrows", "help.key.box_arrows"),
    ("Tab (box mode)", "help.key.box_pen"),
    ("Ctrl+K U", "help.key.clear_carets"),
    ("Ctrl+K B", "help.key.block"),
    ("Ctrl+T", "help.key.theme"),
    ("Ctrl+L", "help.key.lang"),
    ("Ctrl+K L", "help.key.keymap"),
    ("Ctrl+J", "help.key.goto"),
    ("Ctrl+R / Ctrl+K F", "help.key.grep"),
    ("Ctrl+] / Ctrl+K W", "help.key.wikilink"),
    ("Ctrl+B", "help.key.wiki_panel"),
    ("Ctrl+K D", "help.key.diff"),
    ("Ctrl+K H", "help.key.hex"),
    ("Ctrl+K M", "help.key.md_view"),
    ("Ctrl+K R / P", "help.key.macro"),
    ("Ctrl+K Y", "help.key.theme_edit"),
    ("Ctrl+Alt+↓", "help.key.multicursor"),
    ("Ctrl+D", "help.key.next_match"),
    ("↑↓ / wheel", "help.key.nav"),
    ("Shift+arrows", "help.key.select"),
    ("Alt+F* / Shift+F*", "help.key.layers"),
    ("Classic F3…", "help.key.classic"),
    ("MD view + markup", "help.key.md_markup"),
];

#[derive(Debug, Clone, Default)]
pub struct HelpOverlay {
    pub open: bool,
    pub scroll: usize,
}

impl HelpOverlay {
    pub fn open(&mut self) {
        self.open = true;
        self.scroll = 0;
    }

    pub fn close(&mut self) {
        self.open = false;
        self.scroll = 0;
    }

    pub fn scroll_by(&mut self, delta: isize) {
        let max = HELP_ROWS.len().saturating_sub(1);
        if delta >= 0 {
            self.scroll = (self.scroll + delta as usize).min(max);
        } else {
            self.scroll = self.scroll.saturating_sub((-delta) as usize);
        }
    }
}

pub struct HelpView<'a> {
    pub help: &'a HelpOverlay,
    pub theme: &'a Theme,
    pub catalog: &'a Catalog,
}

impl Widget for HelpView<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        if !self.help.open || area.width < 24 || area.height < 5 {
            return;
        }
        // Never exceed the parent area (clamp(min,max) can grow past area).
        let width = area.width.min(72).max(40.min(area.width));
        let height = area.height.min(24).max(8.min(area.height));
        let x = area.x + area.width.saturating_sub(width) / 2;
        let y = area.y + area.height.saturating_sub(height) / 4;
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
        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(border)
            .title(Span::styled(
                format!(" {} ", self.catalog.t("help.title")),
                selected,
            ))
            .style(menu);
        let inner = block.inner(rect);
        block.render(rect, buf);

        let list_h = inner.height.saturating_sub(1) as usize;
        for row in 0..list_h {
            let idx = self.help.scroll + row;
            let Some((chord, key)) = HELP_ROWS.get(idx) else {
                break;
            };
            let desc = self.catalog.t(key);
            let line = format!(" {chord:<22} {desc}");
            let text: String = line.chars().take(inner.width as usize).collect();
            buf.set_line(
                inner.x,
                inner.y + row as u16,
                &Line::from(Span::styled(text, menu)),
                inner.width,
            );
        }
        buf.set_line(
            inner.x,
            inner.bottom().saturating_sub(1),
            &Line::from(Span::styled(self.catalog.t("help.hint"), selected)),
            inner.width,
        );
    }
}
