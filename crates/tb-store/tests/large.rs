//! A template with its own large size, in the settings file.

use std::fs;
use std::sync::Arc;

use serde_json::{Value, json};
use tb_core::change::{Change, SizeEdit, TemplateEdit};
use tb_core::clock::ManualClock;
use tb_core::id::TemplateId;
use tb_core::template::SizeClass;
use tb_store::Store;

/// Bug: 1.1.0 reads a template with a large size and drops that size on its next save, because the
/// mode is one it knows; or this version loses the size on the way, or marks every template.
#[test]
fn a_large_size_is_saved_in_a_mode_that_older_versions_leave_alone() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    let open = || Store::open(path.clone(), Arc::new(ManualClock::default())).0;
    let read = || -> Value { serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap() };

    let mut store = open();
    let id = store
        .apply(Change::DuplicateTemplate(TemplateId::new("center-top")))
        .unwrap()
        .new_template
        .unwrap();
    let plain = read()["own_templates"][0].clone();
    assert!(plain.get("large").is_none() && plain["layout"]["mode"] != "large");

    let mut piece = store.snapshot().own_templates[0].pieces[0].clone();
    piece.x = 180;
    let edit = TemplateEdit::At(SizeClass::Large, SizeEdit::UpdatePiece(piece));
    store.apply(Change::EditTemplate(id, edit)).unwrap();

    let file = read()["own_templates"][0].clone();
    assert_eq!(file["layout"]["mode"], json!("large"));
    assert_eq!(file["layout"]["wide_mode"], json!("responsive"));
    assert_eq!(file["large"]["pieces"][0]["x"], 180);
    assert_eq!(file["pieces"], plain["pieces"]);

    let saved = store.snapshot().own_templates[0].clone();
    assert_eq!(open().snapshot().own_templates[0], saved);
}
