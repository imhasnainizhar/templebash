//! A drag in the colour picker is one undo step (BH-set-16).

use std::fs;
use std::sync::Arc;
use std::time::Duration;

use tb_core::change::{Change, ColorSlot, ThemeEdit};
use tb_core::clock::ManualClock;
use tb_core::color::Rgb;
use tb_core::id::ThemeId;
use tb_store::Store;

// Bug: a drag held still for a moment, or longer than the joining time, leaves several undo
// steps, so that one undo goes back to a colour in the middle of the drag.
#[test]
fn a_drag_with_long_rests_is_one_undo_step() {
    let clock = Arc::new(ManualClock::default());
    let mut store = Store::unsaved(clock.clone());
    let edit = |id: &ThemeId, edit| Change::EditTheme(id.clone(), edit);
    let slot = ColorSlot::Accent;
    let first = ThemeEdit::Color(slot, Rgb::hex(0x110000));
    let copy = store
        .apply(edit(&ThemeId::new("midnight"), first))
        .unwrap()
        .new_theme
        .expect("a copy of the built-in");
    for rgb in [0x220000, 0x330000] {
        clock.advance(Duration::from_secs(5));
        let more = ThemeEdit::DragColor(slot, Rgb::hex(rgb));
        store.apply(edit(&copy, more)).unwrap();
    }
    let settings = store.snapshot();
    let theme = settings.find_theme(&copy).expect("the copy");
    assert_eq!(theme.colors.accent, Rgb::hex(0x330000));

    assert!(store.undo().unwrap());
    assert_eq!(store.snapshot().theme, ThemeId::new("midnight"));
    assert!(!store.can_undo());
}

// Bug: the first change of a drag cannot be saved, and the next one joins a change made minutes
// before, so that one undo takes both back.
#[test]
fn nothing_joins_an_old_step_after_a_change_that_was_not_saved() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    let clock = Arc::new(ManualClock::default());
    let (mut store, _) = Store::open(path.clone(), clock.clone());
    let slot = ColorSlot::Accent;
    let edit = |id: &ThemeId, edit| Change::EditTheme(id.clone(), edit);
    let first = ThemeEdit::Color(slot, Rgb::hex(0x110000));
    let midnight = ThemeId::new("midnight");
    let applied = store.apply(edit(&midnight, first)).unwrap();
    let copy = applied.new_theme.expect("a copy of the built-in");

    clock.advance(Duration::from_secs(300));
    fs::remove_file(&path).unwrap();
    fs::create_dir(&path).unwrap();
    let lost = ThemeEdit::Color(slot, Rgb::hex(0x220000));
    assert!(store.apply(edit(&copy, lost)).is_err());
    fs::remove_dir(&path).unwrap();

    let more = ThemeEdit::DragColor(slot, Rgb::hex(0x330000));
    store.apply(edit(&copy, more)).unwrap();
    assert!(store.undo().unwrap());
    let settings = store.snapshot();
    let theme = settings.find_theme(&copy).expect("the copy");
    assert_eq!(theme.colors.accent, Rgb::hex(0x110000));
}
