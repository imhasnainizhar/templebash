//! A real shell in a real pseudo terminal. Every wait has a deadline, so a hang fails the test.

use std::ffi::OsString;
use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use tb_core::geom::{CellPos, GridSize};
use tb_core::id::ViewId;
use tb_core::input::{CellSide, Key, KeyEvent, Modifiers, MouseButton, MouseEvent, MouseKind};
use tb_term::{ExitStatus, MouseOutcome, ShellCommand, View, ViewEvent, ViewOptions};

/// Generous: Git Bash on a shared runner is slow to start.
const DEADLINE: Duration = Duration::from_secs(30);

/// Bash, or Git for Windows' bash, with the given arguments.
fn bash(args: &[&str]) -> ShellCommand {
    let program = if cfg!(windows) {
        ShellCommand::system_default().program
    } else {
        "/bin/bash".into()
    };
    ShellCommand {
        program,
        args: args.iter().map(OsString::from).collect(),
        env: Vec::new(),
        cwd: None,
    }
}

/// A script that prints no prompt, for tests that draw on the screen themselves.
fn script(text: &str) -> ShellCommand {
    bash(&["--norc", "--noprofile", "-c", text])
}

/// An interactive shell whose startup files are only the ones in `home`.
fn at_home(mut command: ShellCommand, home: &Path) -> ShellCommand {
    command.env = vec![
        ("HOME".into(), home.into()),
        ("HISTFILE".into(), home.join("history").into()),
    ];
    command.cwd = Some(home.into());
    command
}

struct Shell {
    view: View,
    events: Vec<ViewEvent>,
}

impl Shell {
    fn start(command: ShellCommand) -> Self {
        let options = ViewOptions {
            command,
            size: GridSize::new(80, 24),
            scrollback_lines: 1000,
        };
        let view = View::spawn(ViewId(1), options, Arc::new(|| {})).unwrap();
        Self {
            view,
            events: Vec::new(),
        }
    }

    fn screen(&self) -> Vec<String> {
        let grid = self.view.snapshot();
        grid.cells()
            .chunks(usize::from(grid.size().cols))
            .map(|row| {
                let text: String = row.iter().map(|c| c.ch).collect();
                text.trim_end().to_owned()
            })
            .collect()
    }

    fn poll(&mut self) {
        self.events.extend(self.view.poll_events());
    }

    #[track_caller]
    fn wait(&mut self, what: &str, done: impl Fn(&Self) -> bool) {
        let end = Instant::now() + DEADLINE;
        loop {
            self.poll();
            if done(self) {
                return;
            }
            assert!(
                Instant::now() < end,
                "no {what}: busy {}, exit {:?}, screen {:#?}",
                self.view.is_busy(),
                self.view.exit_status(),
                self.screen()
            );
            thread::sleep(Duration::from_millis(10));
        }
    }

    #[track_caller]
    fn wait_row(&mut self, row: &str) {
        self.wait(row, |s| s.screen().iter().any(|r| r == row));
    }

    #[track_caller]
    fn wait_empty_prompt(&mut self) {
        self.wait("empty prompt", |s| s.view.at_empty_prompt());
    }

    fn key(&mut self, key: Key, mods: Modifiers, text: Option<&str>) {
        let event = KeyEvent {
            key,
            mods,
            text: text.map(Into::into),
            repeat: false,
        };
        self.view.send_key(&event).unwrap();
    }

    fn type_text(&mut self, text: &str) {
        for c in text.chars() {
            self.key(Key::Char(c), Modifiers::empty(), Some(&c.to_string()));
        }
    }

    fn line(&mut self, text: &str) {
        self.type_text(text);
        self.key(Key::Enter, Modifiers::empty(), None);
    }
}

fn click(view: &mut View, col: u16, row: u16, clicks: u8, mods: Modifiers) -> MouseOutcome {
    let mut event = MouseEvent {
        kind: MouseKind::Press(MouseButton::Left),
        pos: CellPos::new(col, row),
        side: CellSide::Left,
        mods,
        clicks,
    };
    let outcome = view.send_mouse(&event).unwrap();
    event.kind = MouseKind::Release(MouseButton::Left);
    view.send_mouse(&event).unwrap();
    outcome
}

