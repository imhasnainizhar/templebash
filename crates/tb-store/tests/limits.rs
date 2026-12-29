//! Numbers from a hand-edited or corrupted file.

use std::fs;
use std::sync::Arc;

use tb_core::builtin;
use tb_core::clock::ManualClock;
use tb_core::settings::Settings;
use tb_store::Store;

/// Bug: a piece at row 65535 overflows the layout at every start.
#[test]
fn piece_positions_and_sizes_are_limited() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    let mut own = builtin::templates()[0].clone();
    own.id.0 = "mine".into();
    for piece in &mut own.pieces {
        (piece.x, piece.y, piece.width, piece.height) = (u16::MAX, u16::MAX, u16::MAX, u16::MAX);
    }
    let settings = Settings {
        own_templates: vec![own],
        ..Settings::default()
    };
    fs::write(&path, serde_json::to_vec(&settings).unwrap()).unwrap();

    let (store, problem) = Store::open(path, Arc::new(ManualClock::default()));
    assert!(problem.is_none(), "{problem:?}");
    for piece in &store.snapshot().own_templates[0].pieces {
        assert_eq!(
            (piece.x, piece.y, piece.width, piece.height),
            (170, 200, 170, 60)
        );
    }
}
