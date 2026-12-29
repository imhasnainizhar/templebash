//! Tests of the start screen as a window opens with it.

use super::*;
use tb_core::color::Rgb;
use tb_core::grid::CellColor;
use tb_core::settings::Settings;

/// A window of the given size that has just drawn its start screen.
fn started(cols: u16, rows: u16, settings: &Settings) -> Window {
    let mut window = Window::open();
    window.terminal.resize(GridSize::new(cols, rows));
    window.terminal.show_start_screen(settings);
    window
}

// Bug: the start screen, which templebash draws itself, counts as the shell's first output, and
// the start is timed to a frame with no prompt.
#[test]
fn only_the_shell_makes_the_first_output() {
    let mut window = started(80, 24, &Settings::default());
    assert!(window.view_text().contains("templebash"));
    assert!(!window.terminal.shell_has_output());
    window.wait("shell output", |w| w.terminal.shell_has_output());
}

// Bug: in a small window the art has no smaller version, and its top has scrolled away when the
// window opens (BR-start-09).
#[test]
fn a_small_window_leaves_the_art_out_rather_than_cut_it() {
    let window = started(60, 18, &Settings::default());
    let view = window.terminal.view().expect("a view").snapshot();
    assert_eq!(view.history_len, 0, "{}", window.screen());
    let rows: Vec<String> = window.view_text().lines().map(str::to_owned).collect();
    // The boxes moved up into the art's place, and the prompt has its row below them.
    assert!(rows[0].contains("templebash"), "{}", window.screen());
}

/// The colours fixed in the focused view's text, whatever the theme in use is.
fn fixed_colors(window: &Window) -> Vec<Rgb> {
    let view = window.terminal.view().expect("a view").snapshot();
    let ink = view.cells().iter().filter(|c| c.ch != ' ');
    ink.filter_map(|c| match c.fg {
        CellColor::Rgb(rgb) => Some(rgb),
        _ => None,
    })
    .collect()
}

// Bugs: accent and faint are drawn as the nearest palette colour or a dimmed grey; the start
// screen keeps the old colours after a theme change; text above a command changes colour.
#[test]
fn accent_and_faint_are_the_themes_own_colors_until_a_command_has_run() {
    let themes = tb_core::builtin::themes();
    let (midnight, forest, mars) = (&themes[1], &themes[4], &themes[3]);
    let mut settings = Settings {
        theme: midnight.id.clone(),
        template: tb_core::id::TemplateId::new("sym-boxes"),
        ..Settings::default()
    };
    let mut window = started(112, 40, &settings);
    let seen = fixed_colors(&window);
    assert!(seen.contains(&midnight.colors.accent), "{seen:?}");
    assert!(seen.contains(&midnight.colors.faint), "{seen:?}");

    settings.theme = forest.id.clone();
    window.terminal.retheme_start_screen(&settings);
    let seen = fixed_colors(&window);
    assert!(seen.contains(&forest.colors.accent), "{seen:?}");
    assert!(seen.contains(&forest.colors.faint), "{seen:?}");
    assert!(!seen.contains(&midnight.colors.accent), "{seen:?}");

    window.run("echo ran");
    window.shows("\nran");
    settings.theme = mars.id.clone();
    window.terminal.retheme_start_screen(&settings);
    let seen = fixed_colors(&window);
    assert!(seen.contains(&forest.colors.accent), "{seen:?}");
    assert!(!seen.contains(&mars.colors.accent), "{seen:?}");
}
