//! Open/preview guards: large files, images, likely binaries.

use std::fs::{self, File};
use std::io::Read;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

/// Warn before opening files at or above this size (1 MiB).
pub const WARN_BYTES: u64 = 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenWarnReason {
    Large,
    Image,
    Binary,
}

impl OpenWarnReason {
    pub fn i18n_key(self) -> &'static str {
        match self {
            Self::Large => "explorer.warn_large",
            Self::Image => "explorer.warn_image",
            Self::Binary => "explorer.warn_binary",
        }
    }
}

pub fn is_image_path(path: &Path) -> bool {
    matches!(
        path.extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_ascii_lowercase())
            .as_deref(),
        Some(
            "png"
                | "jpg"
                | "jpeg"
                | "gif"
                | "webp"
                | "bmp"
                | "ico"
                | "tif"
                | "tiff"
                | "heic"
                | "avif"
                | "psd"
                | "svg"
        )
    )
}

pub fn is_known_binary_ext(path: &Path) -> bool {
    matches!(
        path.extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_ascii_lowercase())
            .as_deref(),
        Some(
            "exe"
                | "dll"
                | "so"
                | "dylib"
                | "o"
                | "a"
                | "lib"
                | "wasm"
                | "bin"
                | "class"
                | "jar"
                | "zip"
                | "gz"
                | "xz"
                | "7z"
                | "rar"
                | "tar"
                | "pdf"
                | "woff"
                | "woff2"
                | "ttf"
                | "otf"
                | "mp3"
                | "mp4"
                | "mov"
                | "mkv"
                | "avi"
        )
    )
}

/// Probe whether the file looks binary (NUL in the first chunk).
pub fn looks_binary(path: &Path) -> bool {
    if is_image_path(path) || is_known_binary_ext(path) {
        return true;
    }
    let Ok(mut f) = File::open(path) else {
        return false;
    };
    let mut buf = [0u8; 8192];
    let Ok(n) = f.read(&mut buf) else {
        return false;
    };
    buf[..n].contains(&0)
}

pub fn file_size(path: &Path) -> Option<u64> {
    std::fs::metadata(path).ok().map(|m| m.len())
}

/// Reasons to confirm before opening into the editor.
pub fn open_warn(path: &Path) -> Option<OpenWarnReason> {
    if !path.is_file() {
        return None;
    }
    if is_image_path(path) {
        return Some(OpenWarnReason::Image);
    }
    if is_known_binary_ext(path) || looks_binary(path) {
        return Some(OpenWarnReason::Binary);
    }
    if file_size(path).is_some_and(|n| n >= WARN_BYTES) {
        return Some(OpenWarnReason::Large);
    }
    None
}

#[derive(Debug, Clone, Default)]
pub struct PreviewPayload {
    pub body: String,
    /// Styled Markdown render (empty → paint `body` as plain text).
    pub rich: Vec<crate::md_preview::RichLine>,
    /// Markdown source of `rich`, to lay tables out for the pane width.
    pub source: Option<String>,
    pub bytes: u64,
    pub reason: Option<OpenWarnReason>,
    pub is_dir: bool,
    pub error: bool,
    /// True when `rich` is a rendered Markdown view.
    pub markdown: bool,
}

impl PreviewPayload {
    pub fn line_count(&self) -> usize {
        if !self.rich.is_empty() {
            self.rich.len()
        } else {
            self.body.lines().count().max(1)
        }
    }

    /// Rendered Markdown fitted to `width` cells.
    pub fn rich_at(&self, width: usize) -> Vec<crate::md_preview::RichLine> {
        match &self.source {
            Some(src) => crate::md_preview::render_markdown_at(src, 400, width),
            None => self.rich.clone(),
        }
    }

    /// Screen rows after soft-wrap at `width` (word-preferring via `wrap_plain`).
    pub fn visual_line_count(&self, width: usize, soft_wrap: bool) -> usize {
        let width = width.max(1);
        if !self.rich.is_empty() {
            return self
                .rich_at(width)
                .iter()
                .map(|l| {
                    if !soft_wrap || l.table {
                        1
                    } else {
                        crate::soft_wrap::wrap_plain(&l.plain(), width).len().max(1)
                    }
                })
                .sum();
        }
        if !soft_wrap {
            return self.line_count();
        }
        if self.body.is_empty() {
            return 1;
        }
        self.body
            .lines()
            .map(|l| crate::soft_wrap::wrap_plain(l, width).len().max(1))
            .sum::<usize>()
            .max(1)
    }
}

