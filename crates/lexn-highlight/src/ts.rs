//! tree-sitter backend: incremental parse, viewport highlight queries.

use std::ops::Range;
use std::sync::OnceLock;

use tree_sitter::{Language, Parser, Query, QueryCursor, StreamingIterator, Tree};

use crate::highlighter::{HighlightSpan, Highlighter, TextEdit};
use crate::tokens::ThemeToken;

fn capture_to_token(name: &str) -> ThemeToken {
    let base = name.split('.').next().unwrap_or(name);
    match base {
        "keyword" => ThemeToken::Keyword,
        "function" | "constructor" | "method" => ThemeToken::Function,
        "type" | "label" => ThemeToken::Type,
        "string" | "embedded" => ThemeToken::String,
        "number" | "float" => ThemeToken::Number,
        "comment" => ThemeToken::Comment,
        "operator" => ThemeToken::Operator,
        "punctuation" => ThemeToken::Punctuation,
        "variable" | "parameter" => ThemeToken::Variable,
        "constant" | "boolean" => ThemeToken::Constant,
        "attribute" => ThemeToken::Attribute,
        "tag" => ThemeToken::Tag,
        "property" => ThemeToken::Property,
        "module" | "namespace" => ThemeToken::Module,
        "macro" => ThemeToken::Macro,
        "escape" => ThemeToken::Escape,
        _ => ThemeToken::Default,
    }
}

struct LangResource {
    language: Language,
    query: Query,
}

type ResourceFactory = fn() -> Option<LangResource>;

fn lang_factory(language: &str) -> Option<ResourceFactory> {
    Some(match language {
        "rust" => resource_rust,
        "python" => resource_python,
        "javascript" => resource_javascript,
        "typescript" | "tsx" => resource_typescript,
        "json" => resource_json,
        "toml" => resource_toml,
        "bash" | "shell" | "sh" | "zsh" => resource_bash,
        "markdown" | "md" => resource_markdown,
        "c" => resource_c,
        "cpp" | "c++" | "cxx" => resource_cpp,
        "go" => resource_go,
        "html" => resource_html,
        "css" => resource_css,
        "swift" => resource_swift,
        _ => return None,
    })
}

fn make_resource(language: Language, highlights_query: &str) -> Option<LangResource> {
    let query = Query::new(&language, highlights_query).ok()?;
    Some(LangResource { language, query })
}

fn resource_rust() -> Option<LangResource> {
    make_resource(
        tree_sitter_rust::LANGUAGE.into(),
        tree_sitter_rust::HIGHLIGHTS_QUERY,
    )
}

fn resource_python() -> Option<LangResource> {
    make_resource(
        tree_sitter_python::LANGUAGE.into(),
        tree_sitter_python::HIGHLIGHTS_QUERY,
    )
}

fn resource_javascript() -> Option<LangResource> {
    make_resource(
        tree_sitter_javascript::LANGUAGE.into(),
        tree_sitter_javascript::HIGHLIGHT_QUERY,
    )
}

fn resource_typescript() -> Option<LangResource> {
    make_resource(
        tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),
        tree_sitter_typescript::HIGHLIGHTS_QUERY,
    )
}

fn resource_json() -> Option<LangResource> {
    make_resource(
        tree_sitter_json::LANGUAGE.into(),
        tree_sitter_json::HIGHLIGHTS_QUERY,
    )
}

fn resource_toml() -> Option<LangResource> {
    make_resource(
        tree_sitter_toml_ng::LANGUAGE.into(),
        tree_sitter_toml_ng::HIGHLIGHTS_QUERY,
    )
}

fn resource_bash() -> Option<LangResource> {
    make_resource(
        tree_sitter_bash::LANGUAGE.into(),
        tree_sitter_bash::HIGHLIGHT_QUERY,
    )
}

fn resource_markdown() -> Option<LangResource> {
    make_resource(
        tree_sitter_md::LANGUAGE.into(),
        tree_sitter_md::HIGHLIGHT_QUERY_BLOCK,
    )
}

fn resource_c() -> Option<LangResource> {
    make_resource(
        tree_sitter_c::LANGUAGE.into(),
        tree_sitter_c::HIGHLIGHT_QUERY,
    )
}

