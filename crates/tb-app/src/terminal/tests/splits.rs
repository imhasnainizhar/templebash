//! Tests of split views.

use tb_core::geom::CellPos;
use tb_core::input::{Modifiers, MouseButton, MouseEvent, MouseKind};

use super::*;

// Bugs: a click leaves the keys with the other view; closing one view ends the other's shell
// or leaves the window on a view that is gone (BR-term-03).
#[test]
fn a_click_picks_the_view_and_closing_it_leaves_the_other() {
    let mut window = Window::open();
    window.run("echo alpha");
    window.shows("alpha");
    window.act(Action::SplitRight);
    window.run("echo bravo");
    window.shows("bravo");
    for kind in [
        MouseKind::Press(MouseButton::Left),
        MouseKind::Release(MouseButton::Left),
    ] {
        window.terminal.mouse(MouseEvent {
            kind,
            pos: CellPos::new(5, 5),
            side: tb_core::input::CellSide::Left,
            mods: Modifiers::empty(),
            clicks: 1,
        });
    }
    window.run("echo charlie");
    window.shows("charlie");
    assert!(window.view_text().contains("alpha"), "{}", window.screen());
    assert!(window.screen().contains("bravo"), "{}", window.screen());

    window.run("exit");
    window.wait("closed view", |w| w.terminal.tabs.sessions.len() == 1);
    assert!(window.effects.is_empty(), "{:?}", window.effects);
    window.run("echo delta");
    window.shows("delta");
    assert!(window.view_text().contains("bravo"), "{}", window.screen());
}

// Bug: the close mark of a tab kills a program in a view that has no focus (BR-term-07).
#[cfg(unix)]
#[test]
fn closing_a_tab_asks_about_every_view_in_it() {
    let mut window = Window::open();
    window.run("sleep 60");
    window.wait("running program", |w| {
        w.terminal.tabs.active().is_some_and(Session::busy)
    });
    window.act(Action::SplitRight);
    window.act(Action::NewTab);
    let effects = window.terminal.close_tab(0);
    assert!(effects.is_empty() && window.terminal.tabs.len() == 2);
    assert!(window.screen().contains("still running in this tab"));
}
