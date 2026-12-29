//! Combining marks are limited before a cell can scroll into the history.
#![cfg(unix)]

use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use tb_core::geom::{CellPos, GridSize};
use tb_core::id::ViewId;
use tb_core::input::{CellSide, Modifiers, MouseButton, MouseEvent, MouseKind};
use tb_term::{ShellCommand, View, ViewOptions};

/// The characters of the first cell of the history, after a `printf` of `before`, an `x` with a
/// hundred marks, a scroll of the whole screen and `after`.
fn scrolled_off(before: &str, after: &str) -> usize {
    let script = format!(
        r#"m=$(printf '\xcc\x81%.0s' {{1..100}}); printf "{before}x$m\033[30Sready{after}"; sleep 30"#
    );
    let command = ShellCommand {
        program: "/bin/bash".into(),
        args: ["--norc", "--noprofile", "-c", &script]
            .map(Into::into)
            .into(),
        env: Vec::new(),
        cwd: None,
    };
    let options = ViewOptions {
        command,
        size: GridSize::new(80, 24),
        scrollback_lines: 100,
    };
    let mut view = View::spawn(ViewId(1), options, Arc::new(|| {})).unwrap();
    let end = Instant::now() + Duration::from_secs(30);
    while !view
        .snapshot()
        .cells()
        .iter()
        .map(|c| c.ch)
        .collect::<String>()
        .contains("ready")
    {
        view.poll_events();
        assert!(Instant::now() < end, "no output");
        thread::sleep(Duration::from_millis(5));
    }
    view.scroll(1000);
    let mut click = MouseEvent {
        kind: MouseKind::Press(MouseButton::Left),
        pos: CellPos::new(0, 0),
        side: CellSide::Left,
        mods: Modifiers::empty(),
        clicks: 2,
    };
    view.send_mouse(&click).unwrap();
    click.kind = MouseKind::Release(MouseButton::Left);
    view.send_mouse(&click).unwrap();
    view.selection_text().unwrap().chars().count()
}

// Bug: a cell that scrolls away in the same read as its marks keeps all of them.
#[test]
fn a_cell_that_scrolls_away_at_once_keeps_only_a_few_marks() {
    assert_eq!(scrolled_off("", ""), 17);
}

// Bug: the same after a synchronized update, which is drawn all at once when it ends.
#[test]
fn a_synchronized_update_keeps_only_a_few_marks() {
    assert_eq!(scrolled_off(r"\033[?2026h", r"\033[?2026l"), 17);
}