/// Cap for recursive directory size / listing (keeps Space snappy on huge trees).
pub const DIR_SCAN_MAX_ENTRIES: usize = 8_000;

/// Result of a bounded directory walk.
#[derive(Debug, Clone)]
pub struct DirScan {
    pub bytes: u64,
    pub files: usize,
    pub dirs: usize,
    /// True when we stopped early at [`DIR_SCAN_MAX_ENTRIES`].
    pub truncated: bool,
    /// Child names for Quick Look (sorted, dirs first).
    pub children: Vec<String>,
}

/// Walk `path` for total size + child names (skips common junk dirs).
pub fn scan_dir(path: &Path, skip_dirs: &[&str]) -> DirScan {
    let mut bytes = 0u64;
    let mut files = 0usize;
    let mut dirs = 0usize;
    let mut entries = 0usize;
    let mut truncated = false;
    let mut children: Vec<(bool, String)> = Vec::new();

    if let Ok(rd) = fs::read_dir(path) {
        for ent in rd.flatten() {
            let name = ent.file_name().to_string_lossy().into_owned();
            let p = ent.path();
            let is_dir = p.is_dir();
            children.push((is_dir, name.clone()));
            if is_dir {
                dirs += 1;
                if skip_dirs.contains(&name.as_str()) {
                    continue;
                }
                let sub = scan_dir_accum(&p, skip_dirs, &mut entries, DIR_SCAN_MAX_ENTRIES);
                bytes = bytes.saturating_add(sub.0);
                files = files.saturating_add(sub.1);
                dirs = dirs.saturating_add(sub.2);
                if sub.3 {
                    truncated = true;
                    break;
                }
            } else {
                files += 1;
                entries = entries.saturating_add(1);
                if let Ok(meta) = ent.metadata() {
                    bytes = bytes.saturating_add(meta.len());
                }
                if entries >= DIR_SCAN_MAX_ENTRIES {
                    truncated = true;
                    break;
                }
            }
        }
    }
    children.sort_by(|a, b| match (a.0, b.0) {
        (true, false) => std::cmp::Ordering::Less,
        (false, true) => std::cmp::Ordering::Greater,
        _ => a.1.to_lowercase().cmp(&b.1.to_lowercase()),
    });
    let child_names: Vec<String> = children
        .into_iter()
        .take(200)
        .map(|(is_dir, n)| if is_dir { format!("{n}/") } else { n })
        .collect();
    DirScan {
        bytes,
        files,
        dirs,
        truncated,
        children: child_names,
    }
}

fn scan_dir_accum(
    path: &Path,
    skip_dirs: &[&str],
    entries: &mut usize,
    max: usize,
) -> (u64, usize, usize, bool) {
    let mut bytes = 0u64;
    let mut files = 0usize;
    let mut dirs = 0usize;
    let Ok(rd) = fs::read_dir(path) else {
        return (0, 0, 0, false);
    };
    for ent in rd.flatten() {
        if *entries >= max {
            return (bytes, files, dirs, true);
        }
        let name = ent.file_name().to_string_lossy().into_owned();
        let p = ent.path();
        if p.is_dir() {
            dirs += 1;
            if skip_dirs.contains(&name.as_str()) {
                continue;
            }
            let sub = scan_dir_accum(&p, skip_dirs, entries, max);
            bytes = bytes.saturating_add(sub.0);
            files = files.saturating_add(sub.1);
            dirs = dirs.saturating_add(sub.2);
            if sub.3 {
                return (bytes, files, dirs, true);
            }
        } else {
            *entries += 1;
            files += 1;
            if let Ok(meta) = ent.metadata() {
                bytes = bytes.saturating_add(meta.len());
            }
        }
    }
    (bytes, files, dirs, false)
}

