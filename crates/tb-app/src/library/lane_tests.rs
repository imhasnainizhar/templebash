//! A change beside the lists that are being read, against a stand-in `claude`.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use tb_plugins::{Claude, Limits, PluginAction, PluginAdapter, Tool};

use super::{Change, Job, Runner, Tools, Update};

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("tb-app-lane-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// A runner whose `claude` is `script`, saved in `dir`.
fn runner(dir: &Path, script: &str) -> Runner {
    let program = dir.join("claude");
    // Written by a child: running a file this process still holds open can fail on Linux.
    let written = Command::new("/bin/sh")
        .args(["-c", "printf %s \"$1\" > \"$2\"", "sh", script])
        .arg(&program)
        .status()
        .unwrap();
    assert!(written.success());
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    let tools = Tools {
        plugins: Arc::new(move || {
            let (program, limits) = (program.clone(), Limits::default());
            vec![Box::new(Claude { program, limits }) as Box<dyn PluginAdapter>]
        }),
        mcp: Arc::new(|_| Vec::new()),
        agents: Arc::new(Vec::new),
        skills: Arc::new(Vec::new),
    };
    Runner::new(tools, None, || {}).unwrap()
}

fn turn_off() -> Job {
    Job::Change {
        change: Change::Plugin(PluginAction::Disable("notes@shop".into())),
        tools: vec![Tool::Claude],
    }
}

/// Takes answers until `enough` of them are there, or for ten seconds.
fn answers(runner: &mut Runner, enough: impl Fn(&[Update]) -> bool) -> Vec<Update> {
    let (began, mut all) = (Instant::now(), Vec::new());
    while !enough(&all) {
        assert!(began.elapsed() < Duration::from_secs(10), "only {all:?}");
        thread::sleep(Duration::from_millis(10));
        all.extend(runner.answers());
    }
    all
}

fn wait_for(file: &Path) {
    let began = Instant::now();
    while !file.exists() {
        assert!(began.elapsed() < Duration::from_secs(10), "no {file:?}");
        thread::sleep(Duration::from_millis(10));
    }
}

// Bug: "Turning off…" stands for as long as some list hangs, though nothing is being turned off.
#[test]
fn a_change_does_not_wait_for_a_list_that_hangs() {
    let dir = folder("hang");
    let (listing, off) = (dir.join("listing"), dir.join("off"));
    let script = format!(
        r#"#!/bin/sh
if [ "$3" = --available ]; then : > '{0}'; exec sleep 30; fi
if [ "$2" = disable ]; then : > '{1}'; exit 0; fi
if [ -e '{1}' ]; then echo '[{{"id":"notes@shop","enabled":false}}]'; else echo '[{{"id":"notes@shop","enabled":true}}]'; fi
"#,
        listing.display(),
        off.display()
    );
    let mut runner = runner(&dir, &script);
    runner.push(Job::ListCatalog(Tool::Claude));
    wait_for(&listing);

    runner.push(turn_off());
    let all = answers(&mut runner, |all| !all.is_empty());
    assert!(
        matches!(&all[..], [Update::Done { results, .. }] if results == &[(Tool::Claude, Ok(()))]),
        "{all:?}"
    );
}

// Bug: cancelling a change also stops a list that is being read, which then shows "cancelled".
#[test]
fn cancelling_a_change_leaves_the_lists_being_read() {
    let dir = folder("keep");
    let listing = dir.join("listing");
    let script = format!(
        r#"#!/bin/sh
if [ "$3" = --available ]; then : > '{0}'; sleep 1; echo '{{"installed":[],"available":[]}}'; exit 0; fi
if [ "$2" = disable ]; then exec sleep 30; fi
echo '[{{"id":"notes@shop","enabled":true}}]'
"#,
        listing.display()
    );
    let mut runner = runner(&dir, &script);
    runner.push(Job::ListCatalog(Tool::Claude));
    wait_for(&listing);
    runner.push(turn_off());
    thread::sleep(Duration::from_millis(200));

    runner.push(Job::Cancel);
    let all = answers(&mut runner, |all| all.len() == 2);
    assert!(
        all.iter().any(|u| matches!(u, Update::Catalog(_, Ok(_)))),
        "{all:?}"
    );
    assert!(
        all.iter()
            .any(|u| matches!(u, Update::Done { results, .. } if results[0].1.is_err())),
        "{all:?}"
    );
}
