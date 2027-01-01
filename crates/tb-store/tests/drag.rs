//! A drag in the colour picker is one undo step (BH-set-16).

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
