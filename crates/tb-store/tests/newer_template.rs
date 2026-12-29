//! An own theme whose default template only a later templebash can read.

use std::fs;
use std::sync::Arc;

use serde_json::{Value, json};
use tb_core::builtin;
use tb_core::change::{Change, ColorSlot, ThemeEdit};
use tb_core::clock::ManualClock;
use tb_core::color::Rgb;
use tb_core::id::TemplateId;
use tb_store::Store;

/// Bug: the theme was saved pointing at center-top, so the newer templebash lost which template
/// it goes with.
#[test]
fn a_theme_keeps_the_template_that_only_a_newer_version_reads() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    let open = || Store::open(path.clone(), Arc::new(ManualClock::default())).0;
    let read = || -> Value { serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap() };

    let mut store = open();
    let theme = store
        .apply(Change::AddTheme(builtin::themes()[0].clone()))
        .unwrap()
        .new_theme
        .unwrap();
    let template = store
        .apply(Change::DuplicateTemplate(TemplateId::new("center-top")))
        .unwrap()
        .new_template
        .unwrap();
    store
        .apply(Change::EditTheme(
            theme.clone(),
            ThemeEdit::Template(template.clone()),
        ))
        .unwrap();

    let mut file = read();
    file["own_templates"][0]["layout"]["mode"] = json!("tiled");
    fs::write(&path, file.to_string()).unwrap();

    let mut store = open();
    let red = ThemeEdit::Color(ColorSlot::Text, Rgb::hex(0xc80000));
    store.apply(Change::EditTheme(theme, red)).unwrap();
    assert_eq!(read()["own_themes"][0]["template"], template.as_str());
}
