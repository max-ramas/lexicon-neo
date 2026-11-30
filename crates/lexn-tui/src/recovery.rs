//! Crash recovery: unsaved buffers are copied to `~/.config/lexn/recovery/`.
//!
//! One file per dirty buffer — a JSON header line followed by the buffer bytes.
//! A running editor refreshes the modification time of its files; files that
//! stopped being refreshed belong to a session that ended without saving.

use std::collections::HashMap;
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use lexn_core::{Document, LexEncoding, stable_hash};
use serde::{Deserialize, Serialize};

/// How often a running editor writes / refreshes its recovery files.
pub const INTERVAL: Duration = Duration::from_secs(2);
/// A file left untouched this long has no living owner.
const STALE_AFTER: Duration = Duration::from_secs(30);
const EXTENSION: &str = "recover";

#[derive(Debug, Serialize, Deserialize)]
struct Header {
    path: Option<PathBuf>,
    /// Encoding of the user's `.lex` buffer.
    encoding: String,
    /// `disk_stamp` of the buffer, so a restore still notices outside changes.
    stamp: Option<u64>,
}

#[derive(Debug)]
pub struct Recovery {
    dir: PathBuf,
    /// key → hash of the content last written.
    written: HashMap<String, u64>,
    counter: u32,
}

impl Recovery {
    pub fn new(dir: PathBuf) -> Self {
        Self {
            dir,
            written: HashMap::new(),
            counter: 0,
        }
    }

    fn file(&self, key: &str) -> PathBuf {
        self.dir.join(format!("{key}.{EXTENSION}"))
    }

    /// Write dirty buffers and drop the files of buffers that are clean or closed.
    pub fn snapshot(&mut self, docs: &mut [Document]) -> io::Result<()> {
        let mut live = Vec::new();
        let mut result = Ok(());
        for doc in docs.iter_mut().filter(|d| d.dirty) {
            let key = match &doc.recovery_key {
                Some(key) => key.clone(),
                None => {
                    self.counter += 1;
                    let now = SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .map(|d| d.as_nanos())
                        .unwrap_or(0);
                    let key = format!("{now:x}-{}-{}", std::process::id(), self.counter);
                    doc.recovery_key = Some(key.clone());
                    key
                }
            };
            live.push(key.clone());
            if let Err(e) = self.write(&key, doc) {
                result = Err(e);
            }
        }
        let gone: Vec<String> = self
            .written
            .keys()
            .filter(|key| !live.contains(key))
            .cloned()
            .collect();
        for key in gone {
            let _ = fs::remove_file(self.file(&key));
            self.written.remove(&key);
        }
        result
    }

    fn write(&mut self, key: &str, doc: &Document) -> io::Result<()> {
        let is_lex = doc
            .path
            .as_deref()
            .is_some_and(|p| lexn_io::detect_kind(p) == lexn_io::FileKind::Lex);
        // `.lex` buffers are stored as UTF-8 `.lex`: lossless, formatting included.
        let body = if is_lex {
            lexn_io::encode_lex(doc, LexEncoding::Utf8).map_err(io::Error::other)?
        } else {
            doc.rope.to_string().into_bytes()
        };
        let header = Header {
            path: doc
                .path
                .as_ref()
                .map(|p| std::path::absolute(p).unwrap_or_else(|_| p.clone())),
            encoding: doc.lex_encoding.id().into(),
            stamp: doc.disk_stamp,
        };
        let mut data = serde_json::to_vec(&header).map_err(io::Error::other)?;
        data.push(b'\n');
        data.extend(body);
        let file = self.file(key);
        let hash = stable_hash(&data);
        if self.written.get(key) == Some(&hash) && file.is_file() {
            return File::options()
                .write(true)
                .open(file)?
                .set_modified(SystemTime::now());
        }
        create_private_dir(&self.dir)?;
        lexn_io::write_atomic(&file, &data)?;
        self.written.insert(key.to_string(), hash);
        Ok(())
    }

    /// Remove this session's files (normal quit: saved, or discarded on purpose).
    pub fn clear(&mut self) {
        for key in self.written.keys() {
            let _ = fs::remove_file(self.file(key));
        }
        self.written.clear();
    }

    /// Recovery files whose owner is gone.
    pub fn orphans(&self) -> Vec<PathBuf> {
        self.older_than(STALE_AFTER)
    }

    fn older_than(&self, age: Duration) -> Vec<PathBuf> {
        let Ok(entries) = fs::read_dir(&self.dir) else {
            return Vec::new();
        };
        let mut out: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == EXTENSION))
            .filter(|p| {
                !self
                    .written
                    .keys()
                    .any(|key| p.file_stem().is_some_and(|s| s == key.as_str()))
            })
            .filter(|p| {
                fs::metadata(p)
                    .and_then(|m| m.modified())
                    .ok()
                    .and_then(|t| t.elapsed().ok())
                    .is_some_and(|elapsed| elapsed >= age)
            })
            .collect();
        out.sort();
        out
    }
}

/// Rebuild the unsaved buffer stored in a recovery file.
pub fn restore(file: &Path) -> Option<Document> {
    let data = fs::read(file).ok()?;
    let split = data.iter().position(|b| *b == b'\n')?;
    let header: Header = serde_json::from_slice(&data[..split]).ok()?;
    let body = &data[split + 1..];
    let is_lex = header
        .path
        .as_deref()
        .is_some_and(|p| lexn_io::detect_kind(p) == lexn_io::FileKind::Lex);
    let mut doc = if is_lex {
        lexn_io::decode_lex(body, LexEncoding::Utf8)
    } else {
        Document::from_text(std::str::from_utf8(body).ok()?)
    };
    if let Some(path) = &header.path {
        if !is_lex {
            lexn_io::apply_language_from_path(&mut doc, path);
            doc.syntax_enabled = !doc.language.is_empty();
        }
    }
    doc.path = header.path;
    doc.lex_encoding = LexEncoding::parse(&header.encoding).unwrap_or_default();
    doc.disk_stamp = header.stamp;
    doc.dirty = true;
    Some(doc)
}

/// Unsaved text is private: the directory is readable by the owner only.
fn create_private_dir(dir: &Path) -> io::Result<()> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(tag: &str) -> PathBuf {
        let n = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("lexn-recovery-{tag}-{n}"))
    }

    #[test]
    fn dirty_buffers_survive_and_saved_ones_are_removed() {
        let dir = temp("cycle");
        let mut recovery = Recovery::new(dir.clone());
        let mut docs = vec![Document::new(), Document::new()];
        docs[0].insert("несохранённое");
        docs[0].path = Some(dir.join("note.lex"));
        docs[0].lex_encoding = LexEncoding::Windows1251;
        recovery.snapshot(&mut docs).unwrap();
        recovery.snapshot(&mut docs).unwrap();

        // Our own files are never offered back to us; another session sees them.
        assert!(recovery.older_than(Duration::ZERO).is_empty());
        let found = Recovery::new(dir.clone()).older_than(Duration::ZERO);
        assert_eq!(found.len(), 1);
        let restored = restore(&found[0]).unwrap();
        assert_eq!(restored.rope.to_string(), "несохранённое");
        assert_eq!(restored.lex_encoding, LexEncoding::Windows1251);
        assert!(restored.dirty);
        assert!(Recovery::new(dir.clone()).orphans().is_empty());

        docs[0].dirty = false;
        recovery.snapshot(&mut docs).unwrap();
        assert!(
            Recovery::new(dir.clone())
                .older_than(Duration::ZERO)
                .is_empty()
        );
        let _ = fs::remove_dir_all(&dir);
    }
}
