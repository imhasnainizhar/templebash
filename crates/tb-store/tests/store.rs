//! Each test names the bug it catches. Real files, a clock the test moves.

use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use tb_core::builtin;
use tb_core::change::{Change, ColorSlot, ThemeEdit};
use tb_core::clock::ManualClock;
use tb_core::color::Rgb;
use tb_core::id::{TemplateId, ThemeId};
use tb_core::settings::{CursorSettings, Settings};
use tb_store::{LoadProblem, Store, StoreError, ThemeFileError, export_theme, import_theme};

fn open(path: &Path) -> (Store, Option<LoadProblem>, Arc<ManualClock>) {
    let clock = Arc::new(ManualClock::default());
    let (store, problem) = Store::open(path.to_owned(), clock.clone());
    (store, problem, clock)
}

fn color(theme: &str, slot: ColorSlot, rgb: u32) -> Change {
    Change::EditTheme(ThemeId::new(theme), ThemeEdit::Color(slot, Rgb::hex(rgb)))
}

fn builtin_theme(id: &str) -> tb_core::theme::Theme {
    let id = ThemeId::new(id);
    let theme = builtin::themes().iter().find(|t| t.id == id);
    theme.expect("a built-in theme").clone()
}

/// Bug: the second save fails where the file exists (Windows), or is lost.
#[test]
fn saves_over_the_existing_file_and_survives_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("new/folder/settings.json");
    let (mut store, problem, _) = open(&path);
    assert!(problem.is_none(), "a missing file is not a problem");
    store.apply(Change::SetFontSize(18)).unwrap();
    store.apply(Change::SetStartScreen(false)).unwrap();

    let (store, problem, _) = open(&path);
    assert!(problem.is_none(), "{problem:?}");
    assert_eq!(store.snapshot().font_size, 18);
    assert!(!store.snapshot().start_screen);
}

/// Bug: a failed save leaves the change in memory or in the undo history.
#[test]
fn a_failed_write_changes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    let (mut store, _, _) = open(&path);
    store.apply(Change::SetFontSize(18)).unwrap();
    store.undo().unwrap();
    fs::remove_file(&path).unwrap();
    fs::create_dir(&path).unwrap();

    let failed = store.apply(Change::SetFontSize(20));
    assert!(matches!(failed, Err(StoreError::Write(_))), "{failed:?}");
    assert!(matches!(store.redo(), Err(StoreError::Write(_))));
    assert_eq!(store.snapshot().font_size, 14);
    assert!(!store.can_undo() && store.can_redo());
    let left: Vec<_> = fs::read_dir(dir.path()).unwrap().collect();
    assert_eq!(left.len(), 1, "a temporary file stayed: {left:?}");
}

/// Bug: a second damaged file overwrites the one kept before (BR-set-09).
#[test]
fn every_damaged_file_is_kept_under_its_own_name() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    let mut kept = Vec::new();
    for text in ["{ not json", r#"{"font_size": "big"}"#] {
        fs::write(&path, text).unwrap();
        let (mut store, problem, _) = open(&path);
        assert_eq!(*store.snapshot(), Settings::default());
        let Some(LoadProblem::Damaged { kept_as, .. }) = problem else {
            panic!("not reported as damaged: {problem:?}");
        };
        store.apply(Change::SetFontSize(16)).unwrap();
        kept.push((kept_as, text));
    }
    assert_ne!(kept[0].0, kept[1].0);
    for (kept_as, text) in kept {
        assert_eq!(fs::read_to_string(kept_as).unwrap(), text);
    }
}

/// Bug: an older templebash drops what a newer one wrote.
#[test]
fn a_file_from_a_newer_version_is_left_as_it_is() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    let newer = r#"{"version": 2, "font_size": 20, "ligatures": true}"#;
    fs::write(&path, newer).unwrap();

    let (mut store, problem, _) = open(&path);
    assert!(
        matches!(&problem, Some(LoadProblem::Damaged { kept_as, reason })
            if *kept_as == path && reason.contains("newer")),
        "{problem:?}"
    );
    assert!(store.apply(Change::SetFontSize(16)).is_err());
    assert_eq!(fs::read_to_string(&path).unwrap(), newer);
}

/// Bug: a file that could not be read is replaced by defaults once it can be written.
#[test]
fn an_unreadable_file_is_never_overwritten() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    // A folder cannot be read as a file, on every system and also for root.
    fs::create_dir(&path).unwrap();
    let (mut store, problem, _) = open(&path);
    assert!(
        matches!(problem, Some(LoadProblem::Unreadable(_))),
        "{problem:?}"
    );
    fs::remove_dir(&path).unwrap();
    fs::write(&path, "{}").unwrap();

    assert!(store.apply(Change::SetFontSize(16)).is_err());
    assert_eq!(fs::read_to_string(&path).unwrap(), "{}");
}