// Bugs: the marks replace the user's startup files, PS1 or PROMPT_COMMAND; `/` opens the menu in
// the middle of a line or of a program; the folder of a new tab is stale.
#[test]
fn bash_keeps_the_users_setup_and_reports_the_prompt() {
    let home = tempfile::tempdir().unwrap();
    fs::write(
        home.path().join(".bashrc"),
        "PS1='mine$ '\nPROMPT_COMMAND='echo hook-$?'\n",
    )
    .unwrap();
    fs::create_dir(home.path().join("sub dir")).unwrap();
    let mut shell = Shell::start(at_home(bash(&[]), home.path()));
    shell.wait_empty_prompt();
    assert!(shell.screen().iter().any(|r| r == "hook-0"));
    assert!(shell.screen().iter().any(|r| r == "mine$"));
    assert!(!shell.view.is_busy());

    shell.type_text("x");
    assert!(!shell.view.at_empty_prompt(), "before the echo arrived");
    shell.wait_row("mine$ x");
    assert!(!shell.view.at_empty_prompt());
    shell.key(Key::Backspace, Modifiers::empty(), None);
    shell.wait_empty_prompt();

    // The user's hook still sees the status of the last command.
    shell.line("false");
    shell.wait_row("hook-1");
    shell.wait_empty_prompt();

    shell.view.feed_output(b"\x1b[?1049h");
    assert!(!shell.view.at_empty_prompt(), "on the alternate screen");
    shell.view.feed_output(b"\x1b[?1049l");

    // The program says when it runs: Ctrl-C while bash is still starting it can be lost.
    shell.line("cd 'sub dir' && bash -c 'echo started; exec sleep 30'");
    shell.wait_row("started");
    assert!(shell.view.is_busy());
    assert!(!shell.view.at_empty_prompt());
    shell.key(Key::Char('c'), Modifiers::CTRL, None);
    shell.wait_empty_prompt();
    assert!(!shell.view.is_busy());
    let cwd = shell.view.cwd().unwrap();
    assert!(cwd.ends_with("sub dir") && cwd.is_dir(), "{cwd:?}");
    assert!(shell.events.contains(&ViewEvent::Cwd(cwd.to_owned())));
}

// Bug: a login shell (macOS, Git Bash) skips the profile, so PATH and aliases are missing.
#[test]
fn a_login_shell_reads_the_profile() {
    let home = tempfile::tempdir().unwrap();
    fs::write(home.path().join(".bash_profile"), "PS1='login$ '\n").unwrap();
    let mut shell = Shell::start(at_home(bash(&["--login", "-i"]), home.path()));
    shell.wait_empty_prompt();
    assert!(shell.screen().iter().any(|r| r == "login$"));
}

// Bug: zsh ignores the user's `.zshrc` once `ZDOTDIR` is ours, or gets no marks.
#[cfg(unix)]
#[test]
fn zsh_keeps_the_users_setup_and_reports_the_prompt() {
    let zsh = Path::new("/bin/zsh");
    // Not every Linux has zsh; every Mac does, so there a missing one fails below.
    if cfg!(target_os = "linux") && !zsh.exists() {
        return;
    }
    let home = tempfile::tempdir().unwrap();
    fs::write(
        home.path().join(".zshrc"),
        "PS1='mine%% '\nprecmd() { PS1='mine%% ' }\nalias hi='echo hello'\n",
    )
    .unwrap();
    let mut command = bash(&[]);
    command.program = zsh.into();
    let mut command = at_home(command, home.path());
    command.env.push(("ZDOTDIR".into(), home.path().into()));
    let mut shell = Shell::start(command);
    shell.wait_empty_prompt();
    shell.line("hi");
    shell.wait_row("hello");
    shell.wait_empty_prompt();
    shell.line("sleep 30");
    shell.wait("running command", |s| s.view.is_busy());
}

// Bug: the exit is missed (ConPTY gives no end of output), or the last output is lost.
#[test]
fn exit_is_reported_once_after_the_last_output() {
    let mut shell = Shell::start(script("printf last; exit 3"));
    let exit = ViewEvent::Exit(ExitStatus { code: 3 });
    shell.wait("exit", |s| s.events.contains(&exit));
    shell.wait_row("last");
    for _ in 0..20 {
        thread::sleep(Duration::from_millis(10));
        shell.poll();
    }
    assert_eq!(shell.events.iter().filter(|e| **e == exit).count(), 1);
    assert_eq!(shell.view.exit_status(), Some(ExitStatus { code: 3 }));
    let enter = KeyEvent {
        key: Key::Enter,
        mods: Modifiers::empty(),
        text: None,
        repeat: false,
    };
    assert!(shell.view.send_key(&enter).is_err());
}

