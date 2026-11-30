//! Lean Unix permission helpers for the file manager / editor (chmod, +x).

use std::fs;
use std::io;
use std::path::Path;

use lexn_i18n::Catalog;
use lexn_io::IoError;

/// Dotfile / dotdir (`..` is not hidden).
pub fn is_hidden_name(name: &str) -> bool {
    name != ".." && name.starts_with('.')
}

/// True when a regular file has any Unix execute bit (dirs never count as “executable *”).
pub fn is_executable_file(path: &Path, is_dir: bool) -> bool {
    if is_dir {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::metadata(path)
            .map(|m| m.permissions().mode() & 0o111 != 0)
            .unwrap_or(false)
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        false
    }
}

/// Read permission bits (mask `0o7777`), or `None` if metadata fails / non-Unix.
pub fn read_mode(path: &Path) -> Option<u32> {
    let meta = fs::metadata(path).ok()?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        Some(meta.permissions().mode() & 0o7777)
    }
    #[cfg(not(unix))]
    {
        let _ = meta;
        None
    }
}

/// Octal string without leading zeros noise (`755`, `644`, `4755`).
pub fn mode_octal(mode: u32) -> String {
    let m = mode & 0o7777;
    if m > 0o777 {
        format!("{m:04o}")
    } else {
        format!("{m:03o}")
    }
}

/// Parse dialog input like `755`, `0755`, or `0o755`.
pub fn parse_octal_mode(s: &str) -> Option<u32> {
    let t = s.trim();
    let t = t
        .strip_prefix("0o")
        .or_else(|| t.strip_prefix("0O"))
        .unwrap_or(t);
    if t.is_empty() || t.len() > 4 {
        return None;
    }
    if !t.chars().all(|c| matches!(c, '0'..='7')) {
        return None;
    }
    u32::from_str_radix(t, 8).ok().map(|m| m & 0o7777)
}

/// Set Unix mode bits. On non-Unix returns `Unsupported`.
pub fn set_mode(path: &Path, mode: u32) -> io::Result<u32> {
    let mode = mode & 0o7777;
    #[cfg(unix)]
    {
        use std::fs::Permissions;
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, Permissions::from_mode(mode))?;
        Ok(mode)
    }
    #[cfg(not(unix))]
    {
        let _ = (path, mode);
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "chmod is Unix-only",
        ))
    }
}

/// Toggle all execute bits (`ugo+x`). Handy after editing a shell script.
pub fn toggle_execute(path: &Path) -> io::Result<u32> {
    let Some(cur) = read_mode(path) else {
        return Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "cannot read mode",
        ));
    };
    let new = if cur & 0o111 != 0 {
        cur & !0o111
    } else {
        cur | 0o111
    };
    set_mode(path, new)
}

/// Human status/error line for `std::io::Error` (permission denied → clear copy).
pub fn describe_io(catalog: &Catalog, err: &io::Error, path: Option<&Path>) -> String {
    let base = match err.kind() {
        io::ErrorKind::PermissionDenied => catalog.t("error.permission").to_string(),
        io::ErrorKind::NotFound => catalog.t("error.not_found").to_string(),
        io::ErrorKind::AlreadyExists => catalog.t("error.exists").to_string(),
        io::ErrorKind::Unsupported => catalog.t("error.chmod_unsupported").to_string(),
        io::ErrorKind::IsADirectory => catalog.t("error.is_dir").to_string(),
        io::ErrorKind::NotADirectory => catalog.t("error.not_dir").to_string(),
        _ => format!("{}: {err}", catalog.t("error.io")),
    };
    match path {
        Some(p) => format!("{base}: {}", p.display()),
        None => base,
    }
}

pub fn describe_lio(catalog: &Catalog, err: &IoError, path: Option<&Path>) -> String {
    match err {
        IoError::Io(e) => describe_io(catalog, e, path),
        IoError::Utf8(_) => catalog.t("error.utf8").to_string(),
        IoError::Unrepresentable { .. } => err.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(unix)]
    use std::fs;
    #[cfg(unix)]
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn hidden_name_rules() {
        assert!(is_hidden_name(".gitignore"));
        assert!(is_hidden_name(".config"));
        assert!(!is_hidden_name(".."));
        assert!(!is_hidden_name("readme.md"));
    }

    #[test]
    fn parse_octal_variants() {
        assert_eq!(parse_octal_mode("755"), Some(0o755));
        assert_eq!(parse_octal_mode("0755"), Some(0o755));
        assert_eq!(parse_octal_mode("0o644"), Some(0o644));
        assert_eq!(parse_octal_mode("999"), None);
        assert_eq!(parse_octal_mode(""), None);
    }

    #[cfg(unix)]
    #[test]
    fn toggle_execute_roundtrip() {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("lexn-chmod-{stamp}"));
        fs::create_dir_all(&dir).unwrap();
        let f = dir.join("script.sh");
        fs::write(&f, b"#!/bin/sh\n").unwrap();
        set_mode(&f, 0o644).unwrap();
        let m1 = toggle_execute(&f).unwrap();
        assert_eq!(m1 & 0o111, 0o111);
        let m2 = toggle_execute(&f).unwrap();
        assert_eq!(m2 & 0o111, 0);
        let _ = fs::remove_dir_all(&dir);
    }
}
