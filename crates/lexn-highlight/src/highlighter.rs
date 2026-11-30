//! Highlighter trait: incremental parse, viewport query.

use std::ops::Range;

use crate::tokens::ThemeToken;

/// Byte-range style span produced by a syntax engine (ephemeral).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HighlightSpan {
    pub range: Range<usize>,
    pub token: ThemeToken,
}

/// Incremental text edit notification.
#[derive(Debug, Clone, Copy)]
pub struct TextEdit<'a> {
    pub start_byte: usize,
    pub old_end_byte: usize,
    pub new_end_byte: usize,
    pub new_text: &'a str,
}

/// Syntax engine: full-doc state, viewport highlight queries.
pub trait Highlighter: Send {
    fn language(&self) -> &str;
    fn on_edit(&mut self, edit: TextEdit<'_>);
    fn set_text(&mut self, text: &str);
    fn highlights(&self, byte_range: Range<usize>) -> Vec<HighlightSpan>;
}

/// No-op highlighter (plain text / .lex markup-only mode).
#[derive(Debug, Default)]
pub struct NullHighlighter {
    language: String,
}

impl NullHighlighter {
    pub fn new(language: impl Into<String>) -> Self {
        Self {
            language: language.into(),
        }
    }
}

impl Highlighter for NullHighlighter {
    fn language(&self) -> &str {
        &self.language
    }

    fn on_edit(&mut self, _edit: TextEdit<'_>) {}

    fn set_text(&mut self, _text: &str) {}

    fn highlights(&self, _byte_range: Range<usize>) -> Vec<HighlightSpan> {
        Vec::new()
    }
}

/// Factory: tree-sitter (default feature) → optional syntect → lite → null.
pub fn create_highlighter(language: &str, syntax_enabled: bool) -> Box<dyn Highlighter> {
    if !syntax_enabled || language.is_empty() {
        return Box::new(NullHighlighter::new(language));
    }

    #[cfg(feature = "tree-sitter")]
    {
        if let Some(hl) = crate::ts::TreeSitterHighlighter::new(language) {
            return Box::new(hl);
        }
    }

    #[cfg(feature = "syntect")]
    {
        if let Some(hl) = crate::syntect_backend::SyntectHighlighter::new(language) {
            return Box::new(hl);
        }
    }

    #[cfg(feature = "lite")]
    {
        if let Some(hl) = crate::lite::LiteHighlighter::new(language) {
            return Box::new(hl);
        }
    }

    Box::new(NullHighlighter::new(language))
}
