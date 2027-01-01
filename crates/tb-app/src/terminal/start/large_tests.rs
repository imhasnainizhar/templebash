//! The large size in a terminal view: the same cells as the canvas of Settings at 200 by 56
//! (BH-set-15), and what a view with fewer rows keeps (BH-start-55).

use std::path::Path;

use tb_core::builtin;
use tb_core::geom::GridSize;
use tb_core::settings::Settings;
use tb_core::start::{CommandValues, Screen};
use tb_core::template::Template;

use super::{ansi, composer, in_view};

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
        // As the composer of a view of these rows counts them.
        rows: rows + 1,
        cell_width: 8.4,
        theme_art: &builtin::default_theme().art,
        own_art: &[],
        values: &values,
        time_ms: 0,
    };
    in_view(&screen, &values, &commands, &commands, 24).1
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