fn resource_cpp() -> Option<LangResource> {
    make_resource(
        tree_sitter_cpp::LANGUAGE.into(),
        tree_sitter_cpp::HIGHLIGHT_QUERY,
    )
}

fn resource_go() -> Option<LangResource> {
    make_resource(
        tree_sitter_go::LANGUAGE.into(),
        tree_sitter_go::HIGHLIGHTS_QUERY,
    )
}

fn resource_html() -> Option<LangResource> {
    make_resource(
        tree_sitter_html::LANGUAGE.into(),
        tree_sitter_html::HIGHLIGHTS_QUERY,
    )
}

fn resource_css() -> Option<LangResource> {
    make_resource(
        tree_sitter_css::LANGUAGE.into(),
        tree_sitter_css::HIGHLIGHTS_QUERY,
    )
}

fn resource_swift() -> Option<LangResource> {
    make_resource(
        tree_sitter_swift::LANGUAGE.into(),
        tree_sitter_swift::HIGHLIGHTS_QUERY,
    )
}

fn resource_for(language: &str) -> Option<&'static LangResource> {
    static RUST: OnceLock<Option<LangResource>> = OnceLock::new();
    static PYTHON: OnceLock<Option<LangResource>> = OnceLock::new();
    static JS: OnceLock<Option<LangResource>> = OnceLock::new();
    static TS: OnceLock<Option<LangResource>> = OnceLock::new();
    static JSON: OnceLock<Option<LangResource>> = OnceLock::new();
    static TOML: OnceLock<Option<LangResource>> = OnceLock::new();
    static BASH: OnceLock<Option<LangResource>> = OnceLock::new();
    static MD: OnceLock<Option<LangResource>> = OnceLock::new();
    static C: OnceLock<Option<LangResource>> = OnceLock::new();
    static CPP: OnceLock<Option<LangResource>> = OnceLock::new();
    static GO: OnceLock<Option<LangResource>> = OnceLock::new();
    static HTML: OnceLock<Option<LangResource>> = OnceLock::new();
    static CSS: OnceLock<Option<LangResource>> = OnceLock::new();
    static SWIFT: OnceLock<Option<LangResource>> = OnceLock::new();

    let slot = match language {
        "rust" => &RUST,
        "python" => &PYTHON,
        "javascript" => &JS,
        "typescript" | "tsx" => &TS,
        "json" => &JSON,
        "toml" => &TOML,
        "bash" | "shell" | "sh" | "zsh" => &BASH,
        "markdown" | "md" => &MD,
        "c" => &C,
        "cpp" | "c++" | "cxx" => &CPP,
        "go" => &GO,
        "html" => &HTML,
        "css" => &CSS,
        "swift" => &SWIFT,
        _ => return None,
    };
    let factory = lang_factory(language)?;
    slot.get_or_init(factory).as_ref()
}

fn byte_count_newlines(bytes: &[u8]) -> usize {
    bytes.iter().filter(|&&b| b == b'\n').count()
}

fn point_at(src: &str, byte: usize) -> tree_sitter::Point {
    let byte = byte.min(src.len());
    let row = byte_count_newlines(&src.as_bytes()[..byte]);
    let line_start = src[..byte].rfind('\n').map(|i| i + 1).unwrap_or(0);
    tree_sitter::Point {
        row,
        column: byte - line_start,
    }
}

pub struct TreeSitterHighlighter {
    language: String,
    source: String,
    parser: Parser,
    tree: Option<Tree>,
}

impl TreeSitterHighlighter {
    pub fn new(language: &str) -> Option<Self> {
        let resource = resource_for(language)?;
        let mut parser = Parser::new();
        parser.set_language(&resource.language).ok()?;
        Some(Self {
            language: language.to_string(),
            source: String::new(),
            parser,
            tree: None,
        })
    }

