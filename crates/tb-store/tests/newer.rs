//! A file that a later templebash of the same settings version wrote.

use std::fs;
use std::path::Path;
use std::sync::Arc;

use serde_json::{Value, json};
use tb_core::art;
use tb_core::builtin;
use tb_core::change::Change;
use tb_core::clock::ManualClock;
use tb_core::id::ThemeId;
use tb_store::{LoadProblem, Store};

fn open(path: &Path) -> (Store, Option<LoadProblem>) {
    Store::open(path.to_owned(), Arc::new(ManualClock::default()))
}

fn read(path: &Path) -> Value {
    serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
}

fn push(file: &mut Value, list: &str, entry: &Value) {
    file[list].as_array_mut().unwrap().push(entry.clone());
}

/// Bug: one new action, colour field or line style makes an older version call the whole file
/// damaged and start with defaults, or drop the new parts when it saves (BH-set-08).
#[test]
fn what_only_a_newer_version_reads_is_skipped_and_kept() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    let (mut store, _) = open(&path);
    store
        .apply(Change::AddTheme(builtin::themes()[0].clone()))
        .unwrap();
    store.apply(Change::SetFontSize(18)).unwrap();

    let mut file = read(&path);
    let shortcut = json!({"action": "zoom_view", "chord": file["shortcuts"][0]["chord"]});
    let mut theme = file["own_themes"][0].clone();
    theme["id"] = json!("later");
    theme["cursor"]["shape"] = json!("beam");
    let mut original = file["theme_originals"][0].clone();
    original["id"] = json!("later");
    let mut template = serde_json::to_value(&builtin::templates()[0]).unwrap();
    template["id"] = json!("later-template");
    template["layout"]["mode"] = json!("tiled");
    let mut piece = serde_json::to_value(&art::library()[0]).unwrap();
    piece["id"] = json!("later-art");
    piece["frames"] = json!(3);
    push(&mut file, "shortcuts", &shortcut);
    push(&mut file, "own_themes", &theme);
    push(&mut file, "theme_originals", &original);
    push(&mut file, "own_templates", &template);
    push(&mut file, "own_art", &piece);
    file["theme"] = json!("later");
    file["template"] = json!("later-template");
    file["panes"]["line"] = json!("wavy");
    file["panes"]["color"] = json!("orange");
    file["shell"] = json!({"container": "dev"});
    file["cursor"]["style"]["shape"] = json!("beam");
    fs::write(&path, file.to_string()).unwrap();

    let (mut store, problem) = open(&path);
    assert!(problem.is_none(), "{problem:?}");
    let settings = store.snapshot();
    assert_eq!((settings.font_size, settings.own_themes.len()), (18, 1));
    assert_eq!(settings.theme, ThemeId::new("midnight"));
    assert!(settings.own_templates.is_empty() && settings.own_art.is_empty());

    store.apply(Change::SetFontSize(16)).unwrap();
    let saved = read(&path);
    assert_eq!(saved["font_size"], 16);
    for (list, entry) in [
        ("shortcuts", &shortcut),
        ("own_themes", &theme),
        ("theme_originals", &original),
        ("own_templates", &template),
        ("own_art", &piece),
    ] {
        let list_now = saved[list].as_array().unwrap();
        assert!(list_now.contains(entry), "{list} lost {entry}");
    }
    for at in [
        "/theme",
        "/template",
        "/panes/line",
        "/panes/color",
        "/shell",
        "/cursor/style/shape",
    ] {
        assert_eq!(saved.pointer(at), file.pointer(at), "{at}");
    }

    // What the user chooses here replaces the newer value.
    store
        .apply(Change::SelectTheme(ThemeId::new("forest")))
        .unwrap();
    assert_eq!(read(&path)["theme"], "forest");
}
