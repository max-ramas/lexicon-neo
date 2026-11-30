//! MC/FAR-style Ctrl+O: leave the TUI, run an interactive `$SHELL`, return.
//!
//! No PTY emulator — the real terminal is restored, so aliases, fzf, htop, etc. work natively.
//!
//! While the shell owns the tty, lexn cannot see keys. To make **Ctrl+O toggle**
//! (MC ideology), we inject a shell bind: Ctrl+O → `exit`, so the second Ctrl+O
//! ends the child and lexn resumes. `exit` / Ctrl+D still work.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
#[cfg(not(windows))]
use std::time::{SystemTime, UNIX_EPOCH};

/// Print the return hint and spawn an interactive shell in `cwd`.
pub fn run_interactive_shell(cwd: &Path) -> io::Result<i32> {
    let mut out = io::stdout();
    writeln!(out)?;
    writeln!(
        out,
        "── lexn suspended ──  Ctrl+O (or exit / Ctrl+D) to return."
    )?;
    writeln!(out, "cwd: {}", cwd.display())?;
    writeln!(out)?;
    out.flush()?;

    let prep = prepare_shell()?;
    let mut cmd = Command::new(&prep.program);
    cmd.args(&prep.args);
    cmd.current_dir(cwd);
    cmd.env("LEXN_ACTIVE", "1");
    for (k, v) in &prep.envs {
        cmd.env(k, v);
    }
    cmd.stdin(std::process::Stdio::inherit());
    cmd.stdout(std::process::Stdio::inherit());
    cmd.stderr(std::process::Stdio::inherit());

    let status = cmd.status()?;
    drop(prep); // remove temp rc / ZDOTDIR
    Ok(status.code().unwrap_or(1))
}

struct ShellPrep {
    program: String,
    args: Vec<String>,
    envs: Vec<(String, String)>,
    /// Temp paths to delete after the shell exits.
    cleanup: Vec<PathBuf>,
}

impl Drop for ShellPrep {
    fn drop(&mut self) {
        for p in self.cleanup.drain(..).rev() {
            if p.is_dir() {
                let _ = fs::remove_dir_all(&p);
            } else {
                let _ = fs::remove_file(&p);
            }
        }
    }
}

fn prepare_shell() -> io::Result<ShellPrep> {
    #[cfg(windows)]
    {
        if let Ok(ps) = std::env::var("LEXN_SHELL") {
            return Ok(ShellPrep {
                program: ps,
                args: Vec::new(),
                envs: Vec::new(),
                cleanup: Vec::new(),
            });
        }
        if which_exists("pwsh") {
            return Ok(ShellPrep {
                program: "pwsh".into(),
                args: vec!["-NoLogo".into()],
                envs: Vec::new(),
                cleanup: Vec::new(),
            });
        }
        if which_exists("powershell") {
            return Ok(ShellPrep {
                program: "powershell".into(),
                args: vec!["-NoLogo".into(), "-NoProfile".into()],
                envs: Vec::new(),
                cleanup: Vec::new(),
            });
        }
        let comspec = std::env::var("COMSPEC").unwrap_or_else(|_| "cmd.exe".into());
        Ok(ShellPrep {
            program: comspec,
            args: Vec::new(),
            envs: Vec::new(),
            cleanup: Vec::new(),
        })
    }

    #[cfg(not(windows))]
    {
        let shell = std::env::var("LEXN_SHELL")
            .or_else(|_| std::env::var("SHELL"))
            .unwrap_or_else(|_| "/bin/sh".into());
        let base = Path::new(&shell)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("sh");

        match base {
            "zsh" => prepare_zsh(&shell),
            "bash" => prepare_bash(&shell),
            "fish" => prepare_fish(&shell),
            _ => Ok(ShellPrep {
                program: shell,
                args: vec!["-i".into()],
                envs: Vec::new(),
                cleanup: Vec::new(),
            }),
        }
    }
}

#[cfg(not(windows))]
fn prepare_zsh(shell: &str) -> io::Result<ShellPrep> {
    let dir = temp_workdir("zsh")?;
    let rc = dir.join(".zshrc");
    let user_zdot = std::env::var("ZDOTDIR")
        .unwrap_or_else(|_| std::env::var("HOME").unwrap_or_else(|_| ".".into()));
    // Source the user's rc first, then bind Ctrl+O → exit (toggle return).
    let body = format!(
        "[[ -f {user}/.zshrc ]] && source {user}/.zshrc\n\
         bindkey -s '^O' 'exit\\n' 2>/dev/null || true\n",
        user = shell_single_quote(&user_zdot),
    );
    fs::write(&rc, body)?;
    Ok(ShellPrep {
        program: shell.into(),
        args: vec!["-i".into()],
        envs: vec![("ZDOTDIR".into(), dir.to_string_lossy().into_owned())],
        cleanup: vec![rc, dir],
    })
}

#[cfg(not(windows))]
fn prepare_bash(shell: &str) -> io::Result<ShellPrep> {
    let dir = temp_workdir("bash")?;
    let rc = dir.join("bashrc");
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
    let body = format!(
        "[[ -f {home}/.bashrc ]] && source {home}/.bashrc\n\
         bind '\"\\C-o\": \"exit\\n\"' 2>/dev/null || true\n",
        home = shell_single_quote(&home),
    );
    fs::write(&rc, body)?;
    Ok(ShellPrep {
        program: shell.into(),
        args: vec![
            "--rcfile".into(),
            rc.to_string_lossy().into_owned(),
            "-i".into(),
        ],
        envs: Vec::new(),
        cleanup: vec![rc, dir],
    })
}

#[cfg(not(windows))]
fn prepare_fish(shell: &str) -> io::Result<ShellPrep> {
    let dir = temp_workdir("fish")?;
    let rc = dir.join("config.fish");
    // Fish: Ctrl+O exits the shell → lexn resumes.
    fs::write(&rc, "bind \\co 'exit' 2>/dev/null\n")?;
    Ok(ShellPrep {
        program: shell.into(),
        args: vec!["-i".into(), "-C".into(), format!("source {}", rc.display())],
        envs: Vec::new(),
        cleanup: vec![rc, dir],
    })
}

#[cfg(not(windows))]
fn temp_workdir(tag: &str) -> io::Result<PathBuf> {
    let n = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!("lexn-suspend-{tag}-{}-{n}", std::process::id()));
    // The shell sources a file from here: owner-only, and fail if it already exists.
    let mut builder = fs::DirBuilder::new();
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(&dir)?;
    Ok(dir)
}

/// Safe single-quoting for embedding a path in a shell snippet.
#[cfg(not(windows))]
fn shell_single_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\"'\"'"))
}

#[cfg(windows)]
fn which_exists(name: &str) -> bool {
    Command::new("where")
        .arg(name)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prepare_shell_nonempty_program() {
        let prep = prepare_shell().expect("prepare");
        assert!(!prep.program.is_empty());
    }

    #[cfg(not(windows))]
    #[test]
    fn single_quote_escapes() {
        assert_eq!(shell_single_quote("a'b"), "'a'\"'\"'b'");
    }
}
