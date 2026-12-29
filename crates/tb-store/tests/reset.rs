//! "Reset to saved" for a theme the user has edited.

use std::sync::Arc;

use tb_core::change::{Change, ThemeEdit};
use tb_core::clock::ManualClock;
use tb_core::id::ThemeId;
use tb_core::theme::CursorStyle;
use tb_store::Store;

/// Bug: the theme goes back and the window keeps the edited theme's cursor.
#[test]
fn resetting_the_theme_in_use_brings_its_cursor_back() {
    let dir = tempfile::tempdir().unwrap();
    let clock = Arc::new(ManualClock::default());
    let (mut store, _) = Store::open(dir.path().join("settings.json"), clock);
    let cursor = |store: &Store| store.snapshot().cursor.style;
    store
        .apply(Change::SelectTheme(ThemeId::new("mars")))
        .unwrap();
    let saved = cursor(&store);
    let other = if saved == CursorStyle::Bar {
        CursorStyle::Block
    } else {
        CursorStyle::Bar
    };

    let edit = Change::EditTheme(ThemeId::new("mars"), ThemeEdit::Cursor(other));
    let copy = store.apply(edit).unwrap().new_theme.unwrap();
    assert_eq!(cursor(&store), other);

    store.apply(Change::ResetTheme(copy)).unwrap();
    assert_eq!(cursor(&store), saved);
}
