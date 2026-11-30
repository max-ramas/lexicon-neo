//! Reclaim an interactive console after stdin was a pipe.
//!
//! `cat log | lexn` consumes stdin for the buffer; the TUI then needs a real
//! tty for keyboard input (`/dev/tty` on Unix). Windows console input usually
//! goes through the Console API, so reclaim is best-effort there.

use std::io;

/// After reading a non-tty stdin, point fd 0 at the controlling terminal.
pub fn reclaim_interactive_stdin() -> io::Result<()> {
    #[cfg(unix)]
    {
        unix_reclaim()
    }
    #[cfg(windows)]
    {
        windows_reclaim()
    }
    #[cfg(not(any(unix, windows)))]
    {
        Ok(())
    }
}

#[cfg(unix)]
fn unix_reclaim() -> io::Result<()> {
    use std::fs::OpenOptions;
    use std::io::ErrorKind;
    use std::os::fd::AsRawFd;

    let tty = match OpenOptions::new().read(true).write(true).open("/dev/tty") {
        Ok(f) => f,
        Err(e) if e.kind() == ErrorKind::NotFound || e.raw_os_error() == Some(libc::ENXIO) => {
            return Err(io::Error::new(
                ErrorKind::NotConnected,
                "stdin was a pipe, but no controlling terminal is available for the TUI \
                 (run inside a real terminal, or pass a file path)",
            ));
        }
        Err(e) => return Err(e),
    };
    let fd = tty.as_raw_fd();
    // SAFETY: dup2 replaces STDIN with a duplicate of the tty fd.
    let rc = unsafe { libc::dup2(fd, libc::STDIN_FILENO) };
    if rc == -1 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

#[cfg(windows)]
fn windows_reclaim() -> io::Result<()> {
    // crossterm on Windows typically reads the console input handle, not the
    // redirected stdin pipe. Nothing to dup in the common case.
    Ok(())
}
