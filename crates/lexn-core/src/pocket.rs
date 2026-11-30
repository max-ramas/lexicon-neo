//! Internal Lexicon «карман» — never includes gutter or syntax spans.

use crate::markup::MarkupSpans;

/// Fragment held in the pocket (clipboard analogue).
#[derive(Debug, Clone, Default)]
pub struct Pocket {
    text: String,
    markup: MarkupSpans,
    /// When true, paste as rectangular block.
    pub rectangular: bool,
}

impl Pocket {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn markup(&self) -> &MarkupSpans {
        &self.markup
    }

    pub fn store(&mut self, text: String, markup: MarkupSpans, rectangular: bool) {
        self.text = text;
        self.markup = markup;
        self.rectangular = rectangular;
    }

    pub fn clear(&mut self) {
        self.text.clear();
        self.markup.clear();
        self.rectangular = false;
    }
}
