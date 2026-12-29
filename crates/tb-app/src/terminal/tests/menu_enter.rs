//! Tests of which line of the `/` menu Enter runs for typed text.

#![cfg(unix)]

use super::*;

/// A window with bash, waiting at its first prompt.
fn bash() -> Window {
    let (sender, woken) = mpsc::channel();
    let spawner = Spawner {
        command: ShellCommand {
            program: "/bin/bash".into(),
            args: Vec::new(),
            env: vec![("HOME".into(), "/nonexistent".into())],
            cwd: Some("/".into()),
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

fn type_and_enter(window: &mut Window, text: &str) {
    for c in text.chars() {
        let typed = c.to_string();
        window.press(Key::Char(c), Modifiers::empty(), Some(&typed));
    }
    window.press(Key::Enter, Modifiers::empty(), None);
}

// Bug: a line matched only inside its name runs on Enter, so `/et` resets the text size
// (BH-term-09).
#[test]
fn enter_runs_only_a_command_whose_name_starts_with_what_was_typed() {
    let mut window = bash();
    type_and_enter(&mut window, "/et");
    assert!(window.effects.is_empty(), "{:?}", window.effects);
    window.shows("/et: No such file");
    at_prompt(&mut window);

    type_and_enter(&mut window, "/set");
    assert_eq!(window.effects, [Effect::OpenSettings]);
}

// Bug: backing out of the list of themes keeps the arrow choice at the theme's place in it, so
// Enter runs whatever line of the main list stands there.
#[test]
fn backing_out_of_the_themes_clears_the_arrow_choice() {
    let mut window = bash();
    let highlighted = |w: &Window| {
        let (_, menu) = w.terminal.command_menu().expect("the menu");
        let cols = usize::from(menu.size().cols);
        let mut rows = menu.cells().chunks(cols);
        let row = rows.find(|row| {
            row.iter()
                .any(|c| c.attrs.contains(tb_core::grid::Attrs::INVERSE))
        });
        row.map(|row| row.iter().map(|c| c.ch).collect::<String>())
    };
    window.press(Key::Char('/'), Modifiers::empty(), Some("/"));
    for _ in 0..20 {
        if highlighted(&window).is_some_and(|line| line.contains("/theme ")) {
            break;
        }
        window.press(Key::Down, Modifiers::empty(), None);
    }
    window.press(Key::Enter, Modifiers::empty(), None);
    assert!(highlighted(&window).is_some_and(|line| line.contains("/theme ")));

    window.press(Key::Escape, Modifiers::empty(), None);
    window.press(Key::Enter, Modifiers::empty(), None);
    assert!(window.effects.is_empty(), "{:?}", window.effects);
    assert_eq!(window.terminal.tabs.len(), 1);
    // GNU bash 5 says "Is", the bash 3.2 of macOS "is".
    window.wait("/: is a directory", |w| {
        let seen = w.view_text();
        seen.contains("/: Is a directory") || seen.contains("/: is a directory")
    });
}
