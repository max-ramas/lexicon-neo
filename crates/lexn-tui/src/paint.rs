//! Map lexn-highlight Theme → ratatui Style (composition helpers).

use lexn_highlight::{ColorSpec, StyleCell, Theme, ThemeToken};
use ratatui::style::{Color, Modifier, Style};

pub fn theme_style(theme: &Theme, token: ThemeToken) -> Style {
    cell_to_style(theme, theme.style(token))
}

pub fn cell_to_style(theme: &Theme, cell: StyleCell) -> Style {
    let mut style = Style::default();
    if let Some(fg) = cell.fg {
        style = style.fg(to_color(fg));
    } else {
        style = style.fg(to_color(theme.foreground));
    }
    if let Some(bg) = cell.bg {
        style = style.bg(to_color(bg));
    }
    if cell.bold {
        style = style.add_modifier(Modifier::BOLD);
    }
    if cell.italic {
        style = style.add_modifier(Modifier::ITALIC);
    }
    if cell.underline {
        style = style.add_modifier(Modifier::UNDERLINED);
    }
    style
}

pub fn editor_base(theme: &Theme) -> Style {
    Style::default()
        .fg(to_color(theme.foreground))
        .bg(to_color(theme.background))
}

/// FAR / Norton / Lexicon panel: same blue field as the editor, never white “sidebar”.
pub fn panel_base(theme: &Theme) -> Style {
    editor_base(theme)
}

/// Cursor bar inside a panel (cyan/black like classic status / reverse video).
pub fn panel_cursor(theme: &Theme) -> Style {
    theme_style(theme, ThemeToken::Selection)
}

pub fn panel_border(theme: &Theme) -> Style {
    let mut s = theme_style(theme, ThemeToken::Border);
    s = s.bg(to_color(theme.background));
    s
}

/// Active Commander panel — bold bright border (left / focused).
pub fn panel_border_active(theme: &Theme) -> Style {
    panel_border(theme).add_modifier(Modifier::BOLD)
}

/// Inactive panel — dim Border (not hardcoded gray) so dark themes still contrast.
pub fn panel_border_inactive(theme: &Theme) -> Style {
    panel_border(theme).add_modifier(Modifier::DIM)
}

/// Panel title strip (path): cyan bar, black text — Commander ideology.
pub fn panel_title(theme: &Theme) -> Style {
    theme_style(theme, ThemeToken::StatusBar).add_modifier(Modifier::BOLD)
}

/// Directory names stand out (yellow on blue).
pub fn panel_dir(theme: &Theme) -> Style {
    Style::default()
        .fg(Color::LightYellow)
        .bg(to_color(theme.background))
}

/// Executable files (FAR green + `*` mark in the label).
pub fn panel_exec(theme: &Theme) -> Style {
    Style::default()
        .fg(Color::LightGreen)
        .bg(to_color(theme.background))
}

/// Hidden entries (`.name`) — dim so they don't compete with normal files.
pub fn panel_hidden(theme: &Theme) -> Style {
    Style::default()
        .fg(Color::DarkGray)
        .bg(to_color(theme.background))
}

/// Hidden directory — yellow but dim.
pub fn panel_hidden_dir(theme: &Theme) -> Style {
    panel_dir(theme).add_modifier(Modifier::DIM)
}

/// Hidden executable — green but dim.
pub fn panel_hidden_exec(theme: &Theme) -> Style {
    panel_exec(theme).add_modifier(Modifier::DIM)
}

/// FAR-style marked (Insert) entries — bright yellow on panel blue.
pub fn panel_marked(theme: &Theme) -> Style {
    Style::default()
        .fg(Color::Yellow)
        .bg(to_color(theme.background))
        .add_modifier(Modifier::BOLD)
}

pub(crate) fn to_color(c: ColorSpec) -> Color {
    match c {
        ColorSpec::Reset => Color::Reset,
        ColorSpec::Black => Color::Black,
        ColorSpec::Red => Color::Red,
        ColorSpec::Green => Color::Green,
        ColorSpec::Yellow => Color::Yellow,
        ColorSpec::Blue => Color::Blue,
        ColorSpec::Magenta => Color::Magenta,
        ColorSpec::Cyan => Color::Cyan,
        ColorSpec::White => Color::White,
        ColorSpec::BrightBlack => Color::DarkGray,
        ColorSpec::BrightRed => Color::LightRed,
        ColorSpec::BrightGreen => Color::LightGreen,
        ColorSpec::BrightYellow => Color::LightYellow,
        ColorSpec::BrightBlue => Color::LightBlue,
        ColorSpec::BrightMagenta => Color::LightMagenta,
        ColorSpec::BrightCyan => Color::LightCyan,
        ColorSpec::BrightWhite => Color::Gray,
        ColorSpec::Rgb(r, g, b) => Color::Rgb(r, g, b),
    }
}
