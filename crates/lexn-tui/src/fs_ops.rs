//! File-manager filesystem ops: copy / move / rename / mkdir / delete.
//!
//! Kept out of `explorer` so path logic is unit-testable without a TUI.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Resolve copy/move destination: if `dst` is an existing directory, place `src`'s
/// basename inside it; otherwise treat `dst` as the final path.
pub fn resolve_dest(src: &Path, dst: &Path) -> PathBuf {
    if dst.is_dir() {
        dst.join(src.file_name().unwrap_or_default())
    } else {
        dst.to_path_buf()
    }
}

/// Copy a file or directory tree to `dst` (final path, not necessarily a dir).
pub fn copy_path(src: &Path, dst: &Path) -> io::Result<()> {
    if src == dst {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "same path"));
    }
    if src.is_dir() {
        copy_dir_recursive(src, dst)
    } else {
        if let Some(parent) = dst.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::copy(src, dst)?;
        Ok(())
    }
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> io::Result<()> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let to = dst.join(entry.file_name());
        let ft = entry.file_type()?;
        if ft.is_dir() {
            copy_dir_recursive(&entry.path(), &to)?;
        } else if ft.is_symlink() {
            // Best-effort: copy link target bytes as a regular file when possible.
            let _ = fs::copy(entry.path(), &to);
        } else {
            fs::copy(entry.path(), &to)?;
        }
    }
    Ok(())
}

/// Rename or move `src` to `dst` (final path).
pub fn move_path(src: &Path, dst: &Path) -> io::Result<()> {
    if src == dst {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "same path"));
    }
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent)?;
    }
    match fs::rename(src, dst) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::CrossesDevices => {
            copy_path(src, dst)?;
            remove_path(src)
        }
        Err(e) => Err(e),
    }
}

/// Create a directory (and parents).
pub fn mkdir_path(path: &Path) -> io::Result<()> {
    fs::create_dir_all(path)
}

/// Remove a file or directory tree.
pub fn remove_path(path: &Path) -> io::Result<()> {
    if path.is_dir() {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    }
}

/// Join `parent` with a user-typed name/path. Absolute paths win as-is.
pub fn join_dest(parent: &Path, typed: &str) -> PathBuf {
    let t = typed.trim();
    let p = PathBuf::from(t);
    if p.is_absolute() {
        p
    } else {
        parent.join(t)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn tmp_dir() -> PathBuf {
        let n = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("lexn-fs-ops-{n}"));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn copy_file_and_rename() {
        let root = tmp_dir();
        let a = root.join("a.txt");
        fs::write(&a, b"hi").unwrap();
        let b = root.join("b.txt");
        copy_path(&a, &b).unwrap();
        assert_eq!(fs::read(&b).unwrap(), b"hi");
        let c = root.join("c.txt");
        move_path(&b, &c).unwrap();
        assert!(!b.exists());
        assert_eq!(fs::read(&c).unwrap(), b"hi");
        remove_path(&a).unwrap();
        remove_path(&c).unwrap();
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn copy_into_directory() {
        let root = tmp_dir();
        let a = root.join("a.txt");
        fs::write(&a, b"x").unwrap();
        let sub = root.join("sub");
        mkdir_path(&sub).unwrap();
        let dest = resolve_dest(&a, &sub);
        copy_path(&a, &dest).unwrap();
        assert!(sub.join("a.txt").is_file());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn resolve_dest_dir_appends_name() {
        let root = tmp_dir();
        let file = root.join("foo.txt");
        fs::write(&file, b"z").unwrap();
        let sub = root.join("d");
        mkdir_path(&sub).unwrap();
        assert_eq!(resolve_dest(&file, &sub), sub.join("foo.txt"));
        assert_eq!(
            resolve_dest(&file, &root.join("other.txt")),
            root.join("other.txt")
        );
        let _ = fs::remove_dir_all(&root);
    }
}
