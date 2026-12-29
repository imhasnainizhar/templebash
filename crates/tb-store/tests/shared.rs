//! Two stores on one file, as two processes have. Each test names the bug it catches.

use std::fs::{self, File};
use std::path::Path;
use std::sync::{Arc, Barrier};
use std::thread;

use tb_core::builtin;
use tb_core::change::Change;
use tb_core::clock::ManualClock;
use tb_core::id::TemplateId;
use tb_store::{Store, StoreError};

fn open(path: &Path) -> Store {
    let (store, problem) = Store::open(path.to_owned(), Arc::new(ManualClock::default()));
    assert!(problem.is_none(), "{problem:?}");
    store
}

fn add_theme() -> Change {
    Change::AddTheme(builtin::themes()[0].clone())
}

/// Bug: a second process writes what it read at its start over the first one's themes.
#[test]
fn a_save_keeps_what_another_process_saved() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    let (mut a, mut b) = (open(&path), open(&path));
    a.apply(add_theme()).unwrap();
    b.apply(Change::SetFontSize(18)).unwrap();

    let both = open(&path).snapshot();
    assert_eq!((both.own_themes.len(), both.font_size), (1, 18));
    assert_eq!(*b.snapshot(), *both, "the second does not show the theme");
}

/// Bug: undo puts back the whole file as it was, and takes the other process's changes with it.
#[test]
fn undo_and_redo_touch_only_this_process_changes() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    let (mut a, mut b) = (open(&path), open(&path));
    a.apply(Change::SetFontSize(18)).unwrap();
    b.apply(add_theme()).unwrap();

    assert!(a.undo().unwrap());
    let undone = open(&path).snapshot();
    assert_eq!((undone.own_themes.len(), undone.font_size), (1, 14));
    b.apply(Change::SetStartScreen(false)).unwrap();
    assert!(a.redo().unwrap());
    let redone = open(&path).snapshot();
    assert_eq!((redone.own_themes.len(), redone.font_size), (1, 18));
    assert!(!redone.start_screen);
}

/// Bug: a file that turned newer or damaged while running is overwritten, or the change is lost.
#[test]
fn a_file_this_version_cannot_read_is_not_overwritten() {
    for other in [r#"{"version": 2}"#, "{ half written"] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let mut store = open(&path);
        store.apply(Change::SetStartScreen(false)).unwrap();
        fs::write(&path, other).unwrap();

        let refused = store.apply(Change::SetFontSize(18));
        assert!(matches!(refused, Err(StoreError::Write(_))), "{refused:?}");
        assert_eq!(fs::read_to_string(&path).unwrap(), other);
        assert_eq!(store.snapshot().font_size, 18, "the change is gone");
        assert!(matches!(store.undo(), Err(StoreError::Write(_))));
        assert_eq!(store.snapshot().font_size, 14);
        assert!(store.redo().is_err());

        // Once it can be read again, what could not be saved goes in with the next change.
        fs::write(&path, r#"{"start_screen": false}"#).unwrap();
        store.apply(Change::SetStartScreen(true)).unwrap();
        let saved = open(&path).snapshot();
        assert_eq!((saved.font_size, saved.start_screen), (18, true));
    }
}

/// Bug: two processes read, then both write, and one change is lost.
#[test]
fn changes_made_at_the_same_moment_are_all_saved() {
    const EACH: usize = 6;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    let start = Barrier::new(2);
    thread::scope(|scope| {
        for _ in 0..2 {
            scope.spawn(|| {
                let mut store = open(&path);
                start.wait();
                for _ in 0..EACH {
                    let copy = Change::DuplicateTemplate(TemplateId::new("boxed"));
                    store.apply(copy).unwrap();
                }
            });
        }
    });
    assert_eq!(open(&path).snapshot().own_templates.len(), 2 * EACH);
}

/// Bug: a lock that a process left behind, or never lets go of, stops every later save.
#[test]
fn a_lock_never_stops_a_save() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    let lock = dir.path().join("settings.json.lock");
    fs::write(&lock, "").unwrap();
    let mut store = open(&path);
    store.apply(Change::SetFontSize(16)).unwrap();

    let held = File::create(&lock).unwrap();
    held.lock().unwrap();
    store.apply(Change::SetFontSize(18)).unwrap();
    assert_eq!(open(&path).snapshot().font_size, 18);
}
