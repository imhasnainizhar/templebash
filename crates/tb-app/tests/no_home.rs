//! The built program with no usable home folder.

#![cfg(target_os = "linux")]

use std::fs;
use std::path::Path;
use std::process::Command;

// Bug: with no home folder, settings and the log go to a shared folder in /tmp, where another
// user can plant settings that run a program, or a link that the log overwrites.
#[test]
fn with_no_home_folder_nothing_is_written() {
    let temp = Path::new(env!("CARGO_TARGET_TMPDIR")).join("no-home");
    let _ = fs::remove_dir_all(&temp);
    fs::create_dir_all(&temp).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_templebash"))
        .current_dir(&temp)
        .env("TMPDIR", &temp)
        .env("HOME", "relative")
        .env_remove("XDG_CONFIG_HOME")
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("WAYLAND_SOCKET")
        .output()
        .expect("the program runs");
    let printed = String::from_utf8_lossy(&out.stderr);
    assert!(printed.contains("cannot start"), "stderr: {printed:?}");
    let written: Vec<_> = fs::read_dir(&temp).unwrap().flatten().collect();
    assert!(written.is_empty(), "{written:?}");
}
