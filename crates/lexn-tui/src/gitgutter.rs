//! Best-effort git line markers (index vs. file on disk, no libgit2).
//!
//! `git diff` would run programs named by the repository (clean filters, external
//! diff, textconv, fsmonitor), so only the raw blob is read and compared here.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::diff_view::{DiffLineKind, unified_diff};

/// Per-line change relative to the index (1-based line numbers in the working file).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GitMark {
    Added,
    Modified,
}

#[derive(Debug, Clone, Default)]
pub struct GitGutter {
    /// path → (line → mark)
    cache: HashMap<PathBuf, HashMap<usize, GitMark>>,
    /// Last refreshed path.
    last_path: Option<PathBuf>,
}

impl GitGutter {
    pub fn clear(&mut self) {
        self.cache.clear();
        self.last_path = None;
    }

    pub fn mark_for(&mut self, path: Option<&Path>, line_1based: usize) -> Option<GitMark> {
        let path = path?;
        if self.last_path.as_deref() != Some(path) {
            self.refresh(path);
        }
        self.cache.get(path)?.get(&line_1based).copied()
    }

    pub fn refresh(&mut self, path: &Path) {
        self.last_path = Some(path.to_path_buf());
        let marks = compute_marks(path).unwrap_or_default();
        self.cache.insert(path.to_path_buf(), marks);
    }

    /// Refresh only when `path` differs from the last queried file.
    pub fn ensure(&mut self, path: &Path) {
        if self.last_path.as_deref() != Some(path) {
            self.refresh(path);
        }
    }

    /// Snapshot of 1-based line → mark for `path` (after refresh).
    pub fn line_marks(&self, path: &Path) -> Option<&HashMap<usize, GitMark>> {
        self.cache.get(path)
    }
}

/// Raw bytes of `<rev>:./<name>` next to `path` (`rev` empty = index). No filters
/// run, and a partial clone is not allowed to fetch missing objects.
pub(crate) fn git_blob(path: &Path, rev: &str) -> Option<String> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let name = path.file_name()?.to_str()?;
    let output = Command::new("git")
        .args(["-c", "core.fsmonitor=false", "cat-file", "blob"])
        .arg(format!("{rev}:./{name}"))
        .env("GIT_NO_LAZY_FETCH", "1")
        .current_dir(parent)
        .output()
        .ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

fn compute_marks(path: &Path) -> Option<HashMap<usize, GitMark>> {
    // Untracked / outside repo → no blob → no marks.
    let old = git_blob(path, "")?;
    let new = std::fs::read_to_string(path).ok()?;
    Some(line_marks_between(&old, &new))
}

/// Mark lines of `new` that were added, or that replace deleted lines of `old`.
pub fn line_marks_between(old: &str, new: &str) -> HashMap<usize, GitMark> {
    let mut map = HashMap::new();
    let mut line = 0usize;
    let mut pending_del = 0usize;
    for entry in unified_diff(old, new) {
        match entry.kind {
            DiffLineKind::Header => {}
            DiffLineKind::Context => {
                line += 1;
                pending_del = 0;
            }
            DiffLineKind::Del => pending_del += 1,
            DiffLineKind::Add => {
                line += 1;
                let mark = if pending_del > 0 {
                    pending_del -= 1;
                    GitMark::Modified
                } else {
                    GitMark::Added
                };
                map.insert(line, mark);
            }
        }
    }
    map
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_added_and_modified_lines() {
        let m = line_marks_between("a\nb\nc\n", "new\na\nB\nc\n");
        assert_eq!(m.get(&1), Some(&GitMark::Added));
        assert_eq!(m.get(&3), Some(&GitMark::Modified));
        assert_eq!(m.len(), 2);
    }

    #[test]
    fn small_edit_in_a_long_file_is_still_marked() {
        let old: String = (0..5000).map(|i| format!("line {i}\n")).collect();
        let new = old.replace("line 2500\n", "changed\n");
        let m = line_marks_between(&old, &new);
        assert_eq!(m.get(&2501), Some(&GitMark::Modified));
        assert_eq!(m.len(), 1);
    }
}
