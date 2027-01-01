//! The large size in a terminal view: the same cells as the canvas of Settings at 200 by 56
//! (BH-set-15), and what a view with fewer rows keeps (BH-start-55).

use std::path::Path;

use tb_core::builtin;
use tb_core::geom::GridSize;
use tb_core::settings::Settings;
use tb_core::start::{CommandValues, Screen, in_view};
use tb_core::template::Template;

use super::{Shared, ansi, as_in_view, composer, composer_within, lock};
use std::collections::HashMap;
use std::sync::Arc;
use tb_core::geom::CELL_ADVANCE;
use tb_core::template::SizeClass;
use tb_term::Space;

/// Bug: Settings composes the large size another way than the terminal, so that pictures are placed
/// or sized differently there, before the first edit or after it.
#[test]
fn the_large_canvas_shows_the_cells_of_the_terminal() {
    let mut differs = Vec::new();
    for template in builtin::templates() {
        let settings = Settings {
            template: template.id.clone(),
            ..Settings::default()
        };
        let theme = settings.find_theme(&settings.theme).expect("the theme");
        // What the system would be asked for is what Settings makes up.
        let mut known = tb_settings::sample_values();
        let size = GridSize::new(200, 56);
        let terminal = composer(&settings, size, Path::new("sh"), &mut known)(size);
        let canvas = tb_settings::large_canvas(template, &settings);
        if terminal != ansi(&canvas, &theme.colors).into_bytes() {
            differs.push(template.name.as_str());
        }
    }
    assert!(differs.is_empty(), "{differs:?}");
}

/// How many pieces of `template` a view of `columns` by `rows` leaves out.
fn left_out(template: &Template, columns: u16, rows: u16) -> usize {
    let values = tb_settings::sample_values();
    let commands = CommandValues::new();
    let screen = Screen {
        template,
        columns,
        rows,
        cell_width: 8.4,
        theme_art: &builtin::default_theme().art,
        own_art: &[],
        values: &values,
        time_ms: 0,
    };
    in_view(&screen, &values, &commands, &commands, 24).left_out
}

/// BH-start-55. Bug: in a large window with few rows a built-in template loses its picture or its
/// boxes, although 1.1.0 showed its wide size there with more in it.
#[test]
fn a_low_large_window_leaves_out_no_more_than_the_wide_size() {
    let mut more = Vec::new();
    for template in builtin::templates().iter().filter(|t| t.large.is_some()) {
        let mut wide = template.clone();
        wide.large = None;
        for columns in [160, 170, 182, 190, 200, 212, 223] {
            for rows in 36..=56 {
                let (now, before) = (
                    left_out(template, columns, rows),
                    left_out(&wide, columns, rows),
                );
                if now > before {
                    more.push((template.name.as_str(), columns, rows, now, before));
                }
            }
        }
    }
    assert!(
        more.is_empty(),
        "{}: {:?}",
        more.len(),
        &more[..more.len().min(8)]
    );
}

/// BH-set-04, BH-start-55. Bug: where the terminal shows the wide size in the place of the large
/// one, Settings edits the large one, and nothing done there is seen.
#[test]
fn settings_edits_and_shows_what_the_terminal_shows() {
    let templates = builtin::templates().iter().filter(|t| t.large.is_some());
    for template in templates {
        for (columns, rows) in [(182, 41), (200, 33), (223, 65)] {
            let size = GridSize::new(columns, rows);
            // Read once, so that both draws say the same.
            let mut known = HashMap::new();
            let mut shows = |template: &tb_core::template::Template| {
                let mut mine = template.clone();
                mine.id = tb_core::id::TemplateId::new("mine");
                let mut settings = Settings {
                    template: mine.id.clone(),
                    start_screen: true,
                    ..Settings::default()
                };
                settings.own_templates.push(mine);
                let shared = Arc::<Shared>::default();
                let sh = std::path::Path::new("sh");
                let mut terminal = composer_within(&settings, size, sh, &mut known, &shared);
                let bytes = terminal(Space {
                    size,
                    rows: rows - 1,
                });
                let readings = lock(&shared.laid).clone();
                (settings, bytes, readings)
            };
            let (settings, terminal, readings) = shows(template);
            let mut wide = template.clone();
            wide.large = None;
            let mut ui = tb_settings::SettingsUi::default();
            ui.set_view(Some(size));
            ui.set_readings(Some(readings.clone()));
            let edited = ui.opening_size(&settings);
            let case = format!("{} at {columns}x{rows}", template.name);
            assert_eq!(
                edited == SizeClass::Wide,
                terminal == shows(&wide).1,
                "{case}"
            );
            let theme = settings.find_theme(&settings.theme).unwrap();
            let screen = Screen {
                template: settings.find_template(&settings.template).unwrap(),
                columns,
                rows,
                cell_width: f32::from(settings.font_size) * CELL_ADVANCE,
                theme_art: &theme.art,
                own_art: &[],
                values: &readings.0,
                time_ms: 0,
            };
            let as_in = as_in_view(&screen, &readings.1, settings.narrowest_box);
            assert_eq!(ansi(&as_in, &theme.colors).into_bytes(), terminal, "{case}");
        }
    }
}
