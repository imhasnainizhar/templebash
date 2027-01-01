//! The built-in templates at the three sizes' design widths.

use std::collections::HashMap;

use tb_core::art;
use tb_core::builtin;
use tb_core::geom::{CellPos, GridSize};
use tb_core::id::{ArtId, TemplateId};
use tb_core::layout;
use tb_core::start::{Screen, compose};
use tb_core::template::{
    Anchor, DESIGN_COLUMNS, Field, LayoutMode, LineValue, Piece, PieceKind, SizeClass, Template,
};

/// BH-start-17. Bugs: a hand-made size is too tight, so that the arranging pushes a box out of its
/// place, a value wraps, or a piece is wider than the window.
#[test]
fn every_own_size_stands_as_it_was_placed_at_its_design_width() {
    let values: HashMap<Field, String> = [
        (Field::App, "0.6.0"),
        (Field::Os, "Arch Linux x86_64"),
        (Field::Shell, "bash 5.2.26"),
        (Field::TerminalSize, "112×35"),
    ]
    .map(|(field, value)| (field, value.to_owned()))
    .into();
    for template in builtin::templates() {
        for size in [SizeClass::Medium, SizeClass::Small] {
            let own = template.at(size);
            let at = format!("{} {size:?}", template.name);
            assert!(!own.automatic, "{at}");
            let columns = own.design_columns;
            let placed = layout::arrange(template, columns);
            for piece in own.pieces {
                let found = placed.iter().find(|p| p.piece == piece.id).unwrap();
                let rect = found.rect;
                assert!(rect.origin.col + rect.size.cols <= columns, "{at} {rect:?}");
                let text = matches!(piece.kind, PieceKind::Text(_));
                if text && own.layout.mode != LayoutMode::Stacked {
                    assert_eq!(rect.origin, CellPos::new(piece.x, piece.y), "{at}");
                }
            }
            // A value that wraps makes the screen taller than the same with no values to wrap.
            let rows = |values| {
                let screen = Screen {
                    template,
                    columns,
                    rows: 200,
                    cell_width: 8.4,
                    theme_art: &builtin::default_theme().art,
                    own_art: &[],
                    values,
                    time_ms: 0,
                };
                compose(&screen).rows().len()
            };
            let short = values.keys().map(|&f| (f, "x".to_owned())).collect();
            assert_eq!(rows(&values), rows(&short), "{at}");
        }
    }
}

/// The rows `piece` takes when `width` columns are offered to it.
fn rows_of(template: &Template, piece: &Piece, width: u16, values: &HashMap<Field, String>) -> u16 {
    if matches!(piece.kind, PieceKind::Art { .. }) {
        return piece.height;
    }
    let mut alone = template.clone();
    alone.layout.anchor = Anchor::Left;
    alone.pieces = vec![Piece {
        x: 0,
        y: 0,
        width,
        ..piece.clone()
    }];
    let screen = Screen {
        template: &alone,
        columns: DESIGN_COLUMNS,
        rows: 200,
        cell_width: 8.4,
        theme_art: &builtin::default_theme().art,
        own_art: &[],
        values,
        time_ms: 0,
    };
    compose(&screen).rows().len() as u16
}

/// Long values, as a machine says them.
fn long_values() -> HashMap<Field, String> {
    [
        (Field::Greeting, "Good afternoon, administrator"),
        (Field::User, "administrator"),
        (Field::Host, "thinkpad-x1-carbon-gen11"),
        (Field::Os, "Debian GNU/Linux 12 (bookworm) x86_64"),
        (Field::Kernel, "6.8.0-45-generic"),
        (Field::Shell, "bash 5.2.26(1)-release"),
        (
            Field::Cpu,
            "AMD Ryzen 7 7840U w/ Radeon 780M Graphics, 16 cores",
        ),
        (
            Field::Gpu,
            "Advanced Micro Devices, Inc. [AMD/ATI] Phoenix1",
        ),
        (Field::Memory, "123.4 / 251.7 GiB (49%)"),
        (Field::Disk, "1234 / 1863 GiB (66%)"),
        (Field::Uptime, "123 days, 23 hours, 59 minutes"),
        (Field::Load, "12.34 10.56 9.87"),
        (Field::Processes, "1234"),
        (Field::TerminalSize, "112×36"),
        (Field::ThemeName, "Midnight"),
        (Field::Date, "Wednesday 30 September 2026 · 14:05"),
        (Field::Tip, "Type / for commands"),
    ]
    .map(|(field, value)| (field, value.to_owned()))
    .into()
}

