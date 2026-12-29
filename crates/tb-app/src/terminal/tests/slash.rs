//! Tests of where the `/` menu stands and what Tab does in it.

#![cfg(unix)]

use super::*;

/// A window of the given size with bash, waiting at its first prompt.
fn bash(cols: u16, rows: u16) -> Window {
    let (sender, woken) = mpsc::channel();
    let spawner = Spawner {
        command: ShellCommand {
            program: "/bin/bash".into(),
            args: Vec::new(),
            // No startup files of the user's, so that the prompt is short.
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
        terminal: Terminal::new(spawner, GridSize::new(cols, rows), default_shortcuts()),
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

/// The rows the menu takes, and the row of the line being typed. There is one view and one tab.
fn menu_and_line(window: &Window) -> (std::ops::Range<u16>, u16) {
    let (origin, menu) = window.terminal.command_menu().expect("the menu");
    let line = window
        .terminal
        .view()
        .expect("a view")
        .snapshot()
        .cursor
        .pos
        .row;
    (origin.row..origin.row + menu.size().rows, line)
}

// Bug: in a small window the list fits neither above nor below, and is drawn over `/` and what
// follows it.
#[test]
fn a_small_window_shortens_the_list_and_keeps_the_typed_line_in_sight() {
    let mut window = bash(60, 18);
    let check = |window: &Window| {
        let (menu, line) = menu_and_line(window);
        assert!(
            !menu.contains(&line),
            "{menu:?} {line}\n{}",
            window.screen()
        );
        // Above the bottom bar, with at least one command.
        assert!(menu.end <= 17 && menu.len() > 3, "{menu:?}");
    };
    type_text(&mut window, "/");
    check(&window);
    window.press(Key::Escape, Modifiers::empty(), None);
    window.press(Key::Char('u'), Modifiers::CTRL, Some("\u{15}"));

    // The prompt half way down.
    window.run("printf '\\n\\n\\n\\n\\n\\n'");
    at_prompt(&mut window);
    type_text(&mut window, "/");
    check(&window);
}
