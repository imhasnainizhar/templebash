//! Tests of a tab's own menu: the name typed for it, and closing it.

use super::*;
use tb_core::geom::CellPos;
use tb_core::input::{CellSide, MouseButton, MouseEvent, MouseKind};

/// Two tabs, the second in front.
fn two_tabs() -> Window {
    let mut window = Window::open();
    window.act(Action::NewTab);
    window
}

/// The top bar.
fn bar(window: &Window) -> String {
    let panes = window.terminal.panes(true);
    let bar = panes
        .iter()
        .find(|p| p.view.is_none() && p.origin == CellPos::new(0, 0));
    bar.expect("a top bar")
        .grid
        .cells()
        .iter()
        .map(|c| c.ch)
        .collect()
}

fn right_click_tab(window: &mut Window, index: usize) {
    let pos = CellPos::new(window.terminal.slots()[index].col, 0);
    let button = MouseButton::Right;
    for kind in [MouseKind::Press(button), MouseKind::Release(button)] {
        let effects = window.terminal.mouse(MouseEvent {
            kind,
            pos,
            side: CellSide::Left,
            mods: Modifiers::empty(),
            clicks: 1,
        });
        window.effects.extend(effects);
    }
}

fn key(window: &mut Window, key: Key) {
    window.press(key, Modifiers::empty(), None);
}

fn type_text(window: &mut Window, text: &str) {
    for c in text.chars() {
        let typed = c.to_string();
        window.press(Key::Char(c), Modifiers::empty(), Some(&typed));
    }
}

// Bugs: the tab's menu names nothing; or the program's title replaces the name the user gave.
#[test]
fn a_renamed_tab_keeps_its_name() {
    let mut window = two_tabs();
    right_click_tab(&mut window, 0);
    // "Rename tab" is the first line.
    key(&mut window, Key::Enter);
    type_text(&mut window, "logs");
    key(&mut window, Key::Enter);
    assert!(bar(&window).contains("logs"), "{}", window.screen());

    window.act(Action::SelectTab(1));
    assert_eq!(window.terminal.title(), "logs");
    window.run("printf '\\033]2;other\\007'");
    window.wait("new title", |w| {
        w.terminal.view().and_then(View::title) == Some("other")
    });
    assert!(bar(&window).contains("logs"), "{}", window.screen());
    assert!(!bar(&window).contains("other"), "{}", window.screen());
}

// Bugs: Esc keeps what was typed; an empty name stays empty; the typed name reaches the shell.
#[test]
fn esc_cancels_a_name_and_an_empty_one_is_automatic_again() {
    let mut window = two_tabs();
    let automatic = bar(&window);
    // The menu of the keyboard names the tab in front.
    let rename = |window: &mut Window| {
        window.act(Action::OpenContextMenu);
        key(window, Key::Enter);
    };

    rename(&mut window);
    type_text(&mut window, "gone");
    key(&mut window, Key::Escape);
    assert_eq!(bar(&window), automatic);

    rename(&mut window);
    type_text(&mut window, "kept");
    key(&mut window, Key::Enter);
    assert!(bar(&window).contains("kept"), "{}", window.screen());

    rename(&mut window);
    key(&mut window, Key::Backspace);
    key(&mut window, Key::Enter);
    assert_eq!(bar(&window), automatic);

    window.run("echo done");
    window.shows("\ndone");
    assert!(!window.view_text().contains("kept"), "{}", window.screen());
}

// Bug: "Close tab" in a tab's menu closes the tab in front instead of the one clicked.
#[test]
fn close_tab_closes_the_tab_that_was_clicked() {
    let mut window = two_tabs();
    window.run("echo second");
    window.shows("\nsecond");
    right_click_tab(&mut window, 0);
    key(&mut window, Key::Down);
    key(&mut window, Key::Enter);
    assert_eq!(window.terminal.tabs.len(), 1, "{}", window.screen());
    assert!(window.view_text().contains("second"), "{}", window.screen());
}
