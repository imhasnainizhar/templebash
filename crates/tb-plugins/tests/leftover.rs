//! A tool that ends but leaves a process holding its output.

#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::time::{Duration, Instant};
use std::{path::PathBuf, thread};

use tb_plugins::{Claude, Limits, Listing, PluginAdapter};
use tempfile::TempDir;

/// A `claude` that lists nothing and leaves a child behind, which holds the pipes.
fn leaves_a_child() -> (TempDir, PathBuf, Claude) {
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let survived = dir.path().join("survived");
    let program = dir.path().join("claude");
    let script = format!(
        "#!/bin/sh\n(sleep 3; : > '{}') &\necho '[]'\n",
        survived.display()
    );
    fs::write(&program, script).unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    let claude = Claude {
        program,
        limits: Limits {
            timeout: Duration::from_secs(8),
            ..Limits::default()
        },
    };
    (dir, survived, claude)
}

// Bug: the list waits for the whole time limit, says it timed out though it worked, and leaves
// the child running.
#[test]
fn a_child_left_behind_neither_fails_the_call_nor_carries_on() {
    let (_dir, survived, claude) = leaves_a_child();
    let start = Instant::now();
    assert_eq!(claude.list().unwrap(), Listing::Plugins(Vec::new()));
    assert!(
        start.elapsed() < Duration::from_millis(2500),
        "{:?}",
        start.elapsed()
    );
    thread::sleep(Duration::from_secs(4));
    assert!(!survived.exists(), "the child carried on");
}

// Bug: Cancel is ignored while the call waits for a child that holds the pipes.
#[test]
fn a_call_can_be_cancelled_while_a_child_holds_the_output() {
    let (_dir, _survived, claude) = leaves_a_child();
    let cancel = claude.canceller();
    let start = Instant::now();
    let worker = thread::spawn(move || claude.list());
    thread::sleep(Duration::from_millis(300));
    cancel.cancel();
    // The tool had finished before Cancel, so what it said stands.
    assert_eq!(
        worker.join().unwrap().unwrap(),
        Listing::Plugins(Vec::new())
    );
    assert!(
        start.elapsed() < Duration::from_millis(900),
        "{:?}",
        start.elapsed()
    );
}
