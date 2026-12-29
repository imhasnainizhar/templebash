//! Runs a tool's command: no shell, a time limit, and a way to cancel.

use std::io::Read;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::thread;
use std::time::{Duration, Instant};

use crate::{Limits, PluginError, Tool};

const POLL: Duration = Duration::from_millis(20);
/// The error text kept from a failing tool.
const ERROR_CHARS: usize = 2000;

/// Runs `program` and returns what it printed.
pub(crate) fn run(
    tool: Tool,
    program: &Path,
    args: &[&str],
    limits: &Limits,
) -> Result<String, PluginError> {
    if limits.cancel.is_cancelled() {
        return Err(PluginError::Cancelled);
    }
    if !program.is_file() {
        return Err(PluginError::NotInstalled(tool));
    }
    let mut command = Command::new(program);
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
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
    let mut child = command.spawn()?;
    let stdout = read_in_background(child.stdout.take());
    let stderr = read_in_background(child.stderr.take());

    let stop = |child: &mut Child, error| {
        kill_tree(child);
        Err(error)
    };
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if limits.cancel.is_cancelled() {
            return stop(&mut child, PluginError::Cancelled);
        }
        if Instant::now() >= deadline {
            return stop(&mut child, PluginError::TimedOut(limits.timeout));
        }
        thread::sleep(POLL);
    };
    // A process the tool left behind can hold the pipes open.
    let wait = |pipe: Receiver<String>| {
        pipe.recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .map_err(|_| PluginError::TimedOut(limits.timeout))
    };
    let (out, err) = (wait(stdout)?, wait(stderr)?);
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

fn read_in_background(pipe: Option<impl Read + Send + 'static>) -> Receiver<String> {
    let (send, receive) = channel();
    thread::spawn(move || {
        let mut bytes = Vec::new();
        if let Some(mut pipe) = pipe {
            // What was read before an error is still worth showing.
            let _ = pipe.read_to_end(&mut bytes);
        }
        let _ = send.send(String::from_utf8_lossy(&bytes).into_owned());
    });
    receive
}

/// Stops the tool and everything it started: the npm and Windows launchers run the real
/// program as a child, which would otherwise carry on with the change.
fn kill_tree(child: &mut Child) {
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
    let _ = child.wait();
}
