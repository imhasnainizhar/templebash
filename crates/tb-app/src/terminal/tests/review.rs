//! Tests of the pre-release review findings, each with real shells.

#![cfg(unix)]

use super::*;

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
