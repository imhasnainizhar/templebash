//! The built-in templates that are arranged by hand for the large size (BH-start-54).

use std::collections::HashMap;

use tb_core::builtin;
use tb_core::id::ArtId;
use tb_core::start::{Canvas, Cell, CommandValues, Screen, compose, compose_counted};
use tb_core::template::{Field, LARGE_COLUMNS, LARGE_ROWS, LineValue, Piece, PieceKind, Template};

/// The prompt keeps six of the rows.
const MOST_ROWS: usize = LARGE_ROWS as usize - 6;

/// Values as long as real ones, so that a box that is too narrow for them wraps and gets taller.
fn values(template: &Template) -> HashMap<Field, String> {
    let large = template.large.iter().flat_map(|own| &own.pieces);
    let lines = large.filter_map(|p| match &p.kind {
        PieceKind::Text(text) => Some(&text.lines),
        PieceKind::Art { .. } => None,
    });
    let fields = lines.flatten().filter_map(|line| match line.value {
        LineValue::Field(field) => Some(field),
        _ => None,
    });
    fields
        .map(|field| {
            let value = match field {
                Field::Date => "Wednesday 30 September 2026 · 18:05",
                Field::Os => "Ubuntu 24.04.5 LTS x86_64",
                _ => "7.2 / 31.2 GiB (23%)",
            };
            (field, value.to_owned())
        })
        .collect()
}

fn composed(template: &Template, theme_art: &ArtId) -> Canvas {
    compose(&Screen {
        template,
        columns: LARGE_COLUMNS,
        rows: LARGE_ROWS,
        cell_width: 8.4,
        theme_art,
        own_art: &[],
        values: &values(template),
        time_ms: 0,
    })
}

/// `template` with only `piece` in its large size.
fn alone(template: &Template, piece: &Piece) -> Template {
    let mut one = template.clone();
    if let Some(large) = &mut one.large {
        large.pieces = vec![piece.clone()];
    }
    one
}

/// Left, top, right and bottom of the room `piece` takes, as drawn alone on `canvas`.
fn room(piece: &Piece, canvas: &Canvas) -> [usize; 4] {
    let (left, top) = (usize::from(piece.x), usize::from(piece.y));
    let bottom = match piece.kind {
        PieceKind::Art { .. } => top + usize::from(piece.height),
        PieceKind::Text(_) => canvas.rows().len(),
    };
    [left, top, left + usize::from(piece.width), bottom]
}

fn drawn(canvas: &Canvas) -> impl Iterator<Item = (usize, usize, &Cell)> {
    let rows = canvas.rows().iter().enumerate();
    rows.flat_map(|(row, cells)| {
        let cells = cells.iter().enumerate();
        cells
            .filter(|(_, cell)| cell.ch != ' ')
            .map(move |(col, cell)| (col, row, cell))
    })
}

/// BH-start-54. Bug: at 200 by 56 a piece of a large size is left out, cut, overlaps another or is
/// moved out of its way, or the screen leaves the prompt fewer than six rows.
#[test]
fn every_large_built_in_template_is_shown_whole() {
    let theme = &builtin::themes()[0];
    let large = builtin::templates().iter().filter(|t| t.large.is_some());
    let mut checked = Vec::new();
    for template in large {
        let name = &template.name;
        let whole = composed(template, &theme.art);
        assert!(whole.rows().len() <= MOST_ROWS, "{name}: too tall");
        let mut rooms: Vec<(&str, [usize; 4])> = Vec::new();
        let mut cells = 0;
        for piece in &template.large.as_ref().unwrap().pieces {
            let id = piece.id.as_str();
            let canvas = composed(&alone(template, piece), &theme.art);
            let [left, top, right, bottom] = room(piece, &canvas);
            assert!(right <= usize::from(LARGE_COLUMNS), "{name} {id}: too wide");
            assert!(drawn(&canvas).next().is_some(), "{name} {id}: left out");
            for (col, row, cell) in drawn(&canvas) {
                assert!(
                    (left..right).contains(&col) && (top..bottom).contains(&row),
                    "{name} {id}: drawn outside its room at {col},{row}"
                );
                assert_eq!(
                    whole.rows().get(row).map(|cells| &cells[col]),
                    Some(cell),
                    "{name} {id}: not where it was put, at {col},{row}"
                );
                cells += 1;
            }
            for (other, [l, t, r, b]) in &rooms {
                let apart = right <= *l || *r <= left || bottom <= *t || *b <= top;
                assert!(apart, "{name}: {id} overlaps {other}");
            }
            rooms.push((id, [left, top, right, bottom]));
        }
        assert_eq!(drawn(&whole).count(), cells, "{name}");
        checked.push(template.id.as_str());
    }
    for id in [
        "panorama",
        "control-room",
        "gallery",
        "gallery-launch-night",
        "gallery-triptych",
        "gallery-night-shift",
        "moon-valley",
        "big-temple",
        "big-wordmark",
        "dashboard",
        "magazine",
    ] {
        assert!(checked.contains(&id), "{id} has no large size");
    }
}

/// BH-start-55. Bug: in a large window of 41 rows the lettering of Gallery night shift is cut to
/// its middle rows.
#[test]
fn lettering_gets_smaller_whole_in_a_low_window() {
    let template = builtin::templates()
        .iter()
        .find(|t| t.id.as_str() == "gallery-night-shift")
        .unwrap();
    let at = |rows| {
        let values = values(template);
        let screen = Screen {
            template,
            columns: 182,
            rows,
            cell_width: 8.4,
            theme_art: &builtin::default_theme().art,
            own_art: &[],
            values: &values,
            time_ms: 0,
        };
        let none = CommandValues::new();
        let (canvas, shown) = compose_counted(&screen, &values, &none, &none, 24);
        let row = |cells: &Vec<Cell>| cells.iter().map(|c| c.ch).collect::<String>();
        let lines: Vec<String> = canvas.rows().iter().map(row).collect();
        (lines, shown)
    };
    let (low, shown) = at(41);
    assert_eq!(shown, template.large.as_ref().unwrap().pieces.len());
    assert!(low[0].starts_with("╔╗"), "the top of NIGHT: {}", low[0]);
    let foot = low.iter().any(|line| line.starts_with("╚═════╝"));
    assert!(foot, "the foot of SHIFT");
    // The frames beside it are cropped as before, and keep their width.
    let frames = |lines: &[String]| {
        lines[0]
            .chars()
            .skip_while(|c| *c != '┌')
            .collect::<String>()
    };
    assert_eq!(frames(&low), frames(&at(56).0));
}
