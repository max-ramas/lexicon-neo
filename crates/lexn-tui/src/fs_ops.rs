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
    if same_file(src, dst) {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "same path"));
    }
    if src.is_dir() {
        if is_inside(dst, src) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "cannot copy a directory into itself",
            ));
        }
        copy_dir_recursive(src, dst)
    } else {
        if let Some(parent) = dst.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::copy(src, dst)?;
        Ok(())
    }
}

/// Do both paths name the same existing file? (`a` vs `./a`, links, letter case.)
pub fn same_file(a: &Path, b: &Path) -> bool {
    if a == b {
        return true;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        matches!(
            (fs::metadata(a), fs::metadata(b)),
            (Ok(x), Ok(y)) if x.dev() == y.dev() && x.ino() == y.ino()
        )
    }
    #[cfg(not(unix))]
    {
        matches!((fs::canonicalize(a), fs::canonicalize(b)), (Ok(x), Ok(y)) if x == y)
    }
}

/// Is `dst` (which may not exist yet) located within the directory `dir`?
fn is_inside(dst: &Path, dir: &Path) -> bool {
    let Ok(dir) = fs::canonicalize(dir) else {
        return false;
    };
    let absolute = std::path::absolute(dst).unwrap_or_else(|_| dst.to_path_buf());
    absolute
        .ancestors()
        .find_map(|a| fs::canonicalize(a).ok())
        .is_some_and(|existing| existing.starts_with(&dir))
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
            copy_symlink(&entry.path(), &to)?;
        } else {
            fs::copy(entry.path(), &to)?;
        }
    }
    Ok(())
}

/// Recreate a symlink as a symlink. An existing destination is not replaced.
#[cfg(unix)]
fn copy_symlink(src: &Path, dst: &Path) -> io::Result<()> {
    std::os::unix::fs::symlink(fs::read_link(src)?, dst)
}

/// Creating links needs extra rights on Windows: copy the target, report failures.
#[cfg(not(unix))]
fn copy_symlink(src: &Path, dst: &Path) -> io::Result<()> {
    fs::copy(src, dst).map(|_| ())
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
            // The source is removed only after every entry was copied.
            if fs::symlink_metadata(src)?.file_type().is_symlink() {
                copy_symlink(src, dst)?;
            } else {
                copy_path(src, dst)?;
            }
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
    if p.is_absolute() { p } else { parent.join(t) }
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

    #[test]
    fn copy_onto_itself_keeps_content() {
        let root = tmp_dir();
        let a = root.join("a.txt");
        fs::write(&a, b"keep").unwrap();
        assert!(copy_path(&a, &root.join(".").join("a.txt")).is_err());
        assert_eq!(fs::read(&a).unwrap(), b"keep");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn copy_directory_into_itself_is_refused() {
        let root = tmp_dir();
        let dir = root.join("d");
        mkdir_path(&dir).unwrap();
        fs::write(dir.join("f"), b"x").unwrap();
        assert!(copy_path(&dir, &dir.join("sub").join("copy")).is_err());
        assert!(!dir.join("sub").exists());
        let _ = fs::remove_dir_all(&root);
    }
}
