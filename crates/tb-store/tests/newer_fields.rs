//! Fields that only a later templebash of the same settings version wrote.

use std::fs;
use std::path::Path;
use std::sync::Arc;

use serde_json::{Value, json};
use tb_core::change::Change;
use tb_core::clock::ManualClock;
use tb_core::settings::Settings;
use tb_store::{LoadProblem, Store};

fn open(path: &Path) -> (Store, Option<LoadProblem>) {
    Store::open(path.to_owned(), Arc::new(ManualClock::default()))
}

/// Bug (#200): a field that a later templebash of the same settings version added to the settings
/// is dropped by an older version when it saves, so the user's choice goes back to its default.
#[test]
fn fields_only_a_newer_version_reads_are_kept_and_written_back() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    let fields = [
        ("", "ligatures", json!(true)),
        ("/cursor", "glow", json!({"radius": 3})),
        ("/cursor/style", "beam_width", json!(2)),
        ("/window", "fade", json!(0.5)),
        ("/panes", "gap", json!(2)),
        ("/suggestions", "max_rows", json!(5)),
        ("/suggestions/list", "max_shown", json!(8)),
    ];
    let mut written = serde_json::to_value(Settings::default()).unwrap();
    written["font_size"] = json!(18);
    written["cursor"]["effect"] = json!("water");
    written["cursor"]["speed"] = json!(1.5);
    written["window"]["transparency"] = json!(10);
    for (at, key, value) in &fields {
        let object = if at.is_empty() {
            written.as_object_mut().unwrap()
        } else {
            written.pointer_mut(at).unwrap().as_object_mut().unwrap()
        };
        object.insert((*key).to_owned(), value.clone());
    }
    fs::write(&path, written.to_string()).unwrap();

    let (mut store, problem) = open(&path);
    assert!(problem.is_none(), "{problem:?}");
    assert_eq!(store.snapshot().font_size, 18);
    assert_eq!(store.snapshot().cursor.speed, 1.5);

    store.apply(Change::SetFontSize(16)).unwrap();
    let saved: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(saved["font_size"], 16);
    assert_eq!(saved["cursor"]["effect"], "water");
    for (at, key, value) in &fields {
        let object = if at.is_empty() {
            saved.as_object().unwrap()
        } else {
            saved.pointer(at).unwrap().as_object().unwrap()
        };
        assert_eq!(object.get(*key), Some(value), "{at}/{key}");
    }
}
