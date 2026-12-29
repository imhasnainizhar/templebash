//! Closing while a plugin command runs, when a view ends by itself.

use super::*;

const YES: &str = "[y] close window";

// Bug: the last shell exits, or Enter closes an ended view, and the running plugin command is
// killed unasked.
#[test]
fn a_last_view_that_ends_while_a_plugin_runs_asks_first() {
    let mut window = Window::open();
    window
        .terminal
        .set_plugin_job(Some("Claude: add a@b".into()));
    // Two lines: cmd.exe does not split on `;`. The output is its own line, unlike the typed one.
    window.run("echo kept");
    window.wait("output", |w| {
        w.view_text().lines().any(|line| line.trim() == "kept")
    });
    window.run("exit");
    window.wait("question or closed window", |w| {
        w.effects.contains(&Effect::CloseWindow) || w.screen().contains(YES)
    });
    assert!(
        !window.effects.contains(&Effect::CloseWindow),
        "{:?}",
        window.effects
    );

    window.press(Key::Char('n'), Modifiers::empty(), Some("n"));
    let seen = window.screen();
    assert!(seen.contains("kept") && !seen.contains(YES), "{seen}");

    // The ended view that stayed: Enter closes it, so it asks again.
    window.effects.clear();
    window.press(Key::Enter, Modifiers::empty(), None);
    assert!(window.effects.is_empty(), "{:?}", window.effects);
    assert!(window.screen().contains(YES), "{}", window.screen());
}

// Bug: the plugin command ends and the window stays open behind a question that has lost its words.
#[test]
fn a_question_only_about_the_plugin_closes_the_window_when_it_ends() {
    let mut window = Window::open();
    window
        .terminal
        .set_plugin_job(Some("Claude: add a@b".into()));
    assert!(window.terminal.request_close().is_empty());
    assert!(window.terminal.settle_question().is_empty());
    window.terminal.set_plugin_job(None);
    assert_eq!(window.terminal.settle_question(), [Effect::CloseWindow]);
}

// Bug: the end of the plugin command closes the window over a program that is still running, or a
// later end of that program closes it unasked.
#[cfg(unix)]
#[test]
fn a_question_also_about_a_program_stays_when_the_plugin_ends() {
    let mut window = Window::open();
    window.run("sleep 60");
    window.wait("running program", |w| {
        w.terminal.tabs.active().is_some_and(Session::busy)
    });
    window
        .terminal
        .set_plugin_job(Some("Claude: add a@b".into()));
    assert!(window.terminal.request_close().is_empty());
    window.terminal.set_plugin_job(None);
    assert!(window.terminal.settle_question().is_empty());
    let seen = window.screen();
    assert!(seen.contains("A program is still running."), "{seen}");
    assert!(
        !seen.contains("plugin command") && seen.contains(YES),
        "{seen}"
    );

    window.press(Key::Char('n'), Modifiers::empty(), Some("n"));
    assert!(window.effects.is_empty(), "{:?}", window.effects);
}
