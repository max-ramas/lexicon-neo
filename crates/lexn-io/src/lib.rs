//! File codecs: UTF-8 and legacy Lexicon `.lex`.

mod atomic;
mod lex;
mod md;

use std::fs;
use std::path::Path;

use lexn_core::Document;
use thiserror::Error;

pub use atomic::write_atomic;
pub use lex::{
    LexEncoding, decode_lex, detect_lex_encoding, encode_lex, lex_payload_bytes, load_lex_bytes,
};
pub use md::document_to_markdown;

#[derive(Debug, Error)]
pub enum IoError {
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("not utf-8: {0}")]
    Utf8(#[from] std::string::FromUtf8Error),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileKind {
    Utf8,
    Lex,
}

pub fn detect_kind(path: &Path) -> FileKind {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some("lex") | Some("txr") => FileKind::Lex,
        _ => FileKind::Utf8,
    }
}

pub fn load_path(path: &Path) -> Result<Document, IoError> {
    match detect_kind(path) {
        FileKind::Utf8 => load_utf8(path),
        FileKind::Lex => load_lex(path),
    }
}

pub fn load_utf8(path: &Path) -> Result<Document, IoError> {
    let bytes = fs::read(path)?;
    let text = String::from_utf8(bytes)?;
    let mut doc = Document::from_text(&text);
    doc.path = Some(path.to_path_buf());
    doc.dirty = false;
    apply_language_from_path(&mut doc, path);
    // Enable HL flag when extension maps to a language; engine attach is separate
    // (`create_highlighter` / `supported_language`) and may still be a no-op paint.
    doc.syntax_enabled = !doc.language.is_empty();
    Ok(doc)
}

pub fn load_lex(path: &Path) -> Result<Document, IoError> {
    let bytes = fs::read(path)?;
    let mut doc = load_lex_bytes(&bytes);
    doc.path = Some(path.to_path_buf());
    doc.dirty = false;
    doc.syntax_enabled = false;
    Ok(doc)
}

pub fn save_utf8(doc: &Document, path: &Path) -> Result<(), IoError> {
    write_atomic(path, doc.rope.to_string().as_bytes())?;
    Ok(())
}

pub fn save_path(doc: &Document, path: &Path) -> Result<(), IoError> {
    match detect_kind(path) {
        FileKind::Utf8 => save_utf8(doc, path),
        FileKind::Lex => {
            let bytes = encode_lex(doc, LexEncoding::Cp866)?;
            write_atomic(path, &bytes)?;
            Ok(())
        }
    }
}

/// Map path → language id from **extension / known filename only**.
///
/// No content sniffing, shebang, or fuzzy guess: a known extension is authoritative.
/// Unknown / missing extension → `None` (plain text until the user saves with an ext).
pub fn detect_language(path: &Path) -> Option<String> {
    // Extensionless well-known names (exact basename, case-insensitive).
    if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
        let lower = name.to_ascii_lowercase();
        let by_name = match lower.as_str() {
            "dockerfile" | "containerfile" => Some("dockerfile"),
            "makefile" | "gnumakefile" => Some("make"),
            "cmakelists.txt" => Some("cmake"),
            "gemfile" | "rakefile" | "brewfile" => Some("ruby"),
            "cargo.lock" => Some("toml"),
            _ => None,
        };
        if by_name.is_some() {
            return by_name.map(str::to_string);
        }
    }

    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    // `.lex` / `.txr` are markup codecs, not syntax languages.
    if matches!(ext.as_str(), "lex" | "txr") {
        return None;
    }
    language_for_extension(&ext).map(str::to_string)
}

/// Authoritative extension → language table. Returns a static id when known.
pub fn language_for_extension(ext: &str) -> Option<&'static str> {
    Some(match ext {
        // tree-sitter engines we ship
        "rs" => "rust",
        "py" | "pyw" | "pyi" => "python",
        "js" | "mjs" | "cjs" | "jsx" => "javascript",
        "ts" | "tsx" | "mts" | "cts" => "typescript",
        "go" => "go",
        "c" | "h" => "c",
        "cc" | "cpp" | "cxx" | "hpp" | "hh" | "hxx" => "cpp",
        "sh" | "bash" | "zsh" | "ksh" => "bash",
        "toml" => "toml",
        "json" | "jsonc" => "json",
        "html" | "htm" | "xhtml" => "html",
        "css" | "scss" => "css",
        "md" | "markdown" | "mdx" => "markdown",
        "swift" => "swift",
        // Known langs (id set for status / future engines — no guessing)
        "yml" | "yaml" => "yaml",
        "xml" | "xsl" | "xsd" | "svg" => "xml",
        "rb" | "rake" | "gemspec" => "ruby",
        "java" => "java",
        "kt" | "kts" => "kotlin",
        "cs" => "csharp",
        "php" => "php",
        "lua" => "lua",
        "sql" => "sql",
        "r" => "r",
        "pl" | "pm" => "perl",
        "hs" => "haskell",
        "elm" => "elm",
        "ex" | "exs" => "elixir",
        "erl" | "hrl" => "erlang",
        "scala" | "sc" => "scala",
        "clj" | "cljs" | "cljc" => "clojure",
        "dart" => "dart",
        "zig" => "zig",
        "nim" => "nim",
        "vue" => "vue",
        "svelte" => "svelte",
        "graphql" | "gql" => "graphql",
        "proto" => "protobuf",
        "tf" | "hcl" => "hcl",
        "ini" | "cfg" | "conf" => "ini",
        "dockerfile" => "dockerfile",
        "makefile" | "mk" => "make",
        "cmake" => "cmake",
        "vim" => "vim",
        "diff" | "patch" => "diff",
        "tex" | "latex" | "sty" => "latex",
        _ => return None,
    })
}

/// Set `doc.language` from path extension (clears when unknown). Does not touch `syntax_enabled`.
pub fn apply_language_from_path(doc: &mut Document, path: &Path) {
    doc.language = detect_language(path).unwrap_or_default();
}

#[cfg(test)]
mod language_tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn extension_is_authoritative() {
        assert_eq!(
            detect_language(Path::new("Package.swift")).as_deref(),
            Some("swift")
        );
        assert_eq!(
            detect_language(Path::new("a/B.RS")).as_deref(),
            Some("rust")
        );
        assert_eq!(
            detect_language(Path::new("x.ts")).as_deref(),
            Some("typescript")
        );
        assert_eq!(
            detect_language(Path::new("Dockerfile")).as_deref(),
            Some("dockerfile")
        );
        assert_eq!(
            detect_language(Path::new("Makefile")).as_deref(),
            Some("make")
        );
        assert_eq!(detect_language(Path::new("notes.txt")), None);
        assert_eq!(detect_language(Path::new("noext")), None);
        assert_eq!(detect_language(Path::new("x.lex")), None);
    }

    #[test]
    fn apply_overwrites_stale_language() {
        let mut doc = Document::from_text("x");
        doc.language = "python".into();
        apply_language_from_path(&mut doc, &PathBuf::from("main.rs"));
        assert_eq!(doc.language, "rust");
        apply_language_from_path(&mut doc, &PathBuf::from("readme"));
        assert!(doc.language.is_empty());
    }
}
