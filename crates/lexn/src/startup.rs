//! Startup document loading — TTY / files / stdin pipe.

use std::io::{self, IsTerminal, Read};
use std::path::{Path, PathBuf};

use lexn_core::{Document, LexEncoding};
use lexn_io as lio;

use crate::tty;

#[derive(Debug)]
pub struct StartupDocs {
    pub docs: Vec<Document>,
    /// True when we consumed a stdin pipe (tty was reclaimed for the TUI).
    pub from_stdin_pipe: bool,
    /// File arguments beyond the open-buffer limit.
    pub skipped: usize,
}

/// Golden rule:
/// - interactive TTY, no files → empty untitled buffer
/// - file args → open them (≤10)
/// - stdin not a TTY → read pipe into an untitled buffer (and reclaim tty)
pub fn load_startup_docs(
    files: &[PathBuf],
    encoding: Option<LexEncoding>,
) -> anyhow::Result<StartupDocs> {
    let stdin = io::stdin();
    let piped = !stdin.is_terminal();

    let piped_text = if piped {
        let mut text = String::new();
        stdin.lock().read_to_string(&mut text)?;
        Some(text)
    } else {
        None
    };

    let mut skipped = 0;
    let file_docs = {
        let mut docs = Vec::new();
        let room = lexn_core::MAX_OPEN_DOCS.saturating_sub(usize::from(piped_text.is_some()));
        for p in files.iter().take(room) {
            docs.push(open_or_new(p, encoding)?);
        }
        skipped = files.len().saturating_sub(room);
        docs
    };

    let docs = assemble_docs(piped_text, file_docs);

    if piped {
        tty::reclaim_interactive_stdin()?;
    }

    Ok(StartupDocs {
        docs,
        from_stdin_pipe: piped,
        skipped,
    })
}

/// Load a file argument; a path that does not exist yet becomes an empty buffer
/// that is created on the first save.
fn open_or_new(path: &Path, encoding: Option<LexEncoding>) -> Result<Document, lio::IoError> {
    match lio::load_path_as(path, encoding) {
        Err(lio::IoError::Io(e)) if e.kind() == io::ErrorKind::NotFound => {
            let mut doc = Document::new();
            doc.path = Some(path.to_path_buf());
            lio::apply_language_from_path(&mut doc, path);
            doc.syntax_enabled = !doc.language.is_empty();
            doc.lex_encoding = encoding.unwrap_or_default();
            Ok(doc)
        }
        other => other,
    }
}

/// Pure assembly for tests: optional stdin body + already-loaded file docs.
pub fn assemble_docs(piped_text: Option<String>, mut file_docs: Vec<Document>) -> Vec<Document> {
    let mut docs = Vec::new();
    if let Some(text) = piped_text {
        let mut doc = Document::from_text(&text);
        doc.path = None;
        doc.dirty = !text.is_empty();
        docs.push(doc);
    }
    docs.append(&mut file_docs);
    if docs.is_empty() {
        docs.push(Document::new());
    }
    docs
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bare_session_gets_empty_untitled() {
        let docs = assemble_docs(None, vec![]);
        assert_eq!(docs.len(), 1);
        assert!(docs[0].is_empty());
        assert!(docs[0].path.is_none());
    }

    #[test]
    fn pipe_becomes_untitled_buffer() {
        let docs = assemble_docs(Some("log line\n".into()), vec![]);
        assert_eq!(docs.len(), 1);
        assert_eq!(docs[0].rope.to_string(), "log line\n");
        assert!(docs[0].path.is_none());
        assert!(docs[0].dirty);
    }

    #[test]
    fn missing_file_argument_is_a_new_buffer() {
        let path = std::env::temp_dir().join(format!("lexn-missing-{}.rs", std::process::id()));
        let doc = open_or_new(&path, None).unwrap();
        assert!(doc.is_empty());
        assert!(!doc.dirty);
        assert_eq!(doc.path.as_deref(), Some(path.as_path()));
        assert_eq!(doc.language, "rust");
        assert!(!path.exists());
    }

    #[test]
    fn pipe_plus_file_keeps_both() {
        let mut file = Document::from_text("file");
        file.path = Some(PathBuf::from("a.rs"));
        let docs = assemble_docs(Some("stdin".into()), vec![file]);
        assert_eq!(docs.len(), 2);
        assert_eq!(docs[0].rope.to_string(), "stdin");
        assert_eq!(docs[1].rope.to_string(), "file");
    }
}
