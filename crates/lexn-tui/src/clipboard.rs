//! Clipboard bridge for the pocket: OSC 52 write + native read/write.
//!
//! Writes never include gutter or syntax spans — callers pass pocket text only.
//! OSC 52 *read* is not portable (security); paste uses OS clipboard tools.

use std::io::{self, Write};
use std::process::{Command, Stdio};

/// Encode `text` as OSC 52 clipboard set (`\x1b]52;c;<base64>\x07`).
pub fn osc52_copy(text: &str) -> io::Result<()> {
    let b64 = base64_encode(text.as_bytes());
    let mut out = io::stdout().lock();
    write!(out, "\x1b]52;c;{b64}\x07")?;
    out.flush()
}

/// Best-effort write to the system clipboard (in addition to OSC 52).
pub fn system_clipboard_write(text: &str) -> bool {
    if cfg!(target_os = "macos") {
        return run_stdin("pbcopy", &[], text);
    }
    if cfg!(windows) {
        // Prefer clip.exe (UTF-16 via PowerShell is more reliable for Unicode).
        if run_stdin_powershell_set(text) {
            return true;
        }
        return run_stdin("clip", &[], text);
    }
    if run_stdin("wl-copy", &[], text) {
        return true;
    }
    if run_stdin("xclip", &["-selection", "clipboard"], text) {
        return true;
    }
    run_stdin("xsel", &["--clipboard", "--input"], text)
}

/// Best-effort read from the system clipboard (macOS / Wayland / X11 / Windows).
pub fn system_clipboard_read() -> Option<String> {
    if cfg!(target_os = "macos") {
        return normalize_clip(run_stdout("pbpaste", &[]));
    }
    if cfg!(windows) {
        // -Raw can emit trailing newlines; normalize CRLF → LF.
        return normalize_clip(run_stdout(
            "powershell",
            &[
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                "[Console]::OutputEncoding = [Text.UTF8Encoding]::UTF8; Get-Clipboard -Raw",
            ],
        ));
    }
    if let Some(s) = run_stdout("wl-paste", &["-n"]) {
        return normalize_clip(Some(s));
    }
    if let Some(s) = run_stdout("xclip", &["-selection", "clipboard", "-o"]) {
        return normalize_clip(Some(s));
    }
    if let Some(s) = run_stdout("xsel", &["--clipboard", "--output"]) {
        return normalize_clip(Some(s));
    }
    None
}

fn normalize_clip(s: Option<String>) -> Option<String> {
    let s = s?;
    let s = s.replace("\r\n", "\n").replace('\r', "\n");
    if s.is_empty() { None } else { Some(s) }
}

fn run_stdin_powershell_set(text: &str) -> bool {
    // Avoid shell injection: pass text via stdin to a script that reads Raw.
    let mut child = match Command::new("powershell")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "$input | Set-Clipboard",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(c) => c,
        Err(_) => return false,
    };
    if let Some(mut stdin) = child.stdin.take() {
        if stdin.write_all(text.as_bytes()).is_err() {
            return false;
        }
    }
    child.wait().map(|s| s.success()).unwrap_or(false)
}

fn run_stdin(cmd: &str, args: &[&str], text: &str) -> bool {
    let mut child = match Command::new(cmd)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(c) => c,
        Err(_) => return false,
    };
    if let Some(mut stdin) = child.stdin.take() {
        if stdin.write_all(text.as_bytes()).is_err() {
            return false;
        }
    }
    child.wait().map(|s| s.success()).unwrap_or(false)
}

fn run_stdout(cmd: &str, args: &[&str]) -> Option<String> {
    let output = Command::new(cmd).args(args).output().ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    if text.is_empty() { None } else { Some(text) }
}

fn base64_encode(data: &[u8]) -> String {
    const TABLE: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = chunk.get(1).copied().unwrap_or(0) as u32;
        let b2 = chunk.get(2).copied().unwrap_or(0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((n >> 6) & 63) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(n & 63) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_hello() {
        assert_eq!(base64_encode(b"Hello"), "SGVsbG8=");
        assert_eq!(base64_encode(b"ab"), "YWI=");
        assert_eq!(base64_encode(b"a"), "YQ==");
    }

    #[test]
    fn normalize_crlf() {
        assert_eq!(
            normalize_clip(Some("a\r\nb\r\n".into())).as_deref(),
            Some("a\nb\n")
        );
    }
}
