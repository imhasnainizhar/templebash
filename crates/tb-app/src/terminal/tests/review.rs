//! Tests of the pre-release review findings, each with real shells.

#![cfg(unix)]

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
