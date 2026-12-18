//! Editor text pane, status bar, F1–F10 strip.

use std::path::Path;

use lexn_core::{BoxPen, Document, char_cells, str_cells};
use lexn_highlight::{Highlighter, Theme, ThemeToken, token_at};
use lexn_i18n::Catalog;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Widget};

use crate::file_risk::format_entry_status;
use crate::gutter::{Gutter, GutterState, gutter_width};
use crate::keymap::{ModifierLayer, fkey_fm_label_keys, fkey_label_keys};
use crate::md_preview::{RichLine, rich_to_line};
use crate::paint::{editor_base, theme_style};
use crate::path_shorten::shorten_path;
use crate::soft_wrap::{self, VisualRow, build_visual_rows, line_display};

pub struct EditorView<'a> {
    pub doc: &'a Document,
    pub theme: &'a Theme,
    pub highlighter: &'a dyn Highlighter,
    pub scroll_y: usize,
    /// Horizontal pan when soft-wrap is off.
    pub scroll_x: usize,
    pub soft_wrap: bool,
    pub gutter: &'a GutterState,
    /// When set, paint rendered Markdown instead of source (read-only view).
    pub md_rich: Option<&'a [RichLine]>,
    /// When set, paint a hex+ASCII dump of these bytes instead of source text.
    pub hex: Option<&'a [u8]>,
}

impl Widget for EditorView<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let gw = if self.md_rich.is_some() || self.hex.is_some() {
            0
        } else {
            gutter_width(self.doc).min(area.width)
        };
        let gutter_area = Rect {
            x: area.x,
            y: area.y,
            width: gw,
            height: area.height,
        };
        let text_area = Rect {
            x: area.x + gw,
            y: area.y,
            width: area.width.saturating_sub(gw),
            height: area.height,
        };
        let text_w = text_area.width as usize;

        let visual = if self.md_rich.is_none() && self.hex.is_none() {
            Some(build_visual_rows(self.doc, text_w.max(1), self.soft_wrap))
        } else {
            None
        };

        if let Some(ref rows) = visual {
            Gutter {
                doc: self.doc,
                theme: self.theme,
                scroll_y: self.scroll_y,
                state: self.gutter,
                visual_rows: Some(rows.as_slice()),
                soft_wrap: self.soft_wrap,
            }
            .render(gutter_area, buf);
        }

        let base = editor_base(self.theme);
        for y in text_area.top()..text_area.bottom() {
            for x in text_area.left()..text_area.right() {
                buf[(x, y)].set_style(base);
            }
        }

        if let Some(rich) = self.md_rich {
            paint_md_rich(
                self.theme,
                rich,
                self.scroll_y,
                self.soft_wrap,
                text_area,
                buf,
            );
            return;
        }

        if let Some(bytes) = self.hex {
            const ROW_BYTES: usize = 16;
            let start = self.scroll_y.saturating_mul(ROW_BYTES).min(bytes.len());
            let visible_rows = text_area.height as usize;
            let end = start
                .saturating_add(visible_rows.saturating_mul(ROW_BYTES))
                .min(bytes.len());
            let dump = crate::file_risk::hex_dump_at(&bytes[start..end], start, visible_rows + 1);
            for (row, line) in dump.lines().enumerate() {
                if row as u16 >= text_area.height {
                    break;
                }
                let text: String = line.chars().take(text_area.width as usize).collect();
                buf.set_line(
                    text_area.x,
                    text_area.y + row as u16,
                    &Line::from(Span::styled(text, base)),
                    text_area.width,
                );
            }
            return;
        }

        let rows = visual.unwrap_or_default();
        for row in 0..text_area.height {
            let vidx = self.scroll_y + row as usize;
            let Some(vr) = rows.get(vidx) else {
                break;
            };
            paint_visual_row(
                self.doc,
                self.theme,
                self.highlighter,
                vr,
                if vr.pan { self.scroll_x } else { 0 },
                text_area,
                row,
                buf,
            );
        }
    }
}

