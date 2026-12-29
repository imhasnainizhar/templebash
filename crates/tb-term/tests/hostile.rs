//! Output that means harm: a program, or a remote host behind it, writes whatever it likes.
//! The bytes come from a real program in a real pseudo terminal.
#![cfg(unix)]

use std::path::Path;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use tb_core::geom::GridSize;
use tb_core::id::ViewId;
use tb_term::{ShellCommand, View, ViewEvent, ViewOptions};

const DEADLINE: Duration = Duration::from_secs(30);

struct Run {
    view: View,
    events: Vec<ViewEvent>,
}

impl Run {
    /// Runs a bash script that prints no prompt.
    fn script(text: &str) -> Self {
        let command = ShellCommand {
            program: "/bin/bash".into(),
            args: ["--norc", "--noprofile", "-c", text].map(Into::into).into(),
            env: Vec::new(),
            cwd: None,
        };
        let options = ViewOptions {
            command,
            size: GridSize::new(80, 24),
            scrollback_lines: 100,
        };
        Self {
            view: View::spawn(ViewId(1), options, Arc::new(|| {})).unwrap(),
            events: Vec::new(),
        }
    }

    fn screen(&self) -> String {
        self.view.snapshot().cells().iter().map(|c| c.ch).collect()
    }

    #[track_caller]
    fn wait_for(&mut self, text: &str) {
        let end = Instant::now() + DEADLINE;
        loop {
            self.events.extend(self.view.poll_events());
            if self.screen().contains(text) {
                return;
            }
            assert!(Instant::now() < end, "no {text:?} on the screen");
            thread::sleep(Duration::from_millis(5));
        }
    }
}

/// The folder a view reports after its program sent these OSC 7 URLs, after a good one.
fn folder_after(urls: &[&str]) -> Option<std::path::PathBuf> {
    let mut script = r"printf '\033]7;file:///usr\007'; ".to_owned();
    for url in urls {
        script += &format!("printf '\\033]7;%s\\007' \"{url}\"; ");
    }
    script += "echo ready; sleep 30";
    let mut run = Run::script(&script);
    run.wait_for("ready");
    run.view.cwd().map(Path::to_owned)
}

// Bug: output names a folder on another machine, and opening a tab there connects to it.
#[test]
fn a_folder_on_another_machine_is_not_kept() {
    for url in [
        "file://attacker.example/tmp",
        "file://x//attacker.example/share",
        "file:////attacker.example/share",
        "file:///%2Fattacker.example/share",
        r"file:///%5Cattacker.example/share",
    ] {
        assert_eq!(folder_after(&[url]), Some("/usr".into()), "{url}");
    }
}

// Bug: the host check also throws away the reports of the user's own shell.
#[test]
fn a_folder_on_this_machine_is_kept() {
    for url in [
        "file:///tmp",
        "file://localhost/tmp",
        "file://$HOSTNAME/tmp",
    ] {
        assert_eq!(folder_after(&[url]), Some("/tmp".into()), "{url}");
    }
}

// Bug: a NUL in the folder name reaches the window title and the program panics.
#[test]
fn a_folder_with_control_characters_or_a_huge_name_is_not_kept() {
    let long = format!("file:///{}", "a".repeat(1100));
    for url in [
        "file:///tmp/%00",
        "file:///tmp/%07x",
        "file:///tmp/%1b[2J",
        "file:///tmp/%C2%9B",
        &long,
    ] {
        assert_eq!(folder_after(&[url]), Some("/usr".into()), "{url}");
    }
}

// Bug: a title of many megabytes reaches the window system, which refuses it with a panic.
#[test]
fn a_title_is_cut_at_one_kibibyte() {
    let mut run =
        Run::script(r"printf '\033]0;'; printf 'é%.0s' {1..2000}; printf '\007ready\n'; sleep 30");
    run.wait_for("ready");
    let title = run.view.title().unwrap();
    assert_eq!(title, "é".repeat(512));
    assert!(
        run.events
            .contains(&ViewEvent::Title(Some(title.to_owned())))
    );
}