/// Bug: saving turns a linked settings file into a copy, and the link's target goes stale.
#[cfg(unix)]
#[test]
fn a_symlinked_settings_file_stays_a_link() {
    let dir = tempfile::tempdir().unwrap();
    let (real, link) = (
        dir.path().join("real.json"),
        dir.path().join("settings.json"),
    );
    fs::write(&real, "{}").unwrap();
    std::os::unix::fs::symlink(&real, &link).unwrap();
    let (mut store, _, _) = open(&link);
    store.apply(Change::SetFontSize(16)).unwrap();

    assert!(fs::symlink_metadata(&link).unwrap().is_symlink());
    assert!(
        fs::read_to_string(&real)
            .unwrap()
            .contains("\"font_size\": 16")
    );
}

/// Bug: a speed that is not a number is written as `null`, and the next start calls it damaged.
#[test]
fn a_cursor_speed_that_is_not_a_number_does_not_damage_the_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    let (mut store, _, _) = open(&path);
    let cursor = CursorSettings {
        speed: f32::NAN,
        respect_reduced_motion: false,
        ..CursorSettings::default()
    };
    store.apply(Change::SetCursor(cursor)).unwrap();

    let (store, problem, _) = open(&path);
    assert!(problem.is_none(), "{problem:?}");
    assert_eq!(store.snapshot().cursor.speed, 1.0);
}

/// Bugs: a built-in is changed (BR-set-05), or dependent colours stay as they were.
#[test]
fn editing_a_builtin_theme_edits_a_copy_and_follows_the_colour() {
    let dir = tempfile::tempdir().unwrap();
    let (mut store, _, _) = open(&dir.path().join("settings.json"));
    let applied = store
        .apply(color("midnight", ColorSlot::Accent, 0x202020))
        .unwrap();

    let settings = store.snapshot();
    let copy = applied.new_theme.expect("a copy");
    assert_eq!(settings.theme, copy);
    let colors = settings.find_theme(&copy).unwrap().colors;
    assert_eq!(colors.accent, Rgb::hex(0x202020));
    assert_eq!(colors.accent_text, Rgb::hex(0xffffff));
    assert!(colors.settings_accent.contrast_ratio(Rgb::hex(0x0b0b0b)) >= 4.5);
    assert_eq!(
        settings.find_theme(&ThemeId::new("midnight")).unwrap(),
        &builtin_theme("midnight")
    );
    let deleted = store.apply(Change::DeleteTheme(ThemeId::new("midnight")));
    assert!(matches!(deleted, Err(StoreError::BuiltIn)));
}

/// Bugs: dragging a colour fills the history, or changes far apart become one step.
#[test]
fn changes_close_in_time_are_one_undo_step() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    let (mut store, _, clock) = open(&path);
    let copy = store
        .apply(color("midnight", ColorSlot::Background, 0x101010))
        .unwrap()
        .new_theme
        .unwrap();
    clock.advance(Duration::from_millis(799));
    store
        .apply(color(copy.as_str(), ColorSlot::Background, 0x202020))
        .unwrap();
    clock.advance(Duration::from_millis(800));
    store
        .apply(color(copy.as_str(), ColorSlot::Background, 0x303030))
        .unwrap();

    let background = |s: &Store| {
        let settings = s.snapshot();
        settings
            .find_theme(&settings.theme)
            .unwrap()
            .colors
            .background
    };
    assert!(store.undo().unwrap());
    assert_eq!(background(&store), Rgb::hex(0x202020));
    assert!(store.undo().unwrap());
    assert_eq!(*store.snapshot(), Settings::default());
    assert!(!store.can_undo());
    assert!(store.redo().unwrap());
    assert_eq!(background(&store), Rgb::hex(0x202020));
    assert_eq!(
        background(&open(&path).0),
        Rgb::hex(0x202020),
        "undo not saved"
    );
}

/// Bug: the history grows without end.
#[test]
fn undo_keeps_eighty_steps() {
    let dir = tempfile::tempdir().unwrap();
    let (mut store, _, clock) = open(&dir.path().join("settings.json"));
    for n in 0..90 {
        clock.advance(Duration::from_secs(1));
        store.apply(Change::SetStartScreen(n % 2 == 1)).unwrap();
    }
    let mut steps = 0;
    while store.undo().unwrap() {
        steps += 1;
    }
    assert_eq!(steps, 80);
}