fn paint_md_rich(
    theme: &Theme,
    rich: &[RichLine],
    scroll_y: usize,
    soft_wrap: bool,
    text_area: Rect,
    buf: &mut Buffer,
) {
    let width = text_area.width.saturating_sub(1).max(1) as usize;
    // Flatten (source_idx, optional wrap-chunk) into screen rows.
    let mut flat: Vec<(usize, Option<String>)> = Vec::new();
    for (i, line) in rich.iter().enumerate() {
        if soft_wrap {
            let plain = line.plain();
            if line.table || str_cells(&plain) <= width {
                flat.push((i, None));
            } else {
                for chunk in soft_wrap::wrap_plain(&plain, width) {
                    flat.push((i, Some(chunk)));
                }
            }
        } else {
            flat.push((i, None));
        }
    }
    for row in 0..text_area.height {
        let idx = scroll_y + row as usize;
        let Some((src, chunk)) = flat.get(idx) else {
            break;
        };
        let painted = if let Some(text) = chunk {
            Line::from(Span::styled(
                text.clone(),
                theme_style(theme, ThemeToken::Default),
            ))
        } else {
            rich_to_line(theme, &rich[*src])
        };
        buf.set_line(
            text_area.x.saturating_add(1),
            text_area.y + row,
            &painted,
            text_area.width.saturating_sub(1),
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn paint_visual_row(
    doc: &Document,
    theme: &Theme,
    highlighter: &dyn Highlighter,
    vr: &VisualRow,
    scroll_x: usize,
    text_area: Rect,
    row: u16,
    buf: &mut Buffer,
) {
    let line_str = line_display(doc, vr.line);
    let chars: Vec<char> = line_str.chars().collect();
    let Some((start_byte, _)) = doc.line_byte_range(vr.line) else {
        return;
    };
    let hl_spans = if doc.syntax_enabled {
        let end = start_byte + line_str.len();
        highlighter.highlights(start_byte..end)
    } else {
        Vec::new()
    };
    let base = theme_style(theme, ThemeToken::Default);
    let sel_style = theme_style(theme, ThemeToken::Selection);
    let mut spans = Vec::new();
    let width = text_area.width as usize;
    let mut byte = start_byte;
    // Screen cell of the current char, counted from the start of the row.
    let mut cell = 0;
    for (col, ch) in chars.iter().enumerate() {
        let blen = ch.len_utf8();
        if col < vr.start_col {
            byte += blen;
            continue;
        }
        let cells = char_cells(*ch);
        let left = cell;
        cell += cells;
        if col >= vr.end_col || left >= scroll_x + width {
            break;
        }
        if cell <= scroll_x {
            byte += blen;
            continue;
        }
        let syntax_tok = token_at(&hl_spans, byte).unwrap_or(ThemeToken::Default);
        let mut style = if syntax_tok == ThemeToken::Default {
            base
        } else {
            theme_style(theme, syntax_tok)
        };
        for m in doc.markup.overlapping(byte..byte + blen) {
            use lexn_core::MarkupAttr;
            use ratatui::style::Modifier;
            match m.attr {
                MarkupAttr::Bold | MarkupAttr::Font(2) => {
                    style = style.add_modifier(Modifier::BOLD);
                }
                MarkupAttr::Italic | MarkupAttr::Font(1) => {
                    style = style.add_modifier(Modifier::ITALIC);
                }
                MarkupAttr::Font(3) => {
                    style = style
                        .add_modifier(Modifier::BOLD)
                        .add_modifier(Modifier::ITALIC);
                }
                MarkupAttr::Underline => {
                    style = style.add_modifier(Modifier::UNDERLINED);
                }
                MarkupAttr::Subscript | MarkupAttr::Superscript | MarkupAttr::Font(_) => {}
            }
        }
        let selected = doc.is_selected_byte_or_col(byte, vr.line, col);
        // A wide char cut by the left edge leaves blanks, so columns stay aligned.
        let symbol = if left < scroll_x {
            " ".repeat(cell - scroll_x)
        } else if *ch == '\t' {
            " ".to_string()
        } else {
            ch.to_string()
        };
        spans.push(Span::styled(
            symbol,
            if selected { sel_style } else { style },
        ));
        byte += blen;
    }
    let line = Line::from(spans);
    buf.set_line(text_area.x, text_area.y + row, &line, text_area.width);
}

pub struct StatusBar<'a> {
    pub doc: &'a Document,
    pub theme: &'a Theme,
    pub catalog: &'a Catalog,
    pub theme_name: &'a str,
    pub message: &'a str,
    /// When set, paint FAR panel footer instead of editor cursor/gutter chrome.
    pub fm_path: Option<&'a Path>,
    /// Preformatted entry chrome (`mtime · size · perms`); falls back to path-only.
    pub fm_entry: Option<&'a str>,
    /// Markdown rendered-view indicator in the status chrome.
    pub md_render: bool,
    pub soft_wrap: bool,
    /// 0-based active window index / open buffer count (`1/3` in status).
    pub win_idx: usize,
    pub win_count: usize,
}

impl Widget for StatusBar<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let style = theme_style(self.theme, ThemeToken::StatusBar);
        for y in area.top()..area.bottom() {
            for x in area.left()..area.right() {
                let cell = &mut buf[(x, y)];
                cell.set_style(style);
                cell.set_symbol(" ");
            }
        }
        let width = area.width as usize;
        let msg = if self.message.is_empty() {
            String::new()
        } else {
            format!("  │  {}", self.message)
        };
        let wins = if self.win_count > 1 {
            format!("  │  {}/{}", self.win_idx + 1, self.win_count)
        } else {
            String::new()
        };

        let text = if let Some(path) = self.fm_path {
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .or_else(|| path.to_str())
                .unwrap_or(".");
            let entry = self
                .fm_entry
                .map(str::to_string)
                .unwrap_or_else(|| format_entry_status(path));
            let suffix = format!("  │  {entry}  │  {}{wins}{msg}", self.theme_name);
            let name_budget = width.saturating_sub(suffix.chars().count() + 1);
            format!(" {}{suffix}", shorten_path(name, name_budget))
        } else {
            let (line, col) = self.doc.cursor_line_char_col();
            let full_path = self
                .doc
                .path
                .as_ref()
                .map(|p| p.display().to_string())
                .unwrap_or_else(|| "[new]".into());
            let dirty_mark = if self.doc.dirty { "*" } else { "" };
            // File syntax language (rust/markdown/…), not UI locale.
            let lang = if self.doc.language.is_empty() {
                self.catalog.t("status.plain").to_string()
            } else {
                self.doc.language.clone()
            };
            let gutter = if self.doc.gutter_visible { "G" } else { "-" };
            let hl = if self.doc.syntax_enabled { "HL" } else { "--" };
            let block = match self.doc.block_mode.kind {
                lexn_core::SelectionKind::Linear => "lin",
                lexn_core::SelectionKind::Rect => "rect",
            };
            let boxd = match (self.doc.box_draw_mode, self.doc.box_pen) {
                (false, _) => "—",
                (true, BoxPen::Up) => "box",
                (true, BoxPen::Single) => "box ─",
                (true, BoxPen::Double) => "box ═",
                (true, BoxPen::Eraser) => "box ⌫",
            };
            let wrap = if self.soft_wrap { "wrap" } else { "nowrap" };
            let view = if self.md_render {
                format!("  │  {}", self.catalog.t("status.md_view"))
            } else {
                String::new()
            };
            // Fixed chrome first — path fills whatever remains. No UI-locale chip.
            let suffix = format!(
                "  │  {}:{}  │  {lang}  │  {gutter}/{hl}/{block}/{boxd}/{wrap}{view}{wins}  │  {}{msg}",
                line + 1,
                col + 1,
                self.theme_name,
            );
            let path_budget = width
                .saturating_sub(suffix.chars().count())
                .saturating_sub(1 + dirty_mark.len()); // leading space + optional *
            let path = shorten_path(&full_path, path_budget.max(8));
            format!(" {path}{dirty_mark}{suffix}")
        };
        // Clip to width explicitly so we never rely on Paragraph overflow alone.
        let clipped: String = text.chars().take(width).collect();
        Paragraph::new(clipped).style(style).render(area, buf);
    }
}

