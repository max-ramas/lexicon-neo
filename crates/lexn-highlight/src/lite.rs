//! Lightweight highlighter for small builds: one hand-written scanner for the
//! languages the tree-sitter backend covers. It knows comments, strings,
//! numbers, keywords and a few per-language shapes, not grammar.
//!
//! Every change rescans the whole buffer (linear time, no state to go stale).

use std::ops::Range;

use crate::highlighter::{HighlightSpan, Highlighter, TextEdit};
use crate::tokens::ThemeToken;

#[derive(Clone, Copy)]
enum Kind {
    /// C-like and script languages, driven by [`Spec`].
    Code,
    Markup,
    Css,
    Markdown,
}

struct Spec {
    kind: Kind,
    /// Space separated.
    keywords: &'static str,
    types: &'static str,
    constants: &'static str,
    line_comments: &'static [&'static str],
    block_comment: Option<(&'static str, &'static str)>,
    /// Quote characters of ordinary strings (they end at the line end).
    quotes: &'static str,
    /// Delimiters of strings that may span lines; no escapes inside `` ` `` of Go.
    long_quotes: &'static [&'static str],
}

const PLAIN: Spec = Spec {
    kind: Kind::Code,
    keywords: "",
    types: "",
    constants: "",
    line_comments: &[],
    block_comment: None,
    quotes: "\"",
    long_quotes: &[],
};

const C_COMMENT: Option<(&str, &str)> = Some(("/*", "*/"));

const RUST: Spec = Spec {
    keywords: "as async await break const continue crate dyn else enum extern fn for if impl in let loop match mod move mut pub ref return self static struct super trait type union unsafe use where while yield",
    types: "bool char f32 f64 i8 i16 i32 i64 i128 isize str u8 u16 u32 u64 u128 usize Self",
    constants: "true false",
    line_comments: &["//"],
    block_comment: C_COMMENT,
    // `'` is handled apart: lifetimes are not strings.
    quotes: "",
    long_quotes: &["\""],
    ..PLAIN
};

const PYTHON: Spec = Spec {
    keywords: "and as assert async await break class continue def del elif else except finally for from global if import in is lambda match case nonlocal not or pass raise return try while with yield",
    types: "bool bytes dict float int list object set str tuple",
    constants: "True False None",
    line_comments: &["#"],
    quotes: "\"'",
    long_quotes: &["\"\"\"", "'''"],
    ..PLAIN
};

const JAVASCRIPT: Spec = Spec {
    keywords: "async await break case catch class const continue debugger default delete do else export extends finally for from function get if import in instanceof let new of return set static super switch this throw try typeof var void while with yield",
    constants: "true false null undefined NaN Infinity",
    line_comments: &["//"],
    block_comment: C_COMMENT,
    quotes: "\"'",
    long_quotes: &["`"],
    ..PLAIN
};

const TYPESCRIPT: Spec = Spec {
    keywords: "abstract as asserts async await break case catch class const continue debugger declare default delete do else enum export extends finally for from function get if implements import in infer instanceof interface is keyof let namespace new of private protected public readonly return satisfies set static super switch this throw try type typeof var void while with yield",
    types: "any bigint boolean never number object string symbol unknown",
    ..JAVASCRIPT
};

const JSON: Spec = Spec {
    constants: "true false null",
    line_comments: &["//"],
    block_comment: C_COMMENT,
    ..PLAIN
};

const TOML: Spec = Spec {
    constants: "true false inf nan",
    line_comments: &["#"],
    quotes: "\"'",
    long_quotes: &["\"\"\"", "'''"],
    ..PLAIN
};

const BASH: Spec = Spec {
    keywords: "break case continue coproc declare do done elif else esac eval exec exit export fi for function if in local readonly return select set shift source then time trap typeset unset until while",
    constants: "true false",
    line_comments: &["#"],
    quotes: "",
    long_quotes: &["\"", "'", "`"],
    ..PLAIN
};

const C: Spec = Spec {
    keywords: "auto break case const continue default do else enum extern for goto if inline register restrict return sizeof static struct switch typedef union volatile while",
    types: "bool char double float int long short signed size_t ssize_t unsigned void int8_t int16_t int32_t int64_t uint8_t uint16_t uint32_t uint64_t",
    constants: "true false NULL",
    line_comments: &["//"],
    block_comment: C_COMMENT,
    quotes: "\"'",
    ..PLAIN
};

