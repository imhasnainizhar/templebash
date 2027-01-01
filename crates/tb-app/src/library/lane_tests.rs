//! A change beside the lists that are being read, against a stand-in `claude`.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use tb_plugins::{Claude, Codex, Limits, Listing, PluginAction, PluginAdapter, Tool};

use super::{Change, Job, Runner, Tools, Update};

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("tb-app-lane-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// `script` saved in `dir` as the program `name`.
fn program(dir: &Path, name: &str, script: &str) -> PathBuf {
    let program = dir.join(name);
    // Written by a child: running a file this process still holds open can fail on Linux.
    let written = Command::new("/bin/sh")
        .args(["-c", "printf %s \"$1\" > \"$2\"", "sh", script])
        .arg(&program)
        .status()
        .unwrap();
    assert!(written.success());
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    program
}

/// A runner whose `claude` is `script`, saved in `dir`.
fn runner(dir: &Path, script: &str) -> Runner {
    runner_with(dir, script, "#!/bin/sh\nexit 1\n")
}

/// [`runner`] with a `codex` beside it.
fn runner_with(dir: &Path, claude: &str, codex: &str) -> Runner {
    let claude = program(dir, "claude", claude);
    let codex = program(dir, "codex", codex);
    let config = dir.join("config.toml");
    let tools = Tools {
        plugins: Arc::new(move || {
            let claude = Claude {
                program: claude.clone(),
                limits: Limits::default(),
            };
            let codex = Codex {
                program: codex.clone(),
                config: config.clone(),
                limits: Limits::default(),
            };
            vec![Box::new(claude) as Box<dyn PluginAdapter>, Box::new(codex)]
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

// Bug: after a change its rows stay as they were for as long as another agent's list hangs.
#[test]
fn the_rows_are_read_again_while_another_agents_list_hangs() {
    let dir = folder("again");
    let (listing, off) = (dir.join("listing"), dir.join("off"));
    let claude = format!(
        r#"#!/bin/sh
if [ "$2" = disable ]; then : > '{0}'; exit 0; fi
if [ -e '{0}' ]; then echo '[{{"id":"notes@shop","enabled":false}}]'; else echo '[{{"id":"notes@shop","enabled":true}}]'; fi
"#,
        off.display()
    );
    let codex = format!("#!/bin/sh\n: > '{}'\nexec sleep 30\n", listing.display());
    let mut runner = runner_with(&dir, &claude, &codex);
    runner.push(Job::ListCatalog(Tool::Codex));
    wait_for(&listing);
    runner.push(turn_off());
    answers(&mut runner, |all| !all.is_empty());

    // What the screen asks for when the change has answered.
    runner.push(Job::ListPlugins(Tool::Claude));
    let all = answers(&mut runner, |all| !all.is_empty());
    let [Update::Installed(Tool::Claude, Ok(Listing::Plugins(rows)))] = &all[..] else {
        panic!("{all:?}");
    };
    assert!(!rows[0].enabled, "{rows:?}");
}