/// Bug: the settings point at a theme or template that is gone.
#[test]
fn deleting_what_is_selected_falls_back_to_a_builtin() {
    let dir = tempfile::tempdir().unwrap();
    let (mut store, _, _) = open(&dir.path().join("settings.json"));
    let template = store
        .apply(Change::DuplicateTemplate(TemplateId::new("boxed")))
        .unwrap()
        .new_template
        .unwrap();
    let mut own = builtin_theme("forest");
    own.template = template.clone();
    let theme = store
        .apply(Change::AddTheme(own))
        .unwrap()
        .new_theme
        .unwrap();
    store.apply(Change::SelectTheme(theme.clone())).unwrap();

    store.apply(Change::DeleteTemplate(template)).unwrap();
    let settings = store.snapshot();
    assert_eq!(settings.template, TemplateId::new("center-top"));
    assert_eq!(
        settings.find_theme(&theme).unwrap().template,
        settings.template
    );

    store.apply(Change::DeleteTheme(theme)).unwrap();
    assert_eq!(store.snapshot().theme, ThemeId::new("midnight"));
}

/// Bug: after a restart, "reset" no longer knows how the theme was added.
#[test]
fn reset_brings_back_the_theme_as_added_after_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    let (mut store, _, _) = open(&path);
    let id = store
        .apply(Change::AddTheme(builtin_theme("mars")))
        .unwrap()
        .new_theme
        .unwrap();
    store
        .apply(color(id.as_str(), ColorSlot::Text, 0x00ff00))
        .unwrap();

    let (mut store, _, _) = open(&path);
    store.apply(Change::ResetTheme(id.clone())).unwrap();
    let settings = store.snapshot();
    let reset = settings.find_theme(&id).unwrap();
    assert_eq!(reset.colors, builtin_theme("mars").colors);
}

/// Bugs: export loses a colour, or an imported name hides an existing one (BH-set-07).
#[test]
fn an_exported_theme_comes_back_under_a_new_name() {
    let dir = tempfile::tempdir().unwrap();
    let (mut store, _, _) = open(&dir.path().join("settings.json"));
    let original = builtin_theme("organic");
    let imported = import_theme(&export_theme(&original)).unwrap();
    let id = store
        .apply(Change::AddTheme(imported))
        .unwrap()
        .new_theme
        .unwrap();

    let settings = store.snapshot();
    let back = settings.find_theme(&id).unwrap();
    assert_eq!(back.name, "Organic 2");
    let (a, b) = (back.colors, original.colors);
    assert_eq!(
        (
            a.background,
            a.text,
            a.dim,
            a.accent,
            a.faint,
            a.cursor,
            a.selection,
            a.ansi
        ),
        (
            b.background,
            b.text,
            b.dim,
            b.accent,
            b.faint,
            b.cursor,
            b.selection,
            b.ansi
        ),
    );
    assert_eq!(
        (&back.template, &back.art, back.cursor),
        (&original.template, &original.art, original.cursor)
    );
}

/// Bug: a file the preview wrote is refused, or names art the app does not have.
#[test]
fn reads_a_short_file_as_the_preview_writes_it() {
    let theme = import_theme(
        r##"{"templebash-theme": 1, "art": "temple", "colors": {"background": "#000",
            "text": "ccc", "dim": "#888888", "accent": "#9bd48b", "border": "#444",
            "cursor": "#fff"}}"##,
    )
    .unwrap();
    assert_eq!(theme.art.as_str(), "temple-small");
    assert_eq!(theme.colors.text, Rgb::hex(0xcccccc));
    assert_eq!(
        theme.colors.ansi[1],
        builtin_theme("midnight").colors.ansi[1]
    );
    assert_eq!(theme.colors.ansi[15], Rgb::hex(0xffffff));
}

/// Bug: a bad file is taken in part (BH-set-07).
#[test]
fn bad_theme_files_are_refused() {
    let good = export_theme(&builtin_theme("forest"));
    let with = |from: &str, to: &str| {
        assert!(good.contains(from), "{from}");
        import_theme(&good.replacen(from, to, 1))
    };
    let color = |r: Result<_, _>| matches!(r, Err(ThemeFileError::Color(_)));
    assert!(color(with("#09130c", "#09130g")), "bad hex");
    assert!(color(with("\"dim\"", "\"din\"")), "missing colour");
    assert!(color(with("\"#172c1d\",", "")), "fifteen ANSI colours");
    assert!(matches!(
        with("\"templebash-theme\": 1", "\"templebash-theme\": 2"),
        Err(ThemeFileError::NotATheme)
    ));
    let huge = format!("{good}{}", " ".repeat(70_000));
    assert!(matches!(
        import_theme(&huge),
        Err(ThemeFileError::NotATheme)
    ));
    assert!(matches!(import_theme("{"), Err(ThemeFileError::Json(_))));
}

/// Bugs: a built-in theme raises a warning, or an unreadable colour raises none (BH-set-06).
#[test]
fn warns_about_colours_under_the_contrast_limit() {
    for theme in builtin::themes() {
        assert_eq!(theme.colors.low_contrast(), [], "{}", theme.name);
    }
    let mut colors = builtin_theme("midnight").colors;
    colors.accent = colors.background;
    let low = colors.low_contrast();
    assert_eq!(low.len(), 1, "{low:?}");
    assert_eq!(low[0].slot, ColorSlot::Accent);
}
