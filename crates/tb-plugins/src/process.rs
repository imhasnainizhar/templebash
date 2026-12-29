//! Runs a tool's command: no shell, a time limit, and a way to cancel.

#[cfg(unix)]
use std::io::{ErrorKind, Read};
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
#[cfg(unix)]
use std::sync::mpsc::{Receiver, TryRecvError, channel};
#[cfg(unix)]
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use crate::{Limits, PluginError, Tool};

const POLL: Duration = Duration::from_millis(20);
/// How long the pipes may stay open once the tool has ended, before what holds them is stopped.
const LEFTOVER: Duration = Duration::from_secs(1);
/// The error text kept from a failing tool.
const ERROR_CHARS: usize = 2000;

/// Runs `program` and returns what it printed.
pub(crate) fn run(
    tool: Tool,
    program: &Path,
    args: &[&str],
    limits: &Limits,
) -> Result<String, PluginError> {
    if limits.cancel.stops() {
        return Err(PluginError::Cancelled);
    }
    if !program.is_file() {
        return Err(PluginError::NotInstalled(tool));
    }
    let mut command = Command::new(program);
    command.args(args).stdin(Stdio::null());
    // A project's own settings must not decide what is listed or changed.
    if let Some(home) = std::env::home_dir().filter(|h| h.is_dir()) {
        command.current_dir(home);
    }
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut command, 0);
    // Without this a console window opens for every call.
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0800_0000);

    let deadline = Instant::now() + limits.timeout;
    let (mut child, [stdout, stderr]) = start(&mut command)?;

    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if limits.cancel.stops() {
            match kill_tree(&mut child) {
                // It ended by itself before it could be stopped.
                Some(status) if status.success() => break status,
                _ => return Err(PluginError::Cancelled),
            }
        }
        if Instant::now() >= deadline {
            kill_tree(&mut child);
            return Err(PluginError::TimedOut(limits.timeout));
        }
        thread::sleep(POLL);
    };
    // A process the tool left behind can hold the pipes open. The tool has said how it went, so
    // that process is stopped and what arrived is read; a Cancel only ends the wait sooner.
    let over = Instant::now() + LEFTOVER;
    while !(stdout.closed() && stderr.closed()) {
        if limits.cancel.stops() || Instant::now() >= over {
            kill_tree(&mut child);
            break;
        }
        thread::sleep(POLL);
    }
    let (out, err) = (stdout.text()?, stderr.text()?);
    if status.success() {
        return Ok(out);
    }
    let said = [err.trim(), out.trim()]
        .into_iter()
        .find(|text| !text.is_empty())
        .map_or_else(|| status.to_string(), str::to_owned);
    Err(PluginError::Failed(
        said.chars().take(ERROR_CHARS).collect(),
    ))
}

#[cfg(unix)]
fn start(command: &mut Command) -> std::io::Result<(Child, [Pipe; 2])> {
    command.stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = command.spawn()?;
    let stdout = read_in_background(child.stdout.take());
    let stderr = read_in_background(child.stderr.take());
    Ok((child, [stdout, stderr]))
}

/// Windows cannot stop what an ended tool left behind. That would hold a pipe, and the thread
/// that reads it, for as long as it lives; a file holds nothing up.
#[cfg(windows)]
fn start(command: &mut Command) -> std::io::Result<(Child, [Saved; 2])> {
    use std::os::windows::fs::OpenOptionsExt;
    // Random names in the user's own temporary folder. Windows also removes such a file when its
    // handles close, so it goes even when this program ends in the middle of a call.
    const DELETE_ON_CLOSE: u32 = 0x0400_0000;
    let new = || {
        tempfile::Builder::new()
            .make(|path| {
                std::fs::OpenOptions::new()
                    .read(true)
                    .write(true)
                    .create_new(true)
                    .custom_flags(DELETE_ON_CLOSE)
                    .open(path)
            })
            .map(Saved)
    };
    let (stdout, stderr) = (new()?, new()?);
    command
        .stdout(stdout.0.reopen()?)
        .stderr(stderr.0.reopen()?);
    Ok((command.spawn()?, [stdout, stderr]))
}

#[cfg(windows)]
struct Saved(tempfile::NamedTempFile);

#[cfg(windows)]
impl Saved {
    fn closed(&self) -> bool {
        true
    }

    fn text(&self) -> std::io::Result<String> {
        read_saved(self.0.path())
    }
}

/// What a pipe has given so far. Its thread hangs up `end` when the pipe closes.
#[cfg(unix)]
struct Pipe {
    bytes: Arc<Mutex<Vec<u8>>>,
    end: Receiver<()>,
}

#[cfg(unix)]
impl Pipe {
    fn closed(&self) -> bool {
        self.end.try_recv() == Err(TryRecvError::Disconnected)
    }

    /// Never fails: what was read before an error is kept.
    fn text(&self) -> std::io::Result<String> {
        let bytes = self.bytes.lock().unwrap_or_else(PoisonError::into_inner);
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    }
}

#[cfg(unix)]
fn read_in_background(pipe: Option<impl Read + Send + 'static>) -> Pipe {
    let (open, end) = channel();
    let bytes = Arc::new(Mutex::new(Vec::new()));
    let theirs = Arc::clone(&bytes);
    thread::spawn(move || {
        let _open = open;
        let Some(mut pipe) = pipe else {
            return;
        };
        let mut chunk = [0; 4096];
        loop {
            match pipe.read(&mut chunk) {
                Ok(0) => break,
                Ok(n) => theirs
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .extend_from_slice(&chunk[..n]),
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                // What was read before an error is still worth showing.
                Err(_) => break,
            }
        }
    });
    Pipe { bytes, end }
}

/// What a tool wrote to the file it was given as its output.
#[cfg(any(windows, test))]
fn read_saved(path: &Path) -> std::io::Result<String> {
    std::fs::read(path).map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
}

/// Stops the tool and everything it started: the npm and Windows launchers run the real
/// program as a child, which would otherwise carry on with the change. Returns how the tool ended.
fn kill_tree(child: &mut Child) -> Option<ExitStatus> {
    // Windows finds a tree from a living process. Once the tool has ended there is none, and its
    // id is nobody's to stop.
    #[cfg(windows)]
    if let Ok(Some(status)) = child.try_wait() {
        return Some(status);
    }
    #[cfg(unix)]
    let mut killer = {
        let mut c = Command::new("/bin/kill");
        c.args(["-s", "KILL", "--", &format!("-{}", child.id())]);
        c
    };
    #[cfg(windows)]
    let mut killer = {
        let mut c = Command::new("taskkill");
        c.args(["/T", "/F", "/PID", &child.id().to_string()]);
        std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000);
        c
    };
    let _ = killer.stdout(Stdio::null()).stderr(Stdio::null()).status();
    // The child may have ended already, which is what was wanted.
    let _ = child.kill();
    child.wait().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    // Bug: output that cannot be read is taken for no output (only Windows saves it to a file).
    #[test]
    fn output_that_cannot_be_read_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let read = read_saved(&dir.path().join("gone"));
        assert!(read.is_err(), "{read:?}");
    }
}
