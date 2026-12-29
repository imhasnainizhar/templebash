//! The built program, on a system where it cannot open a window.

#![cfg(target_os = "linux")]

use std::fs;
use std::path::Path;
use std::process::Command;

// Bug: a release build without a console exits and leaves no trace of why.
#[test]
fn a_start_up_failure_is_printed_and_logged() {
    let config = Path::new(env!("CARGO_TARGET_TMPDIR")).join("startup");
    let log = config.join("templebash/templebash.log");
    let _ = fs::remove_file(&log);
    let out = Command::new(env!("CARGO_BIN_EXE_templebash"))
        .env("XDG_CONFIG_HOME", &config)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("WAYLAND_SOCKET")
        .output()
        .expect("the program runs");
    let printed = String::from_utf8_lossy(&out.stderr);
    let logged = fs::read_to_string(&log).unwrap_or_default();
    assert!(!out.status.success());
    assert!(logged.contains("cannot start"), "log: {logged:?}");
    assert!(printed.contains("cannot start"), "stderr: {printed:?}");
}