const CPP: Spec = Spec {
    keywords: "alignas alignof auto break case catch class concept const consteval constexpr constinit const_cast continue co_await co_return co_yield decltype default delete do dynamic_cast else enum explicit export extern final for friend goto if inline mutable namespace new noexcept operator override private protected public register reinterpret_cast requires return sizeof static static_assert static_cast struct switch template this thread_local throw try typedef typeid typename union using virtual volatile while",
    constants: "true false NULL nullptr",
    ..C
};

const GO: Spec = Spec {
    keywords: "break case chan const continue default defer else fallthrough for func go goto if import interface map package range return select struct switch type var",
    types: "any bool byte complex64 complex128 error float32 float64 int int8 int16 int32 int64 rune string uint uint8 uint16 uint32 uint64 uintptr",
    constants: "true false nil iota",
    line_comments: &["//"],
    block_comment: C_COMMENT,
    quotes: "\"'",
    long_quotes: &["`"],
    ..PLAIN
};

const SWIFT: Spec = Spec {
    keywords: "actor any as associatedtype async await break case catch class continue default defer deinit do else enum extension fallthrough fileprivate final for func guard if import in indirect init inout internal is lazy let mutating open operator override private protocol public repeat rethrows return self some static struct subscript super switch throw throws try typealias var weak where while",
    constants: "true false nil",
    line_comments: &["//"],
    block_comment: C_COMMENT,
    quotes: "\"",
    long_quotes: &["\"\"\""],
    ..PLAIN
};

const HTML: Spec = Spec {
    kind: Kind::Markup,
    ..PLAIN
};

const CSS: Spec = Spec {
    kind: Kind::Css,
    block_comment: C_COMMENT,
    quotes: "\"'",
    ..PLAIN
};

const MARKDOWN: Spec = Spec {
    kind: Kind::Markdown,
    ..PLAIN
};

fn spec_for(language: &str) -> Option<&'static Spec> {
    Some(match language {
        "rust" => &RUST,
        "python" => &PYTHON,
        "javascript" => &JAVASCRIPT,
        "typescript" | "tsx" => &TYPESCRIPT,
        "json" => &JSON,
        "toml" => &TOML,
        "bash" | "shell" | "sh" | "zsh" => &BASH,
        "markdown" | "md" => &MARKDOWN,
        "c" => &C,
        "cpp" | "c++" | "cxx" => &CPP,
        "go" => &GO,
        "html" => &HTML,
        "css" => &CSS,
        "swift" => &SWIFT,
        _ => return None,
    })
}

pub fn supported_language(language: &str) -> bool {
    spec_for(language).is_some()
}

fn has_word(list: &str, word: &str) -> bool {
    list.split(' ').any(|w| w == word)
}

fn is_ident_start(c: u8) -> bool {
    c.is_ascii_alphabetic() || c == b'_' || c >= 0x80
}

fn is_ident(c: u8) -> bool {
    is_ident_start(c) || c.is_ascii_digit()
}

/// Cursor over the source. All span borders fall on ASCII bytes or on the end of
/// a run that takes every non-ASCII byte, so they are char boundaries.
struct Scan<'a> {
    src: &'a [u8],
    pos: usize,
    out: Vec<HighlightSpan>,
}