// Bug: closing a view hangs, or leaves a shell that ignores the hangup running.
#[test]
fn dropping_a_view_ends_the_shell() {
    let dir = tempfile::tempdir().unwrap();
    let mut command = script("trap '' HUP; while :; do echo x >> beat; echo beat; sleep 0.1; done");
    command.cwd = Some(dir.path().into());
    let mut shell = Shell::start(command);
    shell.wait_row("beat");

    drop_within(shell, Duration::from_secs(5));

    // Windows gives a shell that ignores the closing console a few seconds before it ends it.
    let beats = || fs::metadata(dir.path().join("beat")).unwrap().len();
    let end = Instant::now() + Duration::from_secs(10);
    let mut before = beats();
    loop {
        thread::sleep(Duration::from_secs(1));
        let now = beats();
        if now == before {
            break;
        }
        assert!(Instant::now() < end, "the shell is still running");
        before = now;
    }
}

// Bug: closing a view whose program floods it hangs.
#[test]
fn dropping_a_flooded_view_does_not_hang() {
    let mut shell = Shell::start(script("yes"));
    shell.wait_row("y");
    thread::sleep(Duration::from_millis(500));
    drop_within(shell, Duration::from_secs(5));
}

fn drop_within(shell: Shell, limit: Duration) {
    let (done, dropped) = mpsc::channel();
    thread::spawn(move || {
        drop(shell);
        let _ = done.send(());
    });
    dropped.recv_timeout(limit).expect("drop hangs");
}

// Bug: a flood of output freezes the window or cannot be stopped (NF-scope-05).
#[test]
fn a_flood_leaves_input_answered() {
    let home = tempfile::tempdir().unwrap();
    fs::write(home.path().join(".bashrc"), "").unwrap();
    let mut shell = Shell::start(at_home(bash(&[]), home.path()));
    shell.wait_empty_prompt();
    shell.line("yes");
    shell.wait_row("y");

    // Let the queue fill, then time the polls.
    thread::sleep(Duration::from_millis(500));
    let mut longest = Duration::ZERO;
    for _ in 0..50 {
        let started = Instant::now();
        shell.poll();
        longest = longest.max(started.elapsed());
    }
    assert!(longest < Duration::from_millis(100), "{longest:?}");

    shell.key(Key::Char('c'), Modifiers::CTRL, None);
    shell.wait_empty_prompt();
}

// Bugs: double and triple click select the wrong thing; the mouse stays with a program that asked
// for it when Shift is held; a double click on empty space is swallowed.
#[test]
fn mouse_selects_or_goes_to_the_program() {
    let mut shell = Shell::start(script("printf ready; sleep 30"));
    shell.wait_row("ready");
    let view = &mut shell.view;
    let none = Modifiers::empty();
    view.feed_output(b"\x1b[2J\x1b[Halpha beta/gamma delta\r\n");

    assert_eq!(click(view, 8, 0, 2, none), MouseOutcome::Handled);
    assert_eq!(view.selection_text().as_deref(), Some("beta/gamma"));
    assert_eq!(click(view, 8, 0, 3, none), MouseOutcome::Handled);
    assert_eq!(
        view.selection_text().as_deref().map(str::trim_end),
        Some("alpha beta/gamma delta")
    );
    assert_eq!(click(view, 40, 5, 2, none), MouseOutcome::Ignored);
    assert_eq!(view.selection_text(), None);

    view.feed_output(b"\x1b[?1000h\x1b[?1006h");
    assert_eq!(click(view, 1, 0, 1, none), MouseOutcome::SentToProgram);
    assert_eq!(
        click(view, 1, 0, 2, Modifiers::SHIFT),
        MouseOutcome::Handled
    );
    assert_eq!(view.selection_text().as_deref(), Some("alpha"));
}

// Bugs: several lines run without asking; a program reads the clipboard, or its copy is lost.
#[test]
fn paste_and_clipboard_rules() {
    let mut shell = Shell::start(script(
        r"stty -echo; printf '\033]52;c;?\007\033]52;c;aGk=\007ready\n'; read -r -t 2 -n 1 got; echo got=$got; sleep 30",
    ));
    shell.wait_row("got=");
    let copy = ViewEvent::CopyToClipboard("hi".to_owned());
    assert!(shell.events.contains(&copy), "{:?}", shell.events);

    let view = &mut shell.view;
    assert!(view.paste_needs_confirmation("ls\nrm x"));
    assert!(!view.paste_needs_confirmation("ls\n"));
    view.feed_output(b"\x1b[?2004h");
    assert!(!view.paste_needs_confirmation("ls\nrm x"));
}
