//! Syntax highlighting backends and color themes for lexn.
//!
//! Style paint stack (top wins): ThemeDefault → Syntax → Markup → Selection.

mod highlighter;
mod theme;
mod tokens;

#[cfg(feature = "tree-sitter")]
mod ts;

#[cfg(any(feature = "lite", test))]
mod lite;

#[cfg(feature = "tree-sitter")]
pub use ts::supported_language;

#[cfg(all(feature = "lite", not(feature = "tree-sitter")))]
pub use lite::supported_language;

#[cfg(not(any(feature = "lite", feature = "tree-sitter")))]
pub fn supported_language(_language: &str) -> bool {
    false
}

#[cfg(feature = "syntect")]
mod syntect_backend;

pub use highlighter::{HighlightSpan, Highlighter, NullHighlighter, TextEdit, create_highlighter};
pub use theme::{BuiltinTheme, ColorSpec, StyleCell, Theme, ThemeError};
pub use tokens::ThemeToken;

/// Map a byte offset to the innermost overlapping highlight token.
pub fn token_at(spans: &[HighlightSpan], byte: usize) -> Option<ThemeToken> {
    spans
        .iter()
        .rev()
        .find(|s| byte >= s.range.start && byte < s.range.end)
        .map(|s| s.token)
}
