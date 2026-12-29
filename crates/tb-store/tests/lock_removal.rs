//! Windows: the lock file while another process is removing it.
#![cfg(windows)]

use std::fs::OpenOptions;
use std::os::windows::fs::OpenOptionsExt;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use tb_core::change::Change;
use tb_core::clock::ManualClock;
use tb_store::Store;

/// Bug: the handle that removes the lock file shuts a save out, which then goes on without the
/// lock and can overwrite what another process saves at that moment.
#[test]
fn a_save_waits_while_the_lock_file_is_being_removed() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    let (mut store, _) = Store::open(path, Arc::new(ManualClock::default()));
    // A removal holds the file with delete access, which the lock's own open does not share.
    let remover = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .access_mode(0x0001_0000)
        .share_mode(0x1 | 0x2 | 0x4)
        .open(dir.path().join("settings.json.lock"))
        .unwrap();

    let removed = AtomicBool::new(false);
    thread::scope(|scope| {
        scope.spawn(|| {
            thread::sleep(Duration::from_millis(200));
            removed.store(true, Ordering::SeqCst);
            drop(remover);
        });
        store.apply(Change::SetFontSize(18)).unwrap();
        assert!(removed.load(Ordering::SeqCst), "saved without the lock");
    });
}