impl Scan<'_> {
    fn at(&self, offset: usize) -> u8 {
        self.src.get(self.pos + offset).copied().unwrap_or(0)
    }

    fn starts(&self, pat: &str) -> bool {
        self.src[self.pos..].starts_with(pat.as_bytes())
    }

    fn emit(&mut self, start: usize, token: ThemeToken) {
        if start < self.pos {
            self.out.push(HighlightSpan {
                range: start..self.pos,
                token,
            });
        }
    }

    fn line_end(&self) -> usize {
        self.src[self.pos..]
            .iter()
            .position(|&b| b == b'\n')
            .map_or(self.src.len(), |i| self.pos + i)
    }

    /// Move past the next `close`, or to the end of the buffer.
    fn skip_past(&mut self, close: &str) {
        while self.pos < self.src.len() {
            if self.starts(close) {
                self.pos += close.len();
                return;
            }
            self.pos += 1;
        }
    }

    /// Consume a string whose opening delimiter starts at `pos`.
    fn string(&mut self, delim: &str, escapes: bool, multiline: bool) {
        self.pos += delim.len();
        while self.pos < self.src.len() {
            if escapes && self.at(0) == b'\\' {
                self.pos = (self.pos + 2).min(self.src.len());
                // An escaped non-ASCII char: finish it.
                while self.pos < self.src.len() && self.at(0) & 0xC0 == 0x80 {
                    self.pos += 1;
                }
            } else if self.starts(delim) {
                self.pos += delim.len();
                return;
            } else if !multiline && self.at(0) == b'\n' {
                return;
            } else {
                self.pos += 1;
            }
        }
    }

    fn ident(&mut self) {
        while self.pos < self.src.len() && is_ident(self.at(0)) {
            self.pos += 1;
        }
    }

    fn number(&mut self) {
        while self.pos < self.src.len() {
            let c = self.at(0);
            let exponent_sign = matches!(c, b'+' | b'-')
                && matches!(self.src[self.pos - 1], b'e' | b'E')
                && self.at(1).is_ascii_digit();
            let fraction = c == b'.' && self.at(1).is_ascii_digit();
            if c.is_ascii_alphanumeric() || c == b'_' || exponent_sign || fraction {
                self.pos += 1;
            } else {
                return;
            }
        }
    }

    fn next_non_space(&self) -> u8 {
        self.src[self.pos..]
            .iter()
            .copied()
            .find(|&b| b != b' ' && b != b'\t')
            .unwrap_or(0)
    }

    fn only_space_before(&self, start: usize) -> bool {
        self.src[..start]
            .iter()
            .rev()
            .take_while(|&&b| b != b'\n')
            .all(|&b| b == b' ' || b == b'\t')
    }

    fn code(&mut self, language: &str, spec: &Spec) {
        let rust = language == "rust";
        let bash = matches!(language, "bash" | "shell" | "sh" | "zsh");
        let json = language == "json";
        let toml = language == "toml";
        let c_family = matches!(language, "c" | "cpp" | "c++" | "cxx");
        'outer: while self.pos < self.src.len() {
            let start = self.pos;
            let c = self.at(0);

            if let Some((open, close)) = spec.block_comment {
                if self.starts(open) {
                    self.pos += open.len();
                    self.skip_past(close);
                    self.emit(start, ThemeToken::Comment);
                    continue;
                }
            }
            for prefix in spec.line_comments {
                // In shells `#` opens a comment only at the start of a word.
                let word_start = !bash
                    || start == 0
                    || matches!(self.src[start - 1], b' ' | b'\t' | b'\n' | b';' | b'(');
                if word_start && self.starts(prefix) {
                    self.pos = self.line_end();
                    self.emit(start, ThemeToken::Comment);
                    continue 'outer;
                }
            }
            if rust && self.raw_rust_string() {
                self.emit(start, ThemeToken::String);
                continue;
            }
            if rust && c == b'\'' {
                self.rust_quote();
                continue;
            }
            if rust && c == b'#' && (self.at(1) == b'[' || self.starts("#![")) {
                self.skip_past("]");
                self.emit(start, ThemeToken::Attribute);
                continue;
            }
            if c_family && c == b'#' && self.only_space_before(start) {
                self.pos += 1;
                while self.at(0) == b' ' {
                    self.pos += 1;
                }
                self.ident();
                self.emit(start, ThemeToken::Macro);
                continue;
            }
            if toml && c == b'[' && self.only_space_before(start) {
                self.pos = self.src[start..self.line_end()]
                    .iter()
                    .rposition(|&b| b == b']')
                    .map_or(start + 1, |i| start + i + 1);
                self.emit(start, ThemeToken::Type);
                continue;
            }
            if let Some(delim) = spec.long_quotes.iter().find(|d| self.starts(d)) {
                // Shell single quotes and Go back quotes take no escapes.
                let escapes = !(bash && *delim == "'" || language == "go" && *delim == "`");
                self.string(delim, escapes, true);
                self.emit(start, ThemeToken::String);
                continue;
            }
            if c != 0 && spec.quotes.as_bytes().contains(&c) {
                let mut buf = [0; 4];
                let delim = char::from(c).encode_utf8(&mut buf);
                self.string(delim, !(toml && c == b'\''), false);
                let token = if (json || toml) && self.next_non_space() == key_sep(json) {
                    ThemeToken::Property
                } else {
                    ThemeToken::String
                };
                self.emit(start, token);
                continue;
            }
            if bash && c == b'$' {
                self.pos += 1;
                if self.at(0) == b'{' {
                    self.skip_past("}");
                } else if is_ident(self.at(0)) {
                    self.ident();
                } else if b"@*#?-$!".contains(&self.at(0)) {
                    self.pos += 1;
                }
                self.emit(start, ThemeToken::Variable);
                continue;
            }
            if bash && c == b'\\' {
                self.pos = (self.pos + 2).min(self.src.len());
                while self.pos < self.src.len() && self.at(0) & 0xC0 == 0x80 {
                    self.pos += 1;
                }
                continue;
            }
            if c.is_ascii_digit() {
                self.pos += 1;
                self.number();
                self.emit(start, ThemeToken::Number);
                continue;
            }
            if is_ident_start(c) {
                self.ident();
                // TOML keys may contain `-`.
                while toml && self.at(0) == b'-' {
                    self.pos += 1;
                    self.ident();
                }
                self.word(start, spec, rust, toml);
                continue;
            }
            self.pos += 1;
            if b"+-*/%=<>!&|^~?".contains(&c) {
                self.emit(start, ThemeToken::Operator);
            } else if b"()[]{},;.:".contains(&c) {
                self.emit(start, ThemeToken::Punctuation);
            }
        }
    }

    fn word(&mut self, start: usize, spec: &Spec, rust: bool, toml: bool) {
        let word = std::str::from_utf8(&self.src[start..self.pos]).unwrap_or("");
        let upper = word.len() > 1
            && word.bytes().any(|b| b.is_ascii_uppercase())
            && word
                .bytes()
                .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_');
        let token = if has_word(spec.keywords, word) {
            ThemeToken::Keyword
        } else if has_word(spec.constants, word) {
            ThemeToken::Constant
        } else if has_word(spec.types, word) {
            ThemeToken::Type
        } else if toml {
            if !matches!(self.next_non_space(), b'=' | b'.') {
                return;
            }
            ThemeToken::Property
        } else if spec.keywords.is_empty() {
            return;
        } else if rust && self.at(0) == b'!' && self.at(1) != b'=' {
            self.pos += 1;
            ThemeToken::Macro
        } else if self.at(0) == b'(' {
            ThemeToken::Function
        } else if upper {
            ThemeToken::Constant
        } else if word.starts_with(|c: char| c.is_ascii_uppercase()) {
            ThemeToken::Type
        } else {
            return;
        };
        self.emit(start, token);
    }

    /// `r"…"`, `r#"…"#`, with an optional `b` or `c` in front.
    fn raw_rust_string(&mut self) -> bool {
        let prefix = usize::from(matches!(self.at(0), b'b' | b'c'));
        if self.at(prefix) != b'r' || (self.pos > 0 && is_ident(self.src[self.pos - 1])) {
            return false;
        }
        let mut hashes = 0;
        while self.at(prefix + 1 + hashes) == b'#' {
            hashes += 1;
        }
        if self.at(prefix + 1 + hashes) != b'"' {
            return false;
        }
        self.pos += prefix + hashes + 2;
        let close = format!("\"{}", "#".repeat(hashes));
        self.skip_past(&close);
        true
    }

    /// A char literal or a lifetime.
    fn rust_quote(&mut self) {
        let start = self.pos;
        let width = match self.at(1) {
            b if b >= 0xF0 => 4,
            b if b >= 0xE0 => 3,
            b if b >= 0xC0 => 2,
            _ => 1,
        };
        if self.at(1) == b'\\' || self.at(1 + width) == b'\'' {
            self.string("'", true, false);
            self.emit(start, ThemeToken::String);
        } else {
            self.pos += 1;
            self.ident();
            self.emit(start, ThemeToken::Type);
        }
    }

    fn markup(&mut self) {
        while self.pos < self.src.len() {
            let start = self.pos;
            if self.starts("<!--") {
                self.pos += 4;
                self.skip_past("-->");
                self.emit(start, ThemeToken::Comment);
            } else if self.at(0) == b'<'
                && (self.at(1).is_ascii_alphabetic() || matches!(self.at(1), b'/' | b'!'))
            {
                self.pos += 2;
                self.markup_name();
                self.emit(start, ThemeToken::Tag);
                self.tag_body();
            } else if self.at(0) == b'&' {
                self.pos += 1;
                while self.at(0).is_ascii_alphanumeric() || self.at(0) == b'#' {
                    self.pos += 1;
                }
                if self.at(0) == b';' {
                    self.pos += 1;
                    self.emit(start, ThemeToken::Escape);
                }
            } else {
                self.pos += 1;
            }
        }
    }

    fn markup_name(&mut self) {
        while is_ident(self.at(0)) || matches!(self.at(0), b'-' | b':') {
            self.pos += 1;
        }
    }

    fn tag_body(&mut self) {
        while self.pos < self.src.len() {
            let start = self.pos;
            match self.at(0) {
                b'>' => {
                    self.pos += 1;
                    self.emit(start, ThemeToken::Tag);
                    return;
                }
                b'<' => return,
                b'"' => {
                    self.string("\"", false, true);
                    self.emit(start, ThemeToken::String);
                }
                b'\'' => {
                    self.string("'", false, true);
                    self.emit(start, ThemeToken::String);
                }
                c if is_ident_start(c) => {
                    self.markup_name();
                    self.emit(start, ThemeToken::Attribute);
                }
                _ => self.pos += 1,
            }
        }
    }

    fn css(&mut self) {
        let mut depth = 0usize;
        // True between `:` and `;` inside a block.
        let mut value = false;
        while self.pos < self.src.len() {
            let start = self.pos;
            let c = self.at(0);
            if self.starts("/*") {
                self.pos += 2;
                self.skip_past("*/");
                self.emit(start, ThemeToken::Comment);
                continue;
            }
            match c {
                b'"' => {
                    self.string("\"", true, false);
                    self.emit(start, ThemeToken::String);
                }
                b'\'' => {
                    self.string("'", true, false);
                    self.emit(start, ThemeToken::String);
                }
                b'{' | b'}' | b';' => {
                    if c == b'{' {
                        depth += 1;
                    } else if c == b'}' {
                        depth = depth.saturating_sub(1);
                    }
                    value = false;
                    self.pos += 1;
                    self.emit(start, ThemeToken::Punctuation);
                }
                b':' if depth > 0 => {
                    value = true;
                    self.pos += 1;
                    self.emit(start, ThemeToken::Punctuation);
                }
                b'@' => {
                    self.pos += 1;
                    self.markup_name();
                    self.emit(start, ThemeToken::Keyword);
                }
                b'#' if value => {
                    self.pos += 1;
                    self.ident();
                    self.emit(start, ThemeToken::Constant);
                }
                c if c.is_ascii_digit() => {
                    self.pos += 1;
                    self.number();
                    if self.at(0) == b'%' {
                        self.pos += 1;
                    }
                    self.emit(start, ThemeToken::Number);
                }
                c if is_ident_start(c) || c == b'-' => {
                    self.pos += 1;
                    while is_ident(self.at(0)) || self.at(0) == b'-' {
                        self.pos += 1;
                    }
                    if self.at(0) == b'(' {
                        self.emit(start, ThemeToken::Function);
                    } else if depth == 0 {
                        self.emit(start, ThemeToken::Tag);
                    } else if !value {
                        self.emit(start, ThemeToken::Property);
                    }
                }
                _ => self.pos += 1,
            }
        }
    }

    fn markdown(&mut self) {
        let mut fenced = false;
        while self.pos < self.src.len() {
            let end = self.line_end();
            while self.at(0) == b' ' {
                self.pos += 1;
            }
            let start = self.pos;
            if self.starts("```") || self.starts("~~~") {
                fenced = !fenced;
                self.pos = end;
                self.emit(start, ThemeToken::Punctuation);
            } else if fenced {
                self.pos = end;
                self.emit(start, ThemeToken::String);
            } else if self.at(0) == b'#' {
                self.pos = end;
                self.emit(start, ThemeToken::Keyword);
            } else {
                if self.at(0) == b'>' || (b"-*+".contains(&self.at(0)) && self.at(1) == b' ') {
                    self.pos += 1;
                    self.emit(start, ThemeToken::Punctuation);
                }
                self.markdown_inline(end);
            }
            self.pos = end + 1;
        }
    }

    /// Code spans and `[text](url)` up to the end of the line.
    fn markdown_inline(&mut self, end: usize) {
        while self.pos < end {
            let start = self.pos;
            let rest = &self.src[start..end];
            if rest[0] == b'`' {
                if let Some(i) = rest[1..].iter().position(|&b| b == b'`') {
                    self.pos = start + i + 2;
                    self.emit(start, ThemeToken::String);
                    continue;
                }
            } else if rest.starts_with(b"](") {
                if let Some(i) = rest.iter().position(|&b| b == b')') {
                    self.pos = start + 2;
                    let url = self.pos;
                    self.pos = start + i;
                    self.emit(url, ThemeToken::Property);
                    self.pos += 1;
                    continue;
                }
            }
            self.pos += 1;
        }
    }
}

