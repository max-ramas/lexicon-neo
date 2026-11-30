//! Best-effort git line markers via `git diff` (no libgit2).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Per-line change relative to HEAD (1-based line numbers in the working file).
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

/// `git` for read-only queries. Opening a file must not execute programs named in
/// the surrounding repository's config (`core.fsmonitor`, external diff, textconv).
pub(crate) fn git_command() -> Command {
    let mut cmd = Command::new("git");
    cmd.args(["-c", "core.fsmonitor=false"]);
    cmd
}

fn compute_marks(path: &Path) -> Option<HashMap<usize, GitMark>> {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let file_name = path.file_name()?.to_str()?;

    // Untracked / outside repo → no marks.
    let status = git_command()
        .args(["rev-parse", "--is-inside-work-tree"])
        .current_dir(parent)
        .output()
        .ok()?;
    if !status.status.success() {
        return None;
    }

    let output = git_command()
        .args([
            "diff",
            "--no-color",
            "--no-ext-diff",
            "--no-textconv",
            "-U0",
            "--",
            file_name,
        ])
        .current_dir(parent)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    Some(parse_unified_diff(&text))
}

/// Parse `@@ -old,oldcount +new,newcounter @@` hunks into new-file line marks.
pub fn parse_unified_diff(diff: &str) -> HashMap<usize, GitMark> {
    let mut map = HashMap::new();
    let mut new_line = 0usize;
    let mut in_hunk = false;

    for line in diff.lines() {
        if let Some(rest) = line.strip_prefix("@@") {
            // @@ -a,b +c,d @@
            if let Some(plus) = rest.split_whitespace().find(|s| s.starts_with('+')) {
                let body = plus.trim_start_matches('+');
                let start = body
                    .split(',')
                    .next()
                    .and_then(|s| s.parse::<usize>().ok())
                    .unwrap_or(1);
                new_line = start;
                in_hunk = true;
            }
            continue;
        }
        if !in_hunk {
            continue;
        }
        if line.starts_with('+') && !line.starts_with("+++") {
            // Pure add vs modify: if previous context had a '-', treat as Modified.
            // With -U0, a change is often `-old` then `+new` at same conceptual place.
            // Heuristic: if we just saw a deletion for this hunk position, mark Modified.
            let mark = GitMark::Added;
            map.insert(new_line, mark);
            new_line += 1;
        } else if line.starts_with('-') && !line.starts_with("---") {
            // Deletion only — no working-file line; mark next + as Modified if same offset.
            // Stash intent via a sentinel at new_line (which hasn't advanced).
            map.entry(new_line).or_insert(GitMark::Modified);
        } else if line.starts_with(' ') {
            new_line += 1;
        }
    }

    // Second pass refinement: lines that had a pending delete then add → Modified.
    // The entry().or_insert(Modified) before + makes Added overwrite — fix:
    // Re-parse with pairing.
    map.clear();
    new_line = 0;
    in_hunk = false;
    let mut pending_del = false;
    for line in diff.lines() {
        if let Some(rest) = line.strip_prefix("@@") {
            if let Some(plus) = rest.split_whitespace().find(|s| s.starts_with('+')) {
                let body = plus.trim_start_matches('+');
                new_line = body
                    .split(',')
                    .next()
                    .and_then(|s| s.parse::<usize>().ok())
                    .unwrap_or(1);
                in_hunk = true;
                pending_del = false;
            }
            continue;
        }
        if !in_hunk {
            continue;
        }
        if line.starts_with('+') && !line.starts_with("+++") {
            map.insert(
                new_line,
                if pending_del {
                    GitMark::Modified
                } else {
                    GitMark::Added
                },
            );
            pending_del = false;
            new_line += 1;
        } else if line.starts_with('-') && !line.starts_with("---") {
            pending_del = true;
        } else if line.starts_with(' ') {
            pending_del = false;
            new_line += 1;
        }
    }
    map
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_add_and_modify() {
        let diff = "\
diff --git a/f b/f
--- a/f
+++ b/f
@@ -1,0 +1,2 @@
+hello
+world
@@ -5 +7 @@
-old
+new
";
        let m = parse_unified_diff(diff);
        assert_eq!(m.get(&1), Some(&GitMark::Added));
        assert_eq!(m.get(&2), Some(&GitMark::Added));
        assert_eq!(m.get(&7), Some(&GitMark::Modified));
    }
}
