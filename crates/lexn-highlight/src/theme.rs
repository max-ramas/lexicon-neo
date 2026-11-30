//! Color themes: built-ins + JSON user themes.

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::tokens::ThemeToken;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ColorSpec {
    Reset,
    Black,
    Red,
    Green,
    Yellow,
    Blue,
    Magenta,
    Cyan,
    White,
    BrightBlack,
    BrightRed,
    BrightGreen,
    BrightYellow,
    BrightBlue,
    BrightMagenta,
    BrightCyan,
    BrightWhite,
    /// Truecolor RGB.
    Rgb(u8, u8, u8),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Theme {
    pub name: String,
    pub background: ColorSpec,
    pub foreground: ColorSpec,
    pub styles: HashMap<ThemeToken, StyleCell>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct StyleCell {
    pub fg: Option<ColorSpec>,
    pub bg: Option<ColorSpec>,
    #[serde(default)]
    pub bold: bool,
    #[serde(default)]
    pub italic: bool,
    #[serde(default)]
    pub underline: bool,
}

impl StyleCell {
    pub fn fg(color: ColorSpec) -> Self {
        Self {
            fg: Some(color),
            bg: None,
            bold: false,
            italic: false,
            underline: false,
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ThemeError {
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("parse: {0}")]
    Parse(#[from] serde_json::Error),
    #[error("unknown built-in theme: {0}")]
    UnknownBuiltin(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuiltinTheme {
    LexiconBlue,
    HelixDark,
    SolarizedDark,
    SolarizedLight,
    GruvboxDark,
    CatppuccinMocha,
    Nord,
}

impl BuiltinTheme {
    pub fn all() -> &'static [BuiltinTheme] {
        &[
            Self::LexiconBlue,
            Self::HelixDark,
            Self::SolarizedDark,
            Self::SolarizedLight,
            Self::GruvboxDark,
            Self::CatppuccinMocha,
            Self::Nord,
        ]
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::LexiconBlue => "lexicon-blue",
            Self::HelixDark => "helix-dark",
            Self::SolarizedDark => "solarized-dark",
            Self::SolarizedLight => "solarized-light",
            Self::GruvboxDark => "gruvbox-dark",
            Self::CatppuccinMocha => "catppuccin-mocha",
            Self::Nord => "nord",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        Self::all()
            .iter()
            .copied()
            .find(|t| t.id() == name || name.eq_ignore_ascii_case(&format!("{t:?}")))
    }
}

impl Theme {
    pub fn builtin(kind: BuiltinTheme) -> Self {
        match kind {
            BuiltinTheme::LexiconBlue => lexicon_blue(),
            BuiltinTheme::HelixDark => helix_dark(),
            BuiltinTheme::SolarizedDark => solarized_dark(),
            BuiltinTheme::SolarizedLight => solarized_light(),
            BuiltinTheme::GruvboxDark => gruvbox_dark(),
            BuiltinTheme::CatppuccinMocha => catppuccin_mocha(),
            BuiltinTheme::Nord => nord(),
        }
    }

    pub fn load_builtin(name: &str) -> Result<Self, ThemeError> {
        BuiltinTheme::parse(name)
            .map(Self::builtin)
            .ok_or_else(|| ThemeError::UnknownBuiltin(name.to_string()))
    }

    pub fn load_file(path: impl AsRef<Path>) -> Result<Self, ThemeError> {
        let data = fs::read_to_string(path)?;
        Ok(serde_json::from_str(&data)?)
    }

    /// Write theme JSON (pretty) — used by the in-app theme editor.
    pub fn save_file(&self, path: impl AsRef<Path>) -> Result<(), ThemeError> {
        if let Some(parent) = path.as_ref().parent() {
            fs::create_dir_all(parent)?;
        }
        let data = serde_json::to_string_pretty(self)?;
        fs::write(path, data)?;
        Ok(())
    }

    pub fn style(&self, token: ThemeToken) -> StyleCell {
        self.styles.get(&token).copied().unwrap_or(StyleCell {
            fg: Some(self.foreground),
            bg: Some(self.background),
            bold: false,
            italic: false,
            underline: false,
        })
    }
}

fn base_syntax(
    map: &mut HashMap<ThemeToken, StyleCell>,
    keyword: ColorSpec,
    string: ColorSpec,
    comment: ColorSpec,
    function: ColorSpec,
    number: ColorSpec,
) {
    map.insert(
        ThemeToken::Keyword,
        StyleCell {
            fg: Some(keyword),
            bg: None,
            bold: true,
            italic: false,
            underline: false,
        },
    );
    map.insert(ThemeToken::String, StyleCell::fg(string));
    map.insert(
        ThemeToken::Comment,
        StyleCell {
            fg: Some(comment),
            bg: None,
            bold: false,
            italic: true,
            underline: false,
        },
    );
    map.insert(ThemeToken::Function, StyleCell::fg(function));
    map.insert(ThemeToken::Number, StyleCell::fg(number));
    map.insert(ThemeToken::Type, StyleCell::fg(function));
    map.insert(ThemeToken::Operator, StyleCell::fg(keyword));
    map.insert(ThemeToken::Punctuation, StyleCell::fg(ColorSpec::White));
}

fn lexicon_blue() -> Theme {
    // Homage to classic DOS Lexicon / EDIT blue screen.
    let mut styles = HashMap::new();
    styles.insert(ThemeToken::Default, StyleCell::fg(ColorSpec::White));
    styles.insert(
        ThemeToken::Gutter,
        StyleCell {
            fg: Some(ColorSpec::BrightBlue),
            bg: Some(ColorSpec::Blue),
            bold: false,
            italic: false,
            underline: false,
        },
    );
    styles.insert(
        ThemeToken::GutterCurrent,
        StyleCell {
            fg: Some(ColorSpec::BrightYellow),
            bg: Some(ColorSpec::Blue),
            bold: true,
            italic: false,
            underline: false,
        },
    );
    styles.insert(
        ThemeToken::Selection,
        StyleCell {
            fg: Some(ColorSpec::Black),
            bg: Some(ColorSpec::Cyan),
            bold: false,
            italic: false,
            underline: false,
        },
    );
    styles.insert(
        ThemeToken::StatusBar,
        StyleCell {
            fg: Some(ColorSpec::Black),
            bg: Some(ColorSpec::Cyan),
            bold: false,
            italic: false,
            underline: false,
        },
    );
    styles.insert(
        ThemeToken::Menu,
        StyleCell {
            fg: Some(ColorSpec::Black),
            bg: Some(ColorSpec::White),
            bold: false,
            italic: false,
            underline: false,
        },
    );
    styles.insert(
        ThemeToken::MenuSelected,
        StyleCell {
            fg: Some(ColorSpec::White),
            bg: Some(ColorSpec::Blue),
            bold: true,
            italic: false,
            underline: false,
        },
    );
    styles.insert(ThemeToken::Border, StyleCell::fg(ColorSpec::Cyan));
    base_syntax(
        &mut styles,
        ColorSpec::Yellow,
        ColorSpec::BrightGreen,
        ColorSpec::BrightBlack,
        ColorSpec::BrightCyan,
        ColorSpec::BrightMagenta,
    );
    Theme {
        name: "lexicon-blue".into(),
        background: ColorSpec::Blue,
        foreground: ColorSpec::White,
        styles,
    }
}

fn helix_dark() -> Theme {
    let mut styles = HashMap::new();
    styles.insert(
        ThemeToken::Default,
        StyleCell::fg(ColorSpec::Rgb(0xc8, 0xc8, 0xc8)),
    );
    styles.insert(
        ThemeToken::Gutter,
        StyleCell {
            fg: Some(ColorSpec::Rgb(0x60, 0x60, 0x60)),
            bg: Some(ColorSpec::Rgb(0x10, 0x10, 0x10)),
            bold: false,
            italic: false,
            underline: false,
        },
    );
    styles.insert(
        ThemeToken::GutterCurrent,
        StyleCell {
            fg: Some(ColorSpec::Rgb(0xc8, 0xc8, 0xc8)),
            bg: Some(ColorSpec::Rgb(0x10, 0x10, 0x10)),
            bold: true,
            italic: false,
            underline: false,
        },
    );
    styles.insert(
        ThemeToken::Selection,
        StyleCell {
            fg: None,
            bg: Some(ColorSpec::Rgb(0x2a, 0x3a, 0x5c)),
            bold: false,
            italic: false,
            underline: false,
        },
    );
    styles.insert(
        ThemeToken::StatusBar,
        StyleCell {
            fg: Some(ColorSpec::Rgb(0xc8, 0xc8, 0xc8)),
            bg: Some(ColorSpec::Rgb(0x20, 0x20, 0x20)),
            bold: false,
            italic: false,
            underline: false,
        },
    );
    styles.insert(
        ThemeToken::Menu,
        StyleCell {
            fg: Some(ColorSpec::Rgb(0xc8, 0xc8, 0xc8)),
            bg: Some(ColorSpec::Rgb(0x20, 0x20, 0x20)),
            bold: false,
            italic: false,
            underline: false,
        },
    );
    styles.insert(
        ThemeToken::MenuSelected,
        StyleCell {
            fg: Some(ColorSpec::Rgb(0x10, 0x10, 0x10)),
            bg: Some(ColorSpec::Rgb(0x80, 0xa0, 0xff)),
            bold: true,
            italic: false,
            underline: false,
        },
    );
    base_syntax(
        &mut styles,
        ColorSpec::Rgb(0xee, 0x86, 0x86),
        ColorSpec::Rgb(0xc3, 0xe8, 0x8d),
        ColorSpec::Rgb(0x6c, 0x6c, 0x6c),
        ColorSpec::Rgb(0x82, 0xaa, 0xff),
        ColorSpec::Rgb(0xf7, 0x8c, 0x6c),
    );
    Theme {
        name: "helix-dark".into(),
        background: ColorSpec::Rgb(0x10, 0x10, 0x10),
        foreground: ColorSpec::Rgb(0xc8, 0xc8, 0xc8),
        styles,
    }
}

fn solarized_dark() -> Theme {
    themed(ThemePalette {
        name: "solarized-dark",
        bg: ColorSpec::Rgb(0x00, 0x2b, 0x36),
        fg: ColorSpec::Rgb(0x83, 0x94, 0x96),
        keyword: ColorSpec::Rgb(0xcb, 0x4b, 0x16),
        string: ColorSpec::Rgb(0x2a, 0xa1, 0x98),
        comment: ColorSpec::Rgb(0x58, 0x6e, 0x75),
        function: ColorSpec::Rgb(0x26, 0x8b, 0xd2),
        number: ColorSpec::Rgb(0xd3, 0x36, 0x82),
    })
}

fn solarized_light() -> Theme {
    themed(ThemePalette {
        name: "solarized-light",
        bg: ColorSpec::Rgb(0xfd, 0xf6, 0xe3),
        fg: ColorSpec::Rgb(0x65, 0x7b, 0x83),
        keyword: ColorSpec::Rgb(0xcb, 0x4b, 0x16),
        string: ColorSpec::Rgb(0x2a, 0xa1, 0x98),
        comment: ColorSpec::Rgb(0x93, 0xa1, 0xa1),
        function: ColorSpec::Rgb(0x26, 0x8b, 0xd2),
        number: ColorSpec::Rgb(0xd3, 0x36, 0x82),
    })
}

fn gruvbox_dark() -> Theme {
    themed(ThemePalette {
        name: "gruvbox-dark",
        bg: ColorSpec::Rgb(0x28, 0x28, 0x28),
        fg: ColorSpec::Rgb(0xeb, 0xdb, 0xb2),
        keyword: ColorSpec::Rgb(0xfb, 0x49, 0x34),
        string: ColorSpec::Rgb(0xb8, 0xbb, 0x26),
        comment: ColorSpec::Rgb(0x92, 0x83, 0x74),
        function: ColorSpec::Rgb(0x83, 0xa5, 0x98),
        number: ColorSpec::Rgb(0xd3, 0x86, 0x9b),
    })
}

fn catppuccin_mocha() -> Theme {
    themed(ThemePalette {
        name: "catppuccin-mocha",
        bg: ColorSpec::Rgb(0x1e, 0x1e, 0x2e),
        fg: ColorSpec::Rgb(0xcd, 0xd6, 0xf4),
        keyword: ColorSpec::Rgb(0xcb, 0xa6, 0xf7),
        string: ColorSpec::Rgb(0xa6, 0xe3, 0xa1),
        comment: ColorSpec::Rgb(0x6c, 0x70, 0x86),
        function: ColorSpec::Rgb(0x89, 0xb4, 0xfa),
        number: ColorSpec::Rgb(0xfa, 0xb3, 0x87),
    })
}

fn nord() -> Theme {
    themed(ThemePalette {
        name: "nord",
        bg: ColorSpec::Rgb(0x2e, 0x34, 0x40),
        fg: ColorSpec::Rgb(0xd8, 0xde, 0xe9),
        keyword: ColorSpec::Rgb(0x81, 0xa1, 0xc1),
        string: ColorSpec::Rgb(0xa3, 0xbe, 0x8c),
        comment: ColorSpec::Rgb(0x61, 0x6e, 0x88),
        function: ColorSpec::Rgb(0x88, 0xc0, 0xd0),
        number: ColorSpec::Rgb(0xb4, 0x8e, 0xad),
    })
}

struct ThemePalette {
    name: &'static str,
    bg: ColorSpec,
    fg: ColorSpec,
    keyword: ColorSpec,
    string: ColorSpec,
    comment: ColorSpec,
    function: ColorSpec,
    number: ColorSpec,
}

fn themed(p: ThemePalette) -> Theme {
    let ThemePalette {
        name,
        bg,
        fg,
        keyword,
        string,
        comment,
        function,
        number,
    } = p;
    let mut styles = HashMap::new();
    styles.insert(ThemeToken::Default, StyleCell::fg(fg));
    styles.insert(
        ThemeToken::Gutter,
        StyleCell {
            fg: Some(comment),
            bg: Some(bg),
            bold: false,
            italic: false,
            underline: false,
        },
    );
    styles.insert(
        ThemeToken::GutterCurrent,
        StyleCell {
            fg: Some(fg),
            bg: Some(bg),
            bold: true,
            italic: false,
            underline: false,
        },
    );
    styles.insert(
        ThemeToken::Selection,
        StyleCell {
            fg: None,
            bg: Some(ColorSpec::Rgb(0x44, 0x44, 0x66)),
            bold: false,
            italic: false,
            underline: false,
        },
    );
    styles.insert(
        ThemeToken::StatusBar,
        StyleCell {
            fg: Some(bg),
            bg: Some(function),
            bold: false,
            italic: false,
            underline: false,
        },
    );
    styles.insert(
        ThemeToken::Menu,
        StyleCell {
            fg: Some(fg),
            bg: Some(ColorSpec::Rgb(0x3a, 0x3a, 0x4a)),
            bold: false,
            italic: false,
            underline: false,
        },
    );
    styles.insert(
        ThemeToken::MenuSelected,
        StyleCell {
            fg: Some(bg),
            bg: Some(keyword),
            bold: true,
            italic: false,
            underline: false,
        },
    );
    // Borders must stay brighter than comments so dual FM panels contrast on dark themes.
    styles.insert(ThemeToken::Border, StyleCell::fg(function));
    base_syntax(&mut styles, keyword, string, comment, function, number);
    Theme {
        name: name.into(),
        background: bg,
        foreground: fg,
        styles,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtins_load() {
        for b in BuiltinTheme::all() {
            let t = Theme::builtin(*b);
            assert_eq!(t.name, b.id());
            assert!(t.styles.contains_key(&ThemeToken::Keyword));
        }
    }
}
