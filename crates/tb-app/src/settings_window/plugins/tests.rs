//! Against a stand-in `claude`; the real one is never run.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

use tb_plugins::{Claude, Limits};

use super::*;

// Bug: a plugin command still running when templebash quits carries on with no time limit and no
// way to stop it.
#[test]
fn a_running_command_is_stopped_on_quit() {
    let dir = std::env::temp_dir().join(format!("tb-app-{}-quit", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let (program, started, survived) = (
        dir.join("claude"),
        dir.join("started"),
        dir.join("survived"),
    );
    let script = format!(
        "#!/bin/sh\n: > '{}'\nsleep 3\n: > '{}'\n",
        started.display(),
        survived.display()
    );
    // Written by a child: running a file this process still holds open can fail on Linux.
    let written = Command::new("/bin/sh")
        .args(["-c", "printf %s \"$1\" > \"$2\"", "sh", &script])
        .arg(&program)
        .status()
        .unwrap();
    assert!(written.success());
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();

    let mut plugins = Plugins::default();
    plugins.start_with(&mut SettingsUi::default(), None, move || {
        let limits = Limits::default();
        vec![Box::new(Claude { program, limits }) as Box<dyn PluginAdapter>]
    });
    let began = Instant::now();
    while !started.exists() {
        assert!(began.elapsed() < Duration::from_secs(10), "no command ran");
        thread::sleep(Duration::from_millis(20));
    }

    let quit = Instant::now();
    drop(plugins);
    assert!(quit.elapsed() < Duration::from_millis(1500));
    thread::sleep(Duration::from_secs(4));
    assert!(!survived.exists(), "the command carried on");
}

// Bug: `cmd.exe /c` splits a path to `claude.cmd` that holds `&` and runs the first part, and
// loses the quotes of one with spaces and brackets.
#[test]
fn a_command_script_is_signed_in_without_its_folder_on_the_command_line() {
    let folder = PathBuf::from("/a&b (x86)/npm");
    let command = sign_in_command(folder.join("claude.cmd"), true);
    let line: Vec<_> = command.args.iter().map(|a| a.to_string_lossy()).collect();
    assert_eq!(line, ["/d", "/c", r".\claude.cmd", "auth", "login"]);
    assert_eq!(command.cwd, Some(folder));
}
