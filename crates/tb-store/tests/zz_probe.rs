//! Temporary: hammers one settings file from two stores and prints what was lost.

use std::sync::{Arc, Barrier};
use std::thread;

use tb_core::change::Change;
use tb_core::clock::ManualClock;
use tb_core::id::TemplateId;
use tb_store::Store;

#[test]
fn probe() {
    const EACH: usize = 100;
    for round in 0..4 {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let open = || Store::open(path.clone(), Arc::new(ManualClock::default())).0;
        let start = Barrier::new(2);
        thread::scope(|scope| {
            for _ in 0..2 {
                scope.spawn(|| {
                    let mut store = open();
                    start.wait();
                    for _ in 0..EACH {
                        let copy = Change::DuplicateTemplate(TemplateId::new("boxed"));
                        store.apply(copy).unwrap();
                    }
                });
            }
        });
        let saved = open().snapshot().own_templates.len();
        eprintln!("PROBE round {round}: saved {saved} of {}", 2 * EACH);
    }
}
