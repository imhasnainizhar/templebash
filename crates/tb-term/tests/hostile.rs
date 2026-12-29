//! Output that means harm: a program, or a remote host behind it, writes whatever it likes.
//! The bytes come from a real program in a real pseudo terminal.
#![cfg(unix)]

use std::path::Path;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use tb_core::geom::{CellPos, GridSize};
use tb_core::id::ViewId;
use tb_core::input::{CellSide, Key, KeyEvent, Modifiers, MouseButton, MouseEvent, MouseKind};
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

// Bug: a title sequence that never ends takes all the memory, and the screen stays empty.
#[test]
fn an_endless_title_is_given_up() {
    let mut run = Run::script(
        r"printf '\033]0;'; head -c 20000 /dev/zero | tr '\0' a; printf '\nafter\n'; sleep 30",
    );
    run.wait_for("after");
    assert!(run.view.title().is_some_and(|t| t.len() <= 1024));
}

// Bugs: any other endless sequence takes all the memory; one that was cut short is still obeyed,
// and puts half a text on the clipboard.
#[test]
fn an_endless_clipboard_sequence_is_given_up_without_copying() {
    let mut run = Run::script(
        r"printf '\033]52;c;'; head -c 5000000 /dev/zero | tr '\0' A; printf '\nafter\n'; sleep 30",
    );
    run.wait_for("after");
    let copied = |e: &ViewEvent| matches!(e, ViewEvent::CopyToClipboard(_));
    assert!(!run.events.iter().any(copied));
}

// Bug: one cell with millions of combining marks freezes the window and takes the memory.
#[test]
fn a_cell_keeps_only_a_few_combining_marks() {
    let mut run =
        Run::script(r"printf 'x'; printf '\xcc\x81%.0s' {1..5000}; printf ' ready\n'; sleep 30");
    run.wait_for("ready");
    let grid = run.view.snapshot();
    let marks = grid.cells()[0].combining.as_deref().unwrap();
    assert_eq!(marks.chars().count(), 16);

    // The history does not keep them either.
    let mut click = MouseEvent {
        kind: MouseKind::Press(MouseButton::Left),
        pos: CellPos::new(0, 0),
        side: CellSide::Left,
        mods: Modifiers::empty(),
        clicks: 2,
    };
    run.view.send_mouse(&click).unwrap();
    click.kind = MouseKind::Release(MouseButton::Left);
    run.view.send_mouse(&click).unwrap();
    assert_eq!(run.view.selection_text().unwrap().chars().count(), 17);
}

// Bug: an ssh session ends with bracketed paste still on, and the next paste runs its lines in a
// shell without it, with no question and with the markers as text.
#[test]
fn bracketed_paste_left_on_by_a_program_that_is_gone_is_not_trusted() {
    let mut run = Run::script(
        r#"set -m; stty -echo; bash -c "printf '\033[?2004hon\n'; sleep 2"
           echo gone; read -r line; printf 'got=%q\n' "$line"; sleep 30"#,
    );
    run.wait_for("on");
    assert!(!run.view.paste_needs_confirmation("ls\nrm x"));
    run.wait_for("gone");
    assert!(run.view.paste_needs_confirmation("ls\nrm x"));

    run.view.paste("hi").unwrap();
    let enter = KeyEvent {
        key: Key::Enter,
        mods: Modifiers::empty(),
        text: None,
        repeat: false,
    };
    run.view.send_key(&enter).unwrap();
    run.wait_for("got=hi ");
}

// Bug: the check for a program that is gone distrusts the shell's own bracketed paste, so every
// paste at its prompt asks. The bash of macOS has no bracketed paste.
#[cfg(target_os = "linux")]
#[test]
fn bracketed_paste_of_the_shell_itself_is_trusted() {
    let mut run = Run::script("INPUTRC=/dev/null exec bash --norc --noprofile -i");
    // `bash-5.2$`, or `#` for root.
    run.wait_for("bash-");
    assert!(!run.view.paste_needs_confirmation("ls\nrm x"));
}