/// BH-start-05. Bugs: in a window of 100 to 111 columns the places close up, so that a piece runs
/// into its neighbour and is pushed under it, or a line of fixed text, such as a command, goes on to a second row.
#[test]
fn every_template_keeps_its_arrangement_at_every_wide_width() {
    let values = long_values();
    let short = values.keys().map(|&f| (f, "x".to_owned())).collect();
    let mut faults = Vec::new();
    assert_eq!(builtin::templates().len(), 28);
    for template in builtin::templates() {
        let id = template.id.as_str();
        for columns in 100..=DESIGN_COLUMNS {
            let placed = layout::place(template, columns, 8.4, |piece, width| {
                let cols = match piece.kind {
                    PieceKind::Art { .. } => width.min(piece.width),
                    PieceKind::Text(_) => width,
                };
                let rows = rows_of(template, piece, width, &values);
                // A heading, a sentence or a list of commands is as tall here as with all the room there is.
                if let PieceKind::Text(text) = &piece.kind
                    && text
                        .lines
                        .iter()
                        .all(|l| matches!(l.value, LineValue::Text(_)))
                    && rows > rows_of(template, piece, DESIGN_COLUMNS, &values)
                {
                    faults.push(format!("{id} {columns}: {:?} wraps", piece.id));
                }
                Some(GridSize::new(cols, rows))
            });
            for piece in &template.pieces {
                let Some(under) = placed.iter().find(|p| p.piece == piece.id) else {
                    faults.push(format!("{id} {columns}: {:?} is left out", piece.id));
                    continue;
                };
                // A long value may move a box down, but only under what it is written under.
                for over in &placed {
                    let (a, b) = (over.rect, under.rect);
                    let shares_columns = a.origin.col < b.origin.col + b.size.cols
                        && b.origin.col < a.origin.col + a.size.cols;
                    if !shares_columns || a.origin.row + a.size.rows > b.origin.row {
                        continue;
                    }
                    let other = template.pieces.iter().find(|p| p.id == over.piece);
                    let other = other.expect("a placed piece is one of the template's");
                    if other.y + rows_of(template, other, other.width, &short) > piece.y {
                        faults.push(format!(
                            "{id} {columns}: {:?} is under {:?}",
                            piece.id, other.id
                        ));
                    }
                }
            }
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// The boat's hull at any size of the drawing: `\`, a few of `_`, `|` and spaces, then `/`. In the
/// small size a frame can show only the mast between its sides.
fn has_hull(row: &str) -> bool {
    row.split('\\').skip(1).any(|after| {
        let deck: String = after.chars().take_while(|c| "_| ".contains(*c)).collect();
        deck.len() < 15 && deck.contains(['_', '|']) && after[deck.len()..].starts_with('/')
    })
}

/// BH-start-05. Bugs: the crop under the picture cuts the boat's hull off in the frames where it
/// dips, or a box beside the picture pushes the sea away from under the boat and the lighthouse.
#[test]
fn the_boat_of_lighthouse_watch_is_whole_on_one_sea_in_every_frame() {
    let id = TemplateId::new("lighthouse-watch");
    let template = builtin::templates().iter().find(|t| t.id == id);
    let template = template.expect("a built-in");
    let values = long_values();
    let sea = ArtId::new("lighthouse");
    let art = art::library()
        .iter()
        .find(|a| a.id == sea)
        .expect("a library piece");
    let frames = art.frames.len() as u64 + 1;
    let mut faults = Vec::new();
    for columns in [44, 80, 100, 112] {
        for frame in 0..frames {
            let screen = Screen {
                template,
                columns,
                rows: 200,
                cell_width: 8.4,
                theme_art: &builtin::default_theme().art,
                own_art: &[],
                values: &values,
                time_ms: frame * u64::from(art.frame_ms),
            };
            let rows: Vec<String> = compose(&screen)
                .rows()
                .iter()
                .map(|row| row.iter().map(|c| c.ch).collect())
                .collect();
            if !rows.iter().any(|row| has_hull(row)) {
                faults.push(format!("{columns} frame {frame}: no hull"));
            }
            let sea: Vec<usize> = (0..rows.len()).filter(|&i| rows[i].contains('~')).collect();
            // Where the picture is drawn larger than it is stored, rows of waves stand apart.
            if sea.windows(2).any(|pair| pair[1] > pair[0] + 3) {
                faults.push(format!("{columns} frame {frame}: the sea on rows {sea:?}"));
            }
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}