/// Load a short text preview for Quick Look.
/// Directory scans honor `skip_dirs` (e.g. `target` / `node_modules`).
pub fn load_preview_with_skip(path: &Path, max_chars: usize, skip_dirs: &[&str]) -> PreviewPayload {
    if path.is_dir() {
        let scan = scan_dir(path, skip_dirs);
        let trunc = if scan.truncated { "…" } else { "" };
        let mut body = format!(
            "{} · {} files · {} dirs{trunc}\n\n",
            format_size(scan.bytes),
            scan.files,
            scan.dirs
        );
        for c in &scan.children {
            body.push_str(c);
            body.push('\n');
            if body.len() >= max_chars {
                body.push('…');
                break;
            }
        }
        return PreviewPayload {
            body,
            bytes: scan.bytes,
            is_dir: true,
            ..PreviewPayload::default()
        };
    }
    if !path.is_file() {
        return PreviewPayload {
            error: true,
            ..PreviewPayload::default()
        };
    }
    let bytes = file_size(path).unwrap_or(0);
    let Ok(raw) = std::fs::read(path) else {
        return PreviewPayload {
            bytes,
            error: true,
            ..PreviewPayload::default()
        };
    };

    if is_image_path(path) {
        return PreviewPayload {
            bytes,
            reason: Some(OpenWarnReason::Image),
            body: hex_dump(&raw, 12),
            ..PreviewPayload::default()
        };
    }
    if is_known_binary_ext(path) || raw[..raw.len().min(8192)].contains(&0) {
        return PreviewPayload {
            bytes,
            reason: Some(OpenWarnReason::Binary),
            body: hex_dump(&raw, 16),
            ..PreviewPayload::default()
        };
    }
    let reason = if bytes >= WARN_BYTES {
        Some(OpenWarnReason::Large)
    } else {
        None
    };
    let lossy = String::from_utf8_lossy(&raw);
    let body: String = lossy.chars().take(max_chars).collect();

    if crate::md_preview::is_markdown_path(path) {
        let rich = crate::md_preview::render_markdown(&body, 400);
        let plain = rich
            .iter()
            .map(|l| l.plain())
            .collect::<Vec<_>>()
            .join("\n");
        return PreviewPayload {
            body: plain,
            rich,
            source: Some(body),
            bytes,
            reason,
            is_dir: false,
            error: false,
            markdown: true,
        };
    }

    PreviewPayload {
        body,
        rich: Vec::new(),
        source: None,
        bytes,
        reason,
        is_dir: false,
        error: false,
        markdown: false,
    }
}

/// Compact hex+ASCII dump for binary / image Quick Look.
pub fn hex_dump(data: &[u8], max_lines: usize) -> String {
    hex_dump_at(data, 0, max_lines)
}

/// Same as [`hex_dump`] but offsets are reported relative to `base_offset`
/// (used when the caller has already sliced the buffer for scrolling).
pub fn hex_dump_at(data: &[u8], base_offset: usize, max_lines: usize) -> String {
    let mut out = String::new();
    let chunk = 16usize;
    for (line_i, row) in data.chunks(chunk).enumerate() {
        if line_i >= max_lines {
            out.push_str("…\n");
            break;
        }
        let off = base_offset + line_i * chunk;
        out.push_str(&format!("{off:08x}  "));
        for (i, b) in row.iter().enumerate() {
            out.push_str(&format!("{b:02x} "));
            if i == 7 {
                out.push(' ');
            }
        }
        for _ in row.len()..chunk {
            out.push_str("   ");
        }
        if row.len() <= 8 {
            out.push(' ');
        }
        out.push_str(" |");
        for b in row {
            let c = if b.is_ascii_graphic() || *b == b' ' {
                *b as char
            } else {
                '.'
            };
            out.push(c);
        }
        out.push_str("|\n");
    }
    out
}

pub fn format_size(n: u64) -> String {
    const K: f64 = 1024.0;
    let n = n as f64;
    if n < K {
        format!("{n:.0} B")
    } else if n < K * K {
        format!("{:.1} KiB", n / K)
    } else if n < K * K * K {
        format!("{:.1} MiB", n / (K * K))
    } else {
        format!("{:.1} GiB", n / (K * K * K))
    }
}

/// Unix `rwxr-xr-x`-style mode; non-Unix returns a short placeholder.
pub fn format_permissions(path: &Path) -> String {
    let Ok(meta) = std::fs::metadata(path) else {
        return "---------".into();
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = meta.permissions().mode();
        let mut s = String::with_capacity(9);
        let bits = [
            (0o400, 'r'),
            (0o200, 'w'),
            (0o100, 'x'),
            (0o040, 'r'),
            (0o020, 'w'),
            (0o010, 'x'),
            (0o004, 'r'),
            (0o002, 'w'),
            (0o001, 'x'),
        ];
        for (bit, ch) in bits {
            s.push(if mode & bit != 0 { ch } else { '-' });
        }
        s
    }
    #[cfg(not(unix))]
    {
        if meta.permissions().readonly() {
            "r--r--r--".into()
        } else {
            "rw-rw-rw-".into()
        }
    }
}