/// What follows a key: `:` in JSON, `=` in TOML.
fn key_sep(json: bool) -> u8 {
    if json { b':' } else { b'=' }
}

fn scan(language: &str, source: &str) -> Vec<HighlightSpan> {
    let Some(spec) = spec_for(language) else {
        return Vec::new();
    };
    let mut scan = Scan {
        src: source.as_bytes(),
        pos: 0,
        out: Vec::new(),
    };
    match spec.kind {
        Kind::Code => scan.code(language, spec),
        Kind::Markup => scan.markup(),
        Kind::Css => scan.css(),
        Kind::Markdown => scan.markdown(),
    }
    scan.out
}

pub struct LiteHighlighter {
    language: String,
    source: String,
    /// Sorted by position, never overlapping.
    spans: Vec<HighlightSpan>,
}

impl LiteHighlighter {
    pub fn new(language: &str) -> Option<Self> {
        spec_for(language)?;
        Some(Self {
            language: language.to_string(),
            source: String::new(),
            spans: Vec::new(),
        })
    }
}

fn floor_boundary(text: &str, mut byte: usize) -> usize {
    byte = byte.min(text.len());
    while !text.is_char_boundary(byte) {
        byte -= 1;
    }
    byte
}

impl Highlighter for LiteHighlighter {
    fn language(&self) -> &str {
        &self.language
    }

