//! Closing while the change is made and a stand-in `claude` lists to confirm it; the real one is
//! never run.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::process::Command;

use tb_plugins::{Claude, Limits};

use super::*;

fn alive(pid: &str) -> bool {
    let kill = Command::new("/bin/sh")
        .args(["-c", "kill -0 \"$1\" 2>/dev/null", "sh", pid])
        .status()
        .unwrap();
    kill.success()
}

// Bug: closing waits its whole second for nothing and leaves the confirming list running.
#[test]
fn closing_stops_the_list_that_confirms_a_change() {
    let dir = std::env::temp_dir().join(format!("tb-app-{}-confirm", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let (program, installed, pid) = (dir.join("claude"), dir.join("installed"), dir.join("pid"));
    let _ = (fs::remove_file(&installed), fs::remove_file(&pid));
    // The list after the install does not answer.
    let script = format!(
        r#"#!/bin/sh
if [ "$2" = install ]; then : > '{0}'; exit 0; fi
if [ -e '{0}' ]; then echo $$ > '{1}.new'; mv '{1}.new' '{1}'; exec sleep 30; fi
echo '[]'
"#,
        installed.display(),
        pid.display()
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
    let change = (PluginTool::Claude, PluginCommand::Add("notes@shop".into()));
    plugins.start_with(&mut SettingsUi::default(), Some(change), move || {
        let limits = Limits::default();
        vec![Box::new(Claude { program, limits }) as Box<dyn PluginAdapter>]
    });
    let began = Instant::now();
    while !pid.exists() {
        assert!(began.elapsed() < Duration::from_secs(10), "never listed");
        thread::sleep(Duration::from_millis(10));
    }
    let listing = fs::read_to_string(&pid).unwrap().trim().to_owned();

    let closing = Instant::now();
    drop(plugins);
    let waited = closing.elapsed();
    let left = alive(&listing);
    if left {
        let _ = Command::new("/bin/kill").arg(&listing).status();
    }
    assert!(!left, "the list {listing} is still running");
    assert!(waited < STOP_WAIT, "{waited:?}");
}
