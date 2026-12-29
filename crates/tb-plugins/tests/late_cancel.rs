//! Cancel pressed after the tool already succeeded does not undo what it said.

#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::thread;
use std::time::{Duration, Instant};

use tb_plugins::{Claude, Limits, PluginAction, PluginAdapter};

// Bug: the plugin is installed and the user is told that the change was cancelled.
#[test]
fn an_install_that_finished_before_cancel_reports_success() {
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let installed = dir.path().join("installed");
    let program = dir.path().join("claude");
    // The install succeeds and leaves a child behind, which holds the pipes.
    let script = format!(
        r#"#!/bin/sh
if [ "$2" = install ]; then : > '{0}'; sleep 3 & exit 0; fi
if [ -e '{0}' ]; then echo '[{{"id":"a@b","enabled":true}}]'; else echo '[]'; fi
"#,
        installed.display()
    );
    fs::write(&program, script).unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    let claude = Claude {
        program,
        limits: Limits::default(),
    };
    let cancel = claude.canceller();
    let worker = thread::spawn(move || claude.run(&PluginAction::Add("a@b".into())));
    let end = Instant::now() + Duration::from_secs(5);
    while !installed.exists() {
        assert!(Instant::now() < end, "never installed");
        thread::sleep(Duration::from_millis(5));
    }
    thread::sleep(Duration::from_millis(200));
    cancel.cancel();
    let result = worker.join().unwrap();
    assert!(result.is_ok(), "{result:?}");
}
