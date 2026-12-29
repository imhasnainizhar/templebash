//! Tests of the `/` menu and the right-click menu. Only a shell that marks its prompts, such as
//! bash, lets the `/` menu open.

#![cfg(unix)]

use super::*;
use tb_core::geom::CellPos;
use tb_core::input::{CellSide, Modifiers, MouseButton, MouseEvent, MouseKind};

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
    window.prompt();
    window
}

impl Window {
    fn prompt(&mut self) {
        self.wait("empty prompt", |w| {
            w.terminal.view().is_some_and(View::at_empty_prompt)
        });
    }

    fn type_text(&mut self, text: &str) {
        for c in text.chars() {
            let typed = c.to_string();
            self.press(Key::Char(c), Modifiers::empty(), Some(&typed));
        }
    }

    fn click(&mut self, button: MouseButton, mods: Modifiers, pos: CellPos) {
        for kind in [MouseKind::Press(button), MouseKind::Release(button)] {
            let effects = self.terminal.mouse(MouseEvent {
                kind,
                pos,
                side: CellSide::Left,
                mods,
                clicks: 1,
            });
            self.effects.extend(effects);
        }
    }

    fn menu_shown(&self) -> bool {
        self.screen().contains("─ commands ")
    }
}

// Bug: the menu that opens on `/` swallows, doubles or reorders the characters of a path typed
// without a pause (BH-term-09).
#[test]
fn a_path_typed_at_the_prompt_reaches_the_shell_unchanged() {
    let mut window = bash();
    window.type_text("/");
    assert!(window.menu_shown(), "{}", window.screen());
    window.type_text("usr/bin/env printf '<%s>' /usr/o");
    assert!(!window.menu_shown(), "{}", window.screen());
    window.press(Key::Enter, Modifiers::empty(), None);
    window.shows("</usr/o>");
    assert!(
        window
            .view_text()
            .contains("/usr/bin/env printf '<%s>' /usr/o"),
        "{}",
        window.screen()
    );
}

// Bug: a picked command also reaches the shell, which runs `/new` and leaves an error behind, or
// the typed letters stay on the prompt line.
#[test]
fn a_picked_command_runs_and_leaves_the_prompt_empty() {
    let mut window = bash();
    window.type_text("/ne");
    window.press(Key::Enter, Modifiers::empty(), None);
    assert_eq!(window.terminal.tabs.len(), 2);
    window.act(Action::SelectTab(1));
    window.prompt();
    assert!(!window.view_text().contains("/ne"), "{}", window.screen());
}

// Bug: `/` opens the menu while a program reads the keys, such as a search in vim (BR-term-10).
#[test]
fn a_slash_belongs_to_the_running_program() {
    let mut window = bash();
    window.run("cat");
    window.wait("running program", |w| {
        w.terminal.tabs.active().is_some_and(Session::busy)
    });
    window.type_text("/new");
    assert!(!window.menu_shown(), "{}", window.screen());
    window.press(Key::Enter, Modifiers::empty(), None);
    window.wait("echo of cat", |w| {
        w.view_text().matches("/new").count() == 2
    });
    assert_eq!(window.terminal.tabs.len(), 1);
}

// Bugs: the click that closes the right-click menu reaches the program under it; or a program that
// uses the mouse makes the menu unreachable (BR-term-13).
#[test]
fn the_menu_takes_no_click_from_a_program_that_uses_the_mouse() {
    let mut window = bash();
    window.run("printf '\\033[?1000h\\033[?1006h'; echo ready; cat -v");
    window.wait("mouse program", |w| w.view_text().contains("\nready"));
    let reported = |w: &Window| w.view_text().matches("[<").count();

    window.click(MouseButton::Right, Modifiers::SHIFT, CellPos::new(30, 10));
    assert!(window.terminal.menu.is_open());
    window.click(MouseButton::Left, Modifiers::empty(), CellPos::new(2, 2));
    assert!(!window.terminal.menu.is_open());

    // What the program does hear: this click, and only this one. The view starts one cell in.
    window.click(MouseButton::Left, Modifiers::empty(), CellPos::new(4, 3));
    window.press(Key::Enter, Modifiers::empty(), None);
    window.wait("report", |w| reported(w) >= 4);
    let screen = window.view_text();
    assert_eq!(
        screen.matches("[<0;4;4").count(),
        reported(&window),
        "{screen}"
    );
}

// Bug: Enter runs whatever is first in the list for a line meant for the shell, so `/c` closes the
// view; or a line of the menu looks picked when Enter would not run it (BH-term-09).
#[test]
fn enter_runs_a_command_only_when_one_is_picked() {
    let mut window = bash();
    let highlighted = |w: &Window| {
        let (_, menu) = w.terminal.command_menu().expect("the menu");
        menu.cells()
            .iter()
            .any(|c| c.attrs.contains(tb_core::grid::Attrs::INVERSE))
    };

    window.type_text("/c");
    assert!(!highlighted(&window), "{}", window.screen());
    window.press(Key::Enter, Modifiers::empty(), None);
    window.shows("/c: No such file");
    window.prompt();

    window.type_text("/");
    assert!(!highlighted(&window), "{}", window.screen());
    window.press(Key::Down, Modifiers::empty(), None);
    assert!(highlighted(&window), "{}", window.screen());
    window.press(Key::Enter, Modifiers::empty(), None);
    assert_eq!(window.terminal.tabs.len(), 2);
}
