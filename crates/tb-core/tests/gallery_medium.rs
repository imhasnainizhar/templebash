//! The Galleries in a medium window that is narrower than the 76 columns they were placed in
//! (BH-start-05, BH-start-26).

use std::collections::HashMap;

use tb_core::builtin;
use tb_core::start::{Screen, compose};
use tb_core::template::Field;

/// The rows of the start screen of `id` in a tall window.
fn drawn(id: &str, columns: u16) -> Vec<String> {
    let values: HashMap<Field, String> = [
        (Field::Date, "Wednesday 30 September"),
        (Field::Os, "Arch Linux x86_64"),
        (Field::Shell, "bash 5.2"),
        (Field::Memory, "7.2 / 31.2 GiB"),
        (Field::Disk, "214 / 931 GiB"),
        (Field::Uptime, "12 days"),
    ]
    .map(|(field, value)| (field, value.to_owned()))
    .into();
    let templates = builtin::templates();
    let canvas = compose(&Screen {
        template: templates.iter().find(|t| t.id.as_str() == id).expect(id),
        columns,
        rows: 200,
        cell_width: 8.4,
        theme_art: &builtin::default_theme().art,
        own_art: &[],
        values: &values,
        time_ms: 0,
    });
    let rows = canvas.rows().iter();
    rows.map(|row| row.iter().map(|c| c.ch).collect()).collect()
}

/// The titles of `titles` stand on one row, in this order.
fn side_by_side(rows: &[String], titles: &[&str]) -> bool {
    rows.iter().any(|row| {
        let at: Vec<usize> = titles.iter().filter_map(|t| row.find(t)).collect();
        at.len() == titles.len() && at.is_sorted()
    })
}

/// The columns of the frame with `title` in its top border.
fn frame_width(rows: &[String], title: &str) -> usize {
    let row = rows.iter().find(|r| r.contains(title)).expect(title);
    let from = &row[..row.find(title).expect(title)];
    let from = &row[from.rfind('┌').expect("its left corner")..];
    from.chars().take_while(|&c| c != '┐').count() + 1
}

// Bugs: under the lake that fell back to its small drawing, 7 empty rows; a picture that no longer
// fits beside its neighbour drops below it.
#[test]
fn a_narrow_medium_window_keeps_each_gallery_together() {
    for columns in 60..100 {
        let strip = drawn("gallery", columns);
        let night = drawn("gallery-launch-night", columns);
        let three = drawn("gallery-triptych", columns);

        let pair = ["02  Night train", "03  Mars windmill"];
        assert!(side_by_side(&strip, &pair), "{columns}: {strip:#?}");
        let pair = ["Lift off", "Temple lake"];
        assert!(side_by_side(&night, &pair), "{columns}: {night:#?}");
        let all = ["I.  Lift", "II.  Falling", "III.  Red"];
        assert!(side_by_side(&three, &all), "{columns}: {three:#?}");

        // At 76 and more the pictures keep their size, at the left.
        let most = usize::from(columns.min(76)) * 3 / 4;
        let wide = frame_width(&strip, "01  Temple lake");
        assert!(wide > most, "{columns}: the lake is {wide} wide");
        for rows in [&strip, &night, &three] {
            let empty = |three: &[String]| three.iter().all(|row| row.trim().is_empty());
            assert!(!rows.windows(3).any(empty), "{columns}: {rows:#?}");
        }
    }
}