/// FAR / Lexicon-style F1–F10 hint strip; labels follow [`ModifierLayer`].
pub struct FKeyBar<'a> {
    pub theme: &'a Theme,
    pub catalog: &'a Catalog,
    pub layer: ModifierLayer,
    /// When true, show file-manager labels instead of editor layer.
    pub file_manager: bool,
    pub keymap_profile: crate::config::KeymapProfile,
}

impl Widget for FKeyBar<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        if area.width == 0 || area.height == 0 {
            return;
        }
        let bar_bg = Style::default().bg(Color::Black).fg(Color::White);
        for y in area.top()..area.bottom() {
            for x in area.left()..area.right() {
                let cell = &mut buf[(x, y)];
                cell.set_style(bar_bg);
                cell.set_symbol(" ");
            }
        }
        let keys = if self.file_manager {
            fkey_fm_label_keys()
        } else {
            fkey_label_keys(self.layer, self.keymap_profile)
        };
        let cell_w = (area.width / 10).max(1);
        let key_style = theme_style(self.theme, ThemeToken::StatusBar);
        let label_style = Style::default().fg(Color::White).bg(Color::Black);
        let mut x = area.x;
        for (i, label_key) in keys.iter().enumerate() {
            if x >= area.right() {
                break;
            }
            let n = i + 1;
            let label = self.catalog.t(label_key);
            let chunk = format!("{n}{label}");
            let w = cell_w.min(area.right().saturating_sub(x));
            let num = format!("{n}");
            let rest: String = chunk.chars().skip(num.chars().count()).collect();
            let line = Line::from(vec![
                Span::styled(num, key_style),
                Span::styled(rest, label_style),
            ]);
            buf.set_line(x, area.y, &line, w);
            x = x.saturating_add(cell_w);
        }
    }
}
