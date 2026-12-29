//! A settings file that is a symbolic link.
#![cfg(unix)]

use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;
use std::sync::Arc;

use tb_core::change::Change;
use tb_core::clock::ManualClock;
use tb_store::{LoadProblem, Store};

fn open(path: &Path) -> (Store, Option<LoadProblem>) {
    Store::open(path.to_owned(), Arc::new(ManualClock::default()))
}

fn is_link(path: &Path) -> bool {
    fs::symlink_metadata(path).unwrap().is_symlink()
}

/// Bug: a link to a file that is not there yet makes every save fail.
#[test]
fn a_link_to_a_file_not_yet_written_is_written_through() {
    let dir = tempfile::tempdir().unwrap();
    let link = dir.path().join("settings.json");
    symlink("dotfiles/real.json", &link).unwrap();
    let (mut store, problem) = open(&link);
    assert!(problem.is_none(), "{problem:?}");
    store.apply(Change::SetFontSize(16)).unwrap();

    assert!(is_link(&link));
    let real = fs::read_to_string(dir.path().join("dotfiles/real.json")).unwrap();
    assert!(real.contains("\"font_size\": 16"), "{real}");
}

/// Bug: a damaged linked file has its link renamed away, and the next save leaves a plain file.
#[test]
fn a_damaged_linked_file_is_kept_and_the_link_stays() {
    let dir = tempfile::tempdir().unwrap();
    let (real, link) = (
        dir.path().join("real.json"),
        dir.path().join("settings.json"),
    );
    fs::write(&real, "{ not json").unwrap();
    symlink(&real, &link).unwrap();
    let (mut store, problem) = open(&link);
    let Some(LoadProblem::Damaged { kept_as, .. }) = problem else {
        panic!("not reported as damaged: {problem:?}");
    };
    assert_eq!(fs::read_to_string(kept_as).unwrap(), "{ not json");
    store.apply(Change::SetFontSize(16)).unwrap();

    assert!(is_link(&link));
    assert!(fs::read_to_string(&real).unwrap().contains("font_size"));
}