    fn collect_spans(&self, byte_range: Range<usize>) -> Vec<HighlightSpan> {
        let Some(resource) = resource_for(&self.language) else {
            return Vec::new();
        };
        let Some(tree) = &self.tree else {
            return Vec::new();
        };

        let mut cursor = QueryCursor::new();
        cursor.set_byte_range(byte_range.start..byte_range.end);
        let root = tree.root_node();
        let source = self.source.as_bytes();

        let mut out = Vec::new();
        let mut captures = cursor.captures(&resource.query, root, source);
        while let Some((m, _)) = captures.next() {
            for capture in m.captures {
                let node = capture.node;
                let start = node.start_byte();
                let end = node.end_byte();
                if end <= byte_range.start || start >= byte_range.end {
                    continue;
                }
                let name = resource.query.capture_names()[capture.index as usize];
                let lo = start.max(byte_range.start);
                let hi = end.min(byte_range.end);
                if lo < hi {
                    out.push(HighlightSpan {
                        range: lo..hi,
                        token: capture_to_token(name),
                    });
                }
            }
        }
        out
    }
}

impl Highlighter for TreeSitterHighlighter {
    fn language(&self) -> &str {
        &self.language
    }

    fn on_edit(&mut self, edit: TextEdit<'_>) {
        let Some(old_tree) = self.tree.take() else {
            self.set_text_after_splice(edit);
            return;
        };

        let start = edit.start_byte.min(self.source.len());
        let old_end = edit.old_end_byte.min(self.source.len()).max(start);

        let ts_edit = tree_sitter::InputEdit {
            start_byte: start,
            old_end_byte: old_end,
            new_end_byte: edit.new_end_byte,
            start_position: point_at(&self.source, start),
            old_end_position: point_at(&self.source, old_end),
            new_end_position: tree_sitter::Point::default(),
        };

        self.apply_text_edit(edit);

        let mut ts_edit = ts_edit;
        ts_edit.new_end_position = point_at(&self.source, edit.new_end_byte);

        let mut edited = old_tree;
        edited.edit(&ts_edit);
        self.tree = self.parser.parse(&self.source, Some(&edited));
    }

    fn set_text(&mut self, text: &str) {
        self.source = text.to_string();
        self.tree = self.parser.parse(&self.source, None);
    }

    fn highlights(&self, byte_range: Range<usize>) -> Vec<HighlightSpan> {
        self.collect_spans(byte_range)
    }
}

impl TreeSitterHighlighter {
    fn apply_text_edit(&mut self, edit: TextEdit<'_>) {
        let start = edit.start_byte.min(self.source.len());
        let old_end = edit.old_end_byte.min(self.source.len()).max(start);
        let mut new_source =
            String::with_capacity(self.source.len() - (old_end - start) + edit.new_text.len());
        new_source.push_str(&self.source[..start]);
        new_source.push_str(edit.new_text);
        new_source.push_str(&self.source[old_end..]);
        self.source = new_source;
    }

    fn set_text_after_splice(&mut self, edit: TextEdit<'_>) {
        self.apply_text_edit(edit);
        self.tree = self.parser.parse(&self.source, None);
    }
}

pub fn supported_language(language: &str) -> bool {
    resource_for(language).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rust_highlights_fn_keyword() {
        let mut hl = TreeSitterHighlighter::new("rust").expect("rust config");
        hl.set_text("fn main() {}\n");
        let spans = hl.highlights(0..20);
        assert!(
            spans.iter().any(|s| s.token == ThemeToken::Keyword),
            "expected keyword span, got {spans:?}"
        );
    }

    #[test]
    fn on_edit_after_set_text_still_highlights() {
        let mut hl = TreeSitterHighlighter::new("rust").expect("rust config");
        hl.set_text("fn main() {}\n");
        hl.on_edit(TextEdit {
            start_byte: 3,
            old_end_byte: 7,
            new_end_byte: 6,
            new_text: "foo",
        });
        let spans = hl.highlights(0..20);
        assert!(
            spans.iter().any(|s| s.token == ThemeToken::Keyword),
            "expected keyword after edit, got {spans:?}"
        );
        assert_eq!(&hl.source, "fn foo() {}\n");
    }

    #[test]
    fn swift_highlights_keywords() {
        let mut hl = TreeSitterHighlighter::new("swift").expect("swift config");
        hl.set_text("import PackageDescription\nlet x = 1\n");
        let spans = hl.highlights(0..40);
        assert!(
            spans.iter().any(|s| {
                matches!(
                    s.token,
                    ThemeToken::Keyword
                        | ThemeToken::String
                        | ThemeToken::Type
                        | ThemeToken::Number
                )
            }),
            "expected swift highlight spans, got {spans:?}"
        );
    }
}
