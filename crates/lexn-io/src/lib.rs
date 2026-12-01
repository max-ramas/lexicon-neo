//! File codecs: UTF-8 and legacy Lexicon `.lex`.

mod atomic;
mod codepage;
mod lex;
mod md;

use std::fs;
use std::path::Path;

use lexn_core::{Document, stable_hash};
use thiserror::Error;

pub use atomic::write_atomic;
pub use lex::{decode_lex, detect_lex_encoding, encode_lex, lex_payload_bytes, load_lex_bytes};
pub use lexn_core::LexEncoding;
pub use md::document_to_markdown;

#[derive(Debug, Error)]
pub enum IoError {
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("not utf-8: {0}")]
    Utf8(#[from] std::string::FromUtf8Error),
    #[error(
        "{count} character(s), first '{first}', do not exist in {}",
        encoding.label()
    )]
    Unrepresentable {
        first: char,
        count: usize,
        encoding: LexEncoding,
    },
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
    let stamp = stable_hash(&bytes);
    let text = String::from_utf8(bytes)?;
    let mut doc = Document::from_text(&text);
    doc.path = Some(path.to_path_buf());
    doc.dirty = false;
    doc.disk_stamp = Some(stamp);
    apply_language_from_path(&mut doc, path);
    // Enable HL flag when extension maps to a language; engine attach is separate
    // (`create_highlighter` / `supported_language`) and may still be a no-op paint.
    doc.syntax_enabled = !doc.language.is_empty();
    Ok(doc)
}

pub fn load_lex(path: &Path) -> Result<Document, IoError> {
    load_lex_as(path, None)
}

/// Load a `.lex` file in the given encoding; `None` = detect it.
pub fn load_lex_as(path: &Path, encoding: Option<LexEncoding>) -> Result<Document, IoError> {
    let bytes = fs::read(path)?;
    let encoding = encoding.unwrap_or_else(|| detect_lex_encoding(&bytes));
    let mut doc = decode_lex(&bytes, encoding);
    doc.path = Some(path.to_path_buf());
    doc.dirty = false;
    doc.syntax_enabled = false;
    doc.disk_stamp = Some(stable_hash(&bytes));
    Ok(doc)
}

/// [`load_path`] with an explicit encoding for `.lex` files (ignored for others).
pub fn load_path_as(path: &Path, encoding: Option<LexEncoding>) -> Result<Document, IoError> {
    match detect_kind(path) {
        FileKind::Utf8 => load_utf8(path),
        FileKind::Lex => load_lex_as(path, encoding),
    }
}

/// Hash of the file's current bytes; `None` when it cannot be read.
pub fn file_stamp(path: &Path) -> Option<u64> {
    fs::read(path).ok().map(|bytes| stable_hash(&bytes))
}

/// Has the file behind this buffer been written by someone else since load / save?
/// A deleted file does not count: saving simply creates it again.
pub fn changed_on_disk(doc: &Document, path: &Path) -> bool {
    file_stamp(path).is_some_and(|now| doc.disk_stamp != Some(now))
}

/// The bytes that saving `doc` to `path` would write.
pub fn encode_for(doc: &Document, path: &Path) -> Result<Vec<u8>, IoError> {
    match detect_kind(path) {
        FileKind::Utf8 => Ok(doc.rope.to_string().into_bytes()),
        FileKind::Lex => encode_lex(doc, doc.lex_encoding),
    }
}

/// Write the buffer to `path`. `.lex` files use `doc.lex_encoding`; when
/// formatting would be lost, the previous file is kept next to it as `*.bak`.
pub fn save_path(doc: &Document, path: &Path) -> Result<(), IoError> {
    let bytes = encode_for(doc, path)?;
    if doc.unknown_commands > 0 && detect_kind(path) == FileKind::Lex {
        let mut backup = path.as_os_str().to_owned();
        backup.push(".bak");
        let backup = std::path::PathBuf::from(backup);
        if !backup.exists() && path.is_file() {
            fs::copy(path, backup)?;
        }
    }
    write_atomic(path, &bytes)?;
    Ok(())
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