    fn on_edit(&mut self, edit: TextEdit<'_>) {
        let start = floor_boundary(&self.source, edit.start_byte);
        let end = floor_boundary(&self.source, edit.old_end_byte).max(start);
        self.source.replace_range(start..end, edit.new_text);
        self.spans = scan(&self.language, &self.source);
    }

    fn set_text(&mut self, text: &str) {
        self.source = text.to_string();
        self.spans = scan(&self.language, &self.source);
    }

    fn highlights(&self, byte_range: Range<usize>) -> Vec<HighlightSpan> {
        let first = self
            .spans
            .partition_point(|s| s.range.end <= byte_range.start);
        self.spans[first..]
            .iter()
            .take_while(|s| s.range.start < byte_range.end)
            .map(|s| HighlightSpan {
                range: s.range.start.max(byte_range.start)..s.range.end.min(byte_range.end),
                token: s.token,
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ThemeToken as T;

    const LANGUAGES: &[&str] = &[
        "rust",
        "python",
        "javascript",
        "typescript",
        "json",
        "toml",
        "bash",
        "markdown",
        "c",
        "cpp",
        "go",
        "html",
        "css",
        "swift",
    ];

    fn tokens(language: &str, source: &str) -> Vec<(String, T)> {
        let mut hl = LiteHighlighter::new(language).expect("language");
        hl.set_text(source);
        hl.highlights(0..source.len())
            .into_iter()
            .map(|s| (source[s.range].to_string(), s.token))
            .collect()
    }

    fn assert_has(language: &str, source: &str, expected: &[(&str, T)]) {
        let got = tokens(language, source);
        for (text, token) in expected {
            assert!(
                got.iter().any(|(t, k)| t == text && k == token),
                "{language}: no {text:?} as {token:?} in {got:?}"
            );
        }
    }

    #[test]
    fn rust_shapes() {
        assert_has(
            "rust",
            "#[test]\nfn f<'a>(x: &'a str) -> u8 { println!(\"hi\\\"\"); 'x'; r#\"a\"b\"#; 1.5e-3 } // c\n/* d\n */",
            &[
                ("#[test]", T::Attribute),
                ("fn", T::Keyword),
                ("'a", T::Type),
                ("str", T::Type),
                ("println!", T::Macro),
                ("\"hi\\\"\"", T::String),
                ("'x'", T::String),
                ("r#\"a\"b\"#", T::String),
                ("1.5e-3", T::Number),
                ("// c", T::Comment),
                ("/* d\n */", T::Comment),
            ],
        );
    }

    #[test]
    fn script_languages() {
        assert_has(
            "python",
            "def f():\n    \"\"\"doc\n    \"\"\"\n    return None  # x\n",
            &[
                ("def", T::Keyword),
                ("f", T::Function),
                ("\"\"\"doc\n    \"\"\"", T::String),
                ("None", T::Constant),
                ("# x", T::Comment),
            ],
        );
        assert_has(
            "bash",
            "echo \"$a\" ${b} 'c\\' $# # note\nif true; then x=a#b; fi\n",
            &[
                ("\"$a\"", T::String),
                ("${b}", T::Variable),
                ("'c\\'", T::String),
                ("$#", T::Variable),
                ("# note", T::Comment),
                ("then", T::Keyword),
            ],
        );
        assert_has(
            "go",
            "func main() { s := `a\\`\n }",
            &[("func", T::Keyword), ("`a\\`", T::String)],
        );
    }

    #[test]
    fn data_and_markup() {
        assert_has(
            "json",
            "{\"a\": \"b\", \"n\": -2, \"t\": true}",
            &[
                ("\"a\"", T::Property),
                ("\"b\"", T::String),
                ("2", T::Number),
                ("true", T::Constant),
            ],
        );
        assert_has(
            "toml",
            "[package]\nrust-version = \"1.85\" # c\n",
            &[
                ("[package]", T::Type),
                ("rust-version", T::Property),
                ("\"1.85\"", T::String),
                ("# c", T::Comment),
            ],
        );
        assert_has(
            "html",
            "<!-- c --><a href=\"x\">t &amp; u</a>",
            &[
                ("<!-- c -->", T::Comment),
                ("<a", T::Tag),
                ("href", T::Attribute),
                ("\"x\"", T::String),
                ("&amp;", T::Escape),
                ("</a", T::Tag),
            ],
        );
        assert_has(
            "css",
            "a { color: #fff; width: 10% }",
            &[
                ("a", T::Tag),
                ("color", T::Property),
                ("#fff", T::Constant),
                ("10%", T::Number),
            ],
        );
        assert_has(
            "markdown",
            "# Title\n- `x` [t](u)\n```\ncode\n```\n",
            &[
                ("# Title", T::Keyword),
                ("`x`", T::String),
                ("u", T::Property),
                ("code", T::String),
            ],
        );
    }

    #[test]
    fn spans_are_ordered_and_on_char_boundaries() {
        let nasty = "\"незакрыто \\я\n'ю' /* <p a='ё' ${ы r#\"ж\n```\n# э [т](у) `ч` \\ф @м #[ц $";
        for language in LANGUAGES {
            for end in (0..=nasty.len()).filter(|&i| nasty.is_char_boundary(i)) {
                for source in [&nasty[..end], &nasty[end..]] {
                    let spans = scan(language, source);
                    let mut last = 0;
                    for span in spans {
                        assert!(span.range.start >= last, "{language}: {source:?}");
                        assert!(
                            source.get(span.range.clone()).is_some(),
                            "{language}: {source:?} {span:?}"
                        );
                        last = span.range.end;
                    }
                }
            }
        }
    }

    #[test]
    fn edits_and_viewport() {
        let mut hl = LiteHighlighter::new("rust").unwrap();
        hl.set_text("fn main() {}\n");
        hl.on_edit(TextEdit {
            start_byte: 3,
            old_end_byte: 7,
            new_end_byte: 6,
            new_text: "foo",
        });
        assert_eq!(hl.source, "fn foo() {}\n");
        assert_eq!(
            hl.highlights(1..2),
            vec![HighlightSpan {
                range: 1..2,
                token: T::Keyword
            }]
        );
    }

    #[test]
    fn covers_the_same_languages_as_the_full_build() {
        for language in LANGUAGES {
            assert!(supported_language(language), "{language}");
        }
        assert!(!supported_language("yaml"));
    }
}
