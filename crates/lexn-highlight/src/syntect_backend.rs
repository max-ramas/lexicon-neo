//! Optional syntect backend (configs without tree-sitter grammars).

use std::ops::Range;
use std::sync::OnceLock;

use syntect::easy::HighlightLines;
use syntect::highlighting::{Theme as SynTheme, ThemeSet};
use syntect::parsing::{SyntaxReference, SyntaxSet};

use crate::highlighter::{HighlightSpan, Highlighter, TextEdit};
use crate::tokens::ThemeToken;

fn syntax_set() -> &'static SyntaxSet {
    static SET: OnceLock<SyntaxSet> = OnceLock::new();
    SET.get_or_init(SyntaxSet::load_defaults_newlines)
}

fn theme() -> &'static SynTheme {
    static THEME: OnceLock<SynTheme> = OnceLock::new();
    THEME.get_or_init(|| {
        ThemeSet::load_defaults()
            .themes
            .get("base16-ocean.dark")
            .cloned()
            .unwrap_or_else(|| {
                ThemeSet::load_defaults()
                    .themes
                    .values()
                    .next()
                    .unwrap()
                    .clone()
            })
    })
}

fn find_syntax(language: &str) -> Option<&'static SyntaxReference> {
    let set = syntax_set();
    set.find_syntax_by_name(language)
        .or_else(|| set.find_syntax_by_extension(language))
        .or_else(|| match language {
            "nginx" => set.find_syntax_by_name("Nginx"),
            "dockerfile" | "Docker" => set.find_syntax_by_name("Dockerfile"),
            "ini" | "systemd" => set.find_syntax_by_extension("ini"),
            "yaml" | "yml" => set.find_syntax_by_extension("yaml"),
            _ => None,
        })
}

fn syntect_style_to_token(fg: syntect::highlighting::Color) -> ThemeToken {
    // Coarse mapping from RGB-ish defaults — good enough for optional backend.
    let (r, g, b) = (fg.r, fg.g, fg.b);
    if g > r && g > b && g > 120 {
        ThemeToken::String
    } else if b > r && b > 120 {
        ThemeToken::Function
    } else if r > g && r > 120 {
        ThemeToken::Keyword
    } else if r > 100 && g > 100 && b < 80 {
        ThemeToken::Type
    } else if r < 100 && g < 100 && b < 100 {
        ThemeToken::Comment
    } else {
        ThemeToken::Default
    }
}

pub struct SyntectHighlighter {
    language: String,
    source: String,
}

impl SyntectHighlighter {
    pub fn new(language: &str) -> Option<Self> {
        find_syntax(language)?;
        Some(Self {
            language: language.to_string(),
            source: String::new(),
        })
    }
}

impl Highlighter for SyntectHighlighter {
    fn language(&self) -> &str {
        &self.language
    }

    fn on_edit(&mut self, edit: TextEdit<'_>) {
        let start = edit.start_byte.min(self.source.len());
        let old_end = edit.old_end_byte.min(self.source.len()).max(start);
        let mut new_source = String::new();
        new_source.push_str(&self.source[..start]);
        new_source.push_str(edit.new_text);
        new_source.push_str(&self.source[old_end..]);
        self.source = new_source;
    }

    fn set_text(&mut self, text: &str) {
        self.source = text.to_string();
    }

    fn highlights(&self, byte_range: Range<usize>) -> Vec<HighlightSpan> {
        let Some(syntax) = find_syntax(&self.language) else {
            return Vec::new();
        };
        let mut h = HighlightLines::new(syntax, theme());
        let set = syntax_set();
        let mut out = Vec::new();
        let mut byte = 0usize;
        for line in self.source.split_inclusive('\n') {
            let line_start = byte;
            let line_end = byte + line.len();
            byte = line_end;
            if line_end <= byte_range.start || line_start >= byte_range.end {
                continue;
            }
            let Ok(ranges) = h.highlight_line(line, set) else {
                continue;
            };
            let mut off = line_start;
            for (style, text) in ranges {
                let end = off + text.len();
                if end > byte_range.start && off < byte_range.end {
                    out.push(HighlightSpan {
                        range: off.max(byte_range.start)..end.min(byte_range.end),
                        token: syntect_style_to_token(style.foreground),
                    });
                }
                off = end;
            }
        }
        out
    }
}
