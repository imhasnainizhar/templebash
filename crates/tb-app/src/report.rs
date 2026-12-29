//! Start-up failures. A release build on Windows has no console to print them to, so they also go
//! to a log file beside the settings.

use std::env;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::panic;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

use crate::platform;

/// Set once a window has drawn.
static STARTED: AtomicBool = AtomicBool::new(false);

pub fn started() {
    STARTED.store(true, Ordering::Relaxed);
}

/// Called for each presented frame that shows the shell's output. The first one creates the empty
/// file that `TEMPLEBASH_READY_FILE` names, so that the start can be timed. A file that is there
/// already is left alone, and a failure says nothing.
pub fn shell_shown() {
    static SHOWN: AtomicBool = AtomicBool::new(false);
    if SHOWN.swap(true, Ordering::Relaxed) {
        return;
    }
    if let Some(path) = env::var_os("TEMPLEBASH_READY_FILE") {
        let _ = OpenOptions::new().write(true).create_new(true).open(path);
    }
}

/// The last failure only, so the file does not grow. `None` without a home folder.
fn log_path() -> Option<PathBuf> {
    platform::settings_path().map(|path| path.with_file_name("templebash.log"))
}

/// Says why templebash failed, on stderr and in the log file. `reason` must hold nothing from the
/// terminal, the keyboard or the environment.
pub fn failure(reason: &str) {
    // There may be nothing to print to; that is not an error.
    let _ = writeln!(io::stderr(), "templebash: {reason}");
    let Some(path) = log_path() else {
        return;
    };
    let version = env!("CARGO_PKG_VERSION");
    let line = format!("templebash {version} ({}): {reason}\n", env::consts::OS);
    let written = path
        .parent()
        .map_or(Ok(()), fs::create_dir_all)
        .and_then(|()| fs::write(&path, line));
    if let Err(error) = written {
        let _ = writeln!(io::stderr(), "templebash: cannot write the log: {error}");
    }
}

/// A frame that could not be drawn is a start-up failure until one has been.
pub fn draw_failed(reason: &str) {
    if STARTED.load(Ordering::Relaxed) {
        let _ = writeln!(io::stderr(), "templebash: {reason}");
    } else {
        failure(reason);
    }
}

/// Also logs a panic during start-up. Only the main thread's, and only before the first frame: a
/// later panic message could quote what is in the terminal.
pub fn log_start_up_panics() {
    let default = panic::take_hook();
    let main = thread::current().id();
    panic::set_hook(Box::new(move |info| {
        default(info);
        if thread::current().id() == main && !STARTED.load(Ordering::Relaxed) {
            failure(&info.to_string());
        }
    }));
}
