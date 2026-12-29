//! Tests of the findings of the last review before the release, with real shells.

#![cfg(unix)]

use super::*;
use tb_core::geom::CellPos;
use tb_core::input::{CellSide, MouseButton, MouseEvent, MouseKind};

fn click(window: &mut Window, button: MouseButton, col: usize) {
    let effects = window.terminal.mouse(MouseEvent {
        kind: MouseKind::Press(button),
        pos: CellPos::new(u16::try_from(col).unwrap(), 0),
        side: CellSide::Left,
        mods: Modifiers::empty(),
        clicks: 1,
    });
    window.effects.extend(effects);
}

// Bug: the click that ends a tab's name field is resolved on the bar without the field, so the tabs
// to its right have moved: a click on a name closes that tab, or opens the menu of another one.
#[test]
fn a_click_while_a_tab_is_renamed_hits_what_was_on_screen() {
    let mut window = Window::open();
    window.act(Action::NewTab);
    window.act(Action::NewTab);
    let tabs: Vec<_> = window.terminal.tabs.panes.tabs();
    for (&tab, name) in tabs.iter().zip(["~", "build", "logs"]) {
        window.terminal.tabs.names.insert(tab, name.into());
    }

    for button in [MouseButton::Left, MouseButton::Right] {
        window.terminal.select(0);
        window.terminal.start_rename(tabs[0]);
        for c in "abcde".chars() {
            let typed = c.to_string();
            window.press(Key::Char(c), Modifiers::empty(), Some(&typed));
        }
        let bar = window.screen();
        let bar = bar.lines().find(|l| l.contains("logs")).expect("the bar");
        let logs = bar.chars().collect::<Vec<_>>();
        let logs = logs.windows(4).position(|w| w == ['l', 'o', 'g', 's']);
        click(&mut window, button, logs.expect("the third tab") + 1);

        assert_eq!(window.terminal.tabs.len(), 3, "{}", window.screen());
        match button {
            MouseButton::Right => assert_eq!(window.terminal.menu_tab, Some(tabs[2])),
            _ => assert_eq!(window.terminal.tabs.panes.active_tab(), tabs[2]),
        }
    }
}

// Bug: closing the last view ends its shell on a thread nobody joins, so the program can end first
// and leave the shell running.
#[test]
fn closing_the_last_view_hands_its_shell_on_to_be_waited_for() {
    let file = std::env::temp_dir().join(format!("tb-app-{}-last", std::process::id()));
    let _ = std::fs::remove_file(&file);
    let mut window = Window::open();
    window.run(&format!(
        "trap '' HUP; echo $$ > '{}'; echo deaf; sleep 30",
        file.display()
    ));
    window.shows("\ndeaf");
    let shell = std::fs::read_to_string(&file).unwrap().trim().to_owned();

    window.act(Action::CloseView);
    window.press(Key::Char('y'), Modifiers::empty(), Some("y"));
    assert_eq!(window.effects, [Effect::CloseWindow]);
    // What the event loop does with a window that is going.
    for ending in window.terminal.shut_down() {
        ending.join().unwrap();
    }

    let alive = std::process::Command::new("/bin/sh")
        .args(["-c", "kill -0 \"$1\" 2>/dev/null", "sh", &shell])
        .status()
        .unwrap();
    assert!(!alive.success(), "the shell {shell} is still there");
}

// Bug: in a very low window the paste question shows no pasted line, and `y` still runs them.
#[test]
fn a_low_window_shows_the_paste_or_does_not_take_it() {
    let mut window = Window::open();
    window.terminal.resize(GridSize::new(80, 7));
    window.terminal.paste("echo one\necho two\necho three\n");
    let seen = window.screen();
    assert!(
        seen.contains("echo one") && seen.contains("1 more") || seen.contains("echo three"),
        "{seen}"
    );

    window.terminal.resize(GridSize::new(80, 4));
    window.press(Key::Char('y'), Modifiers::empty(), Some("y"));
    let seen = window.screen();
    assert!(seen.contains("Too low to show the paste"), "{seen}");
    assert!(!seen.contains("[y]"), "{seen}");

    // Still open: with more room it shows the lines and takes the yes.
    window.terminal.resize(GridSize::new(80, 24));
    assert!(window.screen().contains("Paste 3 lines?"));
    window.press(Key::Char('y'), Modifiers::empty(), Some("y"));
    window.shows("\none");
}

// Bug: a start screen value that failed or came too late is asked for again at every theme change,
// which keeps the window waiting and piles up slow programs.
#[test]
fn a_value_the_system_did_not_give_is_not_asked_for_again() {
    let mut known = HashMap::new();
    let mut asked = Vec::new();
    for _ in 0..2 {
        let values = start::recall([Field::Gpu, Field::Host], &mut known, |fields| {
            asked.extend(fields);
            HashMap::from([(Field::Host, "box".to_owned())])
        });
        assert_eq!(values, HashMap::from([(Field::Host, "box".to_owned())]));
    }
    assert_eq!(asked, [Field::Gpu, Field::Host]);
}
