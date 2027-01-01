//! The canvas of the large size and the terminal compose the same cells at 200 by 56 (BH-set-15).

use std::path::Path;

use tb_core::builtin;
use tb_core::geom::GridSize;
use tb_core::settings::Settings;

use super::{ansi, composer};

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
