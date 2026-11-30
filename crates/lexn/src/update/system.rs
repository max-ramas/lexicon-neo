//! Transport for builds without a TLS stack: the system `curl`, else `wget`
//! (BusyBox or GNU). The tool only moves bytes. What is reported to the user is
//! still decided by the minisign signature checked in the parent module.

use std::io::{ErrorKind, Read};
use std::process::{Command, Stdio};

use anyhow::{Context, Result, anyhow, bail};

use super::{MAX_RESPONSE_BYTES, TIMEOUT_SECS};

/// Room for the status line curl appends after the body.
const TRAILER_BYTES: u64 = 8;
const MAX_STDERR_BYTES: u64 = 64 * 1024;

#[derive(Debug, Clone, Copy)]
enum Tool {
    Curl,
    Wget,
}

impl Tool {
    fn args(self, url: &str, user_agent: &str) -> Vec<String> {
        let timeout = TIMEOUT_SECS.to_string();
        let args: &[&str] = match self {
            Tool::Curl => &[
                "--silent",
                "--show-error",
                "--location",
                "--proto",
                "=https",
                "--proto-redir",
                "=https",
                "--max-time",
                &timeout,
                "--user-agent",
                user_agent,
                "--write-out",
                "\n%{http_code}",
                url,
            ],
            // `-S` prints the status lines; `-q` would hide them in GNU wget.
            Tool::Wget => &["-S", "-T", &timeout, "-U", user_agent, "-O", "-", url],
        };
        args.iter().map(|a| a.to_string()).collect()
    }
}

struct Output {
    success: bool,
    stdout: Vec<u8>,
    stderr: String,
}

/// `None` when the program is not installed.
fn execute(program: &str, args: &[String]) -> Result<Option<Output>> {
    let spawned = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn();
    let mut child = match spawned {
        Ok(child) => child,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e).with_context(|| format!("running {program}")),
    };
    let mut pipe = child.stderr.take().context("no stderr pipe")?;
    let errors = std::thread::spawn(move || {
        let mut text = Vec::new();
        let _ = (&mut pipe).take(MAX_STDERR_BYTES).read_to_end(&mut text);
        let _ = std::io::copy(&mut pipe, &mut std::io::sink());
        String::from_utf8_lossy(&text).into_owned()
    });
    let limit = MAX_RESPONSE_BYTES + 1 + TRAILER_BYTES;
    let mut stdout = Vec::new();
    let read = child
        .stdout
        .take()
        .context("no stdout pipe")?
        .take(limit)
        .read_to_end(&mut stdout);
    if read.is_err() || stdout.len() as u64 == limit {
        let _ = child.kill();
    }
    let status = child
        .wait()
        .with_context(|| format!("waiting for {program}"))?;
    let stderr = errors.join().unwrap_or_default();
    read.with_context(|| format!("reading from {program}"))?;
    if stdout.len() as u64 == limit {
        bail!("response is too large");
    }
    Ok(Some(Output {
        success: status.success(),
        stdout,
        stderr,
    }))
}

fn last_line(text: &str) -> &str {
    text.lines()
        .rev()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or("no error message")
}

fn parse_curl(mut out: Output) -> Result<(u16, Vec<u8>)> {
    if !out.success {
        bail!("curl failed: {}", last_line(&out.stderr));
    }
    let split = out
        .stdout
        .iter()
        .rposition(|&b| b == b'\n')
        .context("curl printed no status")?;
    let status = std::str::from_utf8(&out.stdout[split + 1..])
        .ok()
        .and_then(|s| s.parse().ok())
        .context("curl printed no status")?;
    out.stdout.truncate(split);
    Ok((status, out.stdout))
}

/// The status of the last response in `wget -S` output (after any redirects).
fn wget_status(stderr: &str) -> Option<u16> {
    stderr
        .lines()
        .filter_map(|line| line.trim_start().strip_prefix("HTTP/"))
        .filter_map(|rest| rest.split_whitespace().nth(1)?.parse().ok())
        .next_back()
}

fn parse_wget(out: Output) -> Result<(u16, Vec<u8>)> {
    match wget_status(&out.stderr) {
        // A cut connection must not pass for a complete answer.
        Some(200) if !out.success => bail!("wget failed: {}", last_line(&out.stderr)),
        Some(status) => Ok((status, out.stdout)),
        None => Err(anyhow!("wget failed: {}", last_line(&out.stderr))),
    }
}

fn get_with(curl: &str, wget: &str, url: &str, user_agent: &str) -> Result<(u16, Vec<u8>)> {
    if let Some(out) = execute(curl, &Tool::Curl.args(url, user_agent))? {
        return parse_curl(out);
    }
    if let Some(out) = execute(wget, &Tool::Wget.args(url, user_agent))? {
        return parse_wget(out);
    }
    bail!("this build checks for updates with curl or wget, and neither is installed")
}

/// `(status, body)`; the body is cut one byte past the size limit.
pub(super) fn get(url: &str, user_agent: &str) -> Result<(u16, Vec<u8>)> {
    get_with("curl", "wget", url, user_agent)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn output(success: bool, stdout: &str, stderr: &str) -> Output {
        Output {
            success,
            stdout: stdout.into(),
            stderr: stderr.into(),
        }
    }

    #[test]
    fn curl_status_follows_the_body() {
        let (status, body) = parse_curl(output(true, "{\"a\":1}\n\n200", "")).unwrap();
        assert_eq!((status, body.as_slice()), (200, &b"{\"a\":1}\n"[..]));
        let (status, body) = parse_curl(output(true, "\n204", "")).unwrap();
        assert_eq!((status, body.len()), (204, 0));
        assert!(parse_curl(output(false, "\n000", "curl: (6) no host")).is_err());
    }

    #[test]
    fn wget_status_comes_from_the_server_headers() {
        let redirected = "  HTTP/1.1 302 Found\n  Location: x\n  HTTP/2 200 OK\n";
        assert_eq!(wget_status(redirected), Some(200));
        let missing = "  HTTP/1.1 404 Not Found\n\
                       wget: server returned error: HTTP/1.1 404 Not Found\n";
        assert_eq!(parse_wget(output(false, "", missing)).unwrap().0, 404);
        assert!(parse_wget(output(false, "{", "  HTTP/1.1 200 OK\nwget: timed out")).is_err());
        assert!(parse_wget(output(false, "", "wget: bad address")).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn falls_back_to_wget_and_limits_the_answer() {
        use std::os::unix::fs::PermissionsExt;

        let dir = std::env::temp_dir().join(format!("lexn-transport-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let script = |name: &str, body: &str| {
            let path = dir.join(name);
            std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
            path.to_string_lossy().into_owned()
        };
        let absent = dir.join("absent").to_string_lossy().into_owned();
        let wget = script("wget", "echo '  HTTP/1.1 200 OK' >&2; printf hello");
        let (status, body) = get_with(&absent, &wget, "https://x.invalid/", "t/1").unwrap();
        assert_eq!((status, body.as_slice()), (200, &b"hello"[..]));

        let huge = script("huge", "head -c 1000000 /dev/zero");
        let error = get_with(&absent, &huge, "https://x.invalid/", "t/1").unwrap_err();
        assert!(error.to_string().contains("too large"), "{error}");

        let error = get_with(&absent, &absent, "https://x.invalid/", "t/1").unwrap_err();
        assert!(error.to_string().contains("neither"), "{error}");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