/// Compact local-ish stamp from mtime: `MM-DD HH:MM` (UTC). Empty if unknown.
pub fn format_mtime_short(path: &Path) -> String {
    let Ok(meta) = fs::metadata(path) else {
        return String::new();
    };
    let Ok(modified) = meta.modified() else {
        return String::new();
    };
    format_system_time_short(modified)
}

fn format_system_time_short(t: SystemTime) -> String {
    let Ok(dur) = t.duration_since(UNIX_EPOCH) else {
        return String::new();
    };
    let secs = dur.as_secs();
    let days = (secs / 86_400) as i64;
    let tod = secs % 86_400;
    let hour = tod / 3600;
    let min = (tod % 3600) / 60;
    let (y, m, d) = civil_from_days(days + 719_468); // Unix epoch civil algorithm
    let _ = y; // year omitted for status width
    format!("{m:02}-{d:02} {hour:02}:{min:02}")
}

/// Days → proleptic Gregorian (y, m, d). `z` = days since 0000-03-01 (see Howard Hinnant).
fn civil_from_days(z: i64) -> (i32, u32, u32) {
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = (yoe as i64 + era * 400) as i32;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = (if mp < 10 { mp + 3 } else { mp - 9 }) as u32;
    let y = if m <= 2 { y + 1 } else { y };
    (y, m, d)
}

/// FAR-style status: `MM-DD HH:MM · 45.3 KiB · rw-r--r--` / `<DIR>` (+ optional measured size).
pub fn format_entry_status(path: &Path) -> String {
    format_entry_status_ex(path, None)
}

/// `dir_bytes`: measured recursive size from Space-scan (dirs only).
pub fn format_entry_status_ex(path: &Path, dir_bytes: Option<u64>) -> String {
    let perms = format_permissions(path);
    let mtime = format_mtime_short(path);
    let mt = if mtime.is_empty() {
        String::new()
    } else {
        format!("{mtime} · ")
    };
    if path.is_dir() {
        if let Some(n) = dir_bytes {
            format!("{mt}{} · <DIR> · {perms}", format_size(n))
        } else {
            format!("{mt}<DIR> · {perms}")
        }
    } else if let Some(n) = file_size(path) {
        format!("{mt}{} · {perms}", format_size(n))
    } else {
        format!("{mt}{perms}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn hex_dump_has_offset() {
        let s = hex_dump(b"Hello, world!!!!", 2);
        assert!(s.contains("00000000"));
        assert!(s.contains("Hello,"));
    }

    #[test]
    fn image_and_large_warn() {
        assert!(is_image_path(Path::new("shot.PNG")));
        let dir = std::env::temp_dir().join("lexn_risk_test");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let img = dir.join("shot.png");
        fs::write(&img, b"not really an image").unwrap();
        assert_eq!(open_warn(&img), Some(OpenWarnReason::Image));
        let p = dir.join("big.txt");
        fs::write(&p, vec![b'a'; WARN_BYTES as usize]).unwrap();
        assert_eq!(open_warn(&p), Some(OpenWarnReason::Large));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn entry_status_has_size_or_dir() {
        let dir = std::env::temp_dir().join("lexn_status_test");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let f = dir.join("a.txt");
        fs::write(&f, b"hello").unwrap();
        let s = format_entry_status(&f);
        assert!(s.contains("B") || s.contains("KiB"), "{s}");
        assert_eq!(format_permissions(&f).chars().count(), 9);
        let d = format_entry_status(&dir);
        assert!(d.contains("<DIR>"), "{d}");
        let with = format_entry_status_ex(&dir, Some(5));
        assert!(with.contains("5") && with.contains("<DIR>"), "{with}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn scan_dir_sums_nested_files() {
        let dir = std::env::temp_dir().join("lexn_scan_dir_test");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("sub")).unwrap();
        fs::write(dir.join("a.txt"), b"12345").unwrap();
        fs::write(dir.join("sub/b.txt"), b"xyz").unwrap();
        let scan = scan_dir(&dir, &[]);
        assert_eq!(scan.bytes, 8);
        assert!(scan.files >= 2);
        assert!(!scan.children.is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn civil_unix_epoch_is_1970_01_01() {
        let (y, m, d) = civil_from_days(719_468);
        assert_eq!((y, m, d), (1970, 1, 1));
    }
}
