//! A store with no file, for a user with no home folder.

use std::sync::Arc;

use tb_core::change::Change;
use tb_core::clock::ManualClock;
use tb_core::id::ThemeId;
use tb_store::Store;

/// Bug: with no home folder every change was refused, so picking a theme or zooming did nothing.
#[test]
fn a_store_with_no_file_keeps_changes_for_the_session() {
    let mut store = Store::unsaved(Arc::new(ManualClock::default()));
    store.apply(Change::SetFontSize(18)).unwrap();
    store
        .apply(Change::SelectTheme(ThemeId::new("forest")))
        .unwrap();
    assert_eq!(store.snapshot().font_size, 18);
    assert_eq!(store.snapshot().theme, ThemeId::new("forest"));

    assert!(store.undo().unwrap());
    assert_eq!(store.snapshot().theme, ThemeId::new("midnight"));
    assert!(store.redo().unwrap());
    assert_eq!(store.snapshot().theme, ThemeId::new("forest"));
}
