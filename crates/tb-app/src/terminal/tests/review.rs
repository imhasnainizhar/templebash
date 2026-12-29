//! Tests of the pre-release review findings, each with real shells.

#![cfg(unix)]

use std::fs;

use super::*;

/// A window with bash, waiting at its first prompt.
fn bash() -> Window {
    let (sender, woken) = mpsc::channel();
    let spawner = Spawner {
        command: ShellCommand {
            program: "/bin/bash".into(),
            args: Vec::new(),
            env: Vec::new(),
            cwd: None,
        },
        ids: Arc::new(AtomicU64::new(1)),
        wake: Arc::new(move |id| {
            let _ = sender.send(id);
        }),
        home: None,
    };
    let mut window = Window {
        terminal: Terminal::new(spawner, GridSize::new(80, 24), default_shortcuts()),
        woken,
        effects: Vec::new(),
    };
    at_prompt(&mut window);
    window
}

fn at_prompt(window: &mut Window) {
    window.wait("empty prompt", |w| {
        w.terminal.view().is_some_and(View::at_empty_prompt)
    });
}

fn type_text(window: &mut Window, text: &str) {
    for c in text.chars() {
        let typed = c.to_string();
        window.press(Key::Char(c), Modifiers::empty(), Some(&typed));
    }
}

// Bug: commands after a lone CR are not shown by the paste question, and run on yes.
#[test]
fn the_paste_question_shows_every_line_a_lone_cr_ends() {
    let mut window = Window::open();
    let pasted = format!("echo hello{}\recho second\r", " ".repeat(100));
    window.terminal.paste(&pasted);

    let screen = window.screen();
    assert!(screen.contains("Paste 2 lines?"), "{screen}");
    assert!(screen.contains("echo second"), "{screen}");
}

// Bug: Ctrl+Y, bash's yank, answers yes to the question about a paste.
#[test]
fn only_a_plain_y_confirms() {
    let mut window = Window::open();
    window.terminal.paste("echo one\necho two\n");
    for mods in [Modifiers::CTRL, Modifiers::ALT, Modifiers::SUPER] {
        window.press(Key::Char('y'), mods, None);
        assert!(window.screen().contains("Paste 2 lines?"), "{mods:?}");
    }
    window.press(Key::Char('y'), Modifiers::SHIFT, Some("Y"));
    assert!(!window.screen().contains("Paste 2 lines?"));
    window.shows("two");
}

// Bug: Up in the `/` menu highlights the first line, so Up and Enter open a new tab.
#[test]
fn up_in_the_menu_starts_at_the_last_line() {
    let mut window = bash();
    type_text(&mut window, "/");
    window.press(Key::Up, Modifiers::empty(), None);
    window.press(Key::Enter, Modifiers::empty(), None);
    assert_eq!(window.effects, [Effect::Setup]);
}

// Bug: an Alt chord only moves the shell's cursor, but the menu adds its letter to its copy and
// later erases the wrong characters.
#[test]
fn an_alt_chord_closes_the_menu() {
    let mut window = bash();
    type_text(&mut window, "/n");
    window.press(Key::Char('e'), Modifiers::ALT, Some("e"));
    assert!(
        window.terminal.command_menu().is_none(),
        "{}",
        window.screen()
    );
}

// Bug: a folder such as `//server/share` from a program's output is opened by a new tab or a
// split, which on Windows connects to that server.
#[test]
fn a_new_view_skips_a_folder_that_names_a_network_path() {
    let folder = std::env::temp_dir().join(format!("tb-app-{}-net", std::process::id()));
    fs::create_dir_all(&folder).unwrap();
    let here = folder.display().to_string();
    let mut window = Window::open();
    // Two slashes before a local folder: it exists, so only its form can rule it out.
    window.run(&format!(
        "printf '\\033]7;file://localhost/%s\\007' '{here}'; echo told"
    ));
    window.shows("\ntold");
    assert_eq!(window.terminal.folder_in_front(), None);
}

// Bug: a NUL byte in the folder a program reports, or an endless title, reaches the system's
// window title, which crashes every window on X11.
#[test]
fn a_window_title_holds_no_control_characters_and_has_a_limit() {
    let mut window = Window::open();
    window.run("printf '\\033]0;\\007\\033]7;file://x/tmp/a%%00%%01b\\007'; echo one");
    window.shows("\none");
    let title = window.terminal.title();
    assert!(!title.chars().any(char::is_control), "{title:?}");

    window.run("printf '\\033]0;%05000d\\007' 0; echo two");
    window.shows("\ntwo");
    let title = window.terminal.title();
    assert!(
        title.starts_with("000") && title.chars().count() <= 256,
        "{}",
        title.len()
    );
}

// Bug: closing a window waits for its shells one after another on the thread that draws, so every
// window freezes for seconds.
#[test]
fn closing_a_window_does_not_wait_for_its_shells() {
    let mut window = Window::open();
    for tab in 0..3 {
        if tab > 0 {
            window.act(Action::NewTab);
        }
        window.run("trap '' HUP; echo deaf; sleep 30");
        window.shows("\ndeaf");
    }

    let started = Instant::now();
    let closing = window.terminal.shut_down();
    drop(window.terminal);
    assert!(
        started.elapsed() < Duration::from_millis(300),
        "{:?}",
        started.elapsed()
    );

    // And the program can wait for them all before it ends, without waiting long.
    for shell in closing {
        shell.join().unwrap();
    }
    assert!(
        started.elapsed() < Duration::from_millis(2500),
        "{:?}",
        started.elapsed()
    );
}
