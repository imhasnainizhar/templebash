//! A picture given a size of its own.

use std::collections::HashMap;

use tb_core::art::{self, TextArt};
use tb_core::builtin;
use tb_core::id::ArtId;
use tb_core::start::{self, Screen};
use tb_core::template::{ArtSize, ArtSource, Crop, PieceKind, Template};

fn piece(id: &str) -> &'static TextArt {
    art::library().iter().find(|a| a.id.as_str() == id).unwrap()
}

/// A template with nothing but the picture `id`, cut by `crop` and drawn at `size`.
fn only(id: &ArtId, crop: Crop, size: Option<ArtSize>) -> Template {
    let mut template = builtin::templates()[0].clone();
    template
        .pieces
        .retain(|p| matches!(p.kind, PieceKind::Art { .. }));
    let shown = &mut template.pieces[0];
    if let PieceKind::Art {
        source,
        crop: cut,
        size: at,
        ..
    } = &mut shown.kind
    {
        (*source, *cut, *at) = (ArtSource::Piece(id.clone()), crop, size);
    }
    (template.medium, template.small) = (None, None);
    template.large = None;
    template.layout.stack_when_small = false;
    template
}

fn drawn(template: &Template, own_art: &[TextArt], columns: u16, rows: u16) -> Vec<String> {
    let canvas = start::compose(&Screen {
        template,
        columns,
        rows,
        cell_width: 8.4,
        theme_art: &ArtId::new("midnight-moon"),
        own_art,
        values: &HashMap::new(),
        time_ms: 0,
    });
    let row = |row: &Vec<start::Cell>| row.iter().map(|c| c.ch).collect::<String>();
    canvas.rows().iter().map(row).collect()
}

/// A drawing of the user's own.
fn own(lines: &[&str]) -> TextArt {
    let mut art = piece("midnight-moon").clone();
    art.id = ArtId::new("own-test");
    art.name = "test".into();
    art.fallback = None;
    art.columns = lines[0].chars().count() as u16;
    art.rows = lines.len() as u16;
    art.lines = lines.iter().map(|l| (*l).to_owned()).collect();
    let roles = |l: &&str| {
        l.chars()
            .map(|c| if c == ' ' { '.' } else { 't' })
            .collect()
    };
    art.roles = lines.iter().map(roles).collect();
    art
}

fn size(columns: u16, rows: u16) -> Option<ArtSize> {
    Some(ArtSize { columns, rows })
}

/// Bug: giving a picture the size it already has draws it differently, or a size changes the
/// picture itself at its own size.
#[test]
fn a_picture_at_its_own_size_is_the_picture() {
    for art in art::library() {
        let at = ArtSize {
            columns: art.columns,
            rows: art.rows,
        };
        assert_eq!(&art::resized(art, at), art, "{}", art.name);
        let plain = only(&art.id, Crop::default(), None);
        let sized = only(&art.id, Crop::default(), Some(at));
        assert_eq!(
            drawn(&sized, &[], 200, 200),
            drawn(&plain, &[], 200, 200),
            "{}",
            art.name
        );
    }
}

/// Bug: a settings file of an earlier version is written back changed, or 1.0.0-beta.1 reads a
/// sized picture and saves it without its size.
#[test]
fn only_a_sized_picture_changes_what_is_written() {
    let id = ArtId::new("midnight-moon");
    let plain = serde_json::to_value(only(&id, Crop::default(), None)).unwrap();
    assert!(!plain.to_string().contains("\"size\""));
    assert_eq!(plain["layout"]["mode"], "anchored");

    let sized = only(&id, Crop::default(), size(50, 18));
    let file = serde_json::to_value(&sized).unwrap();
    assert_eq!(file["layout"]["mode"], "sized");
    assert_eq!(serde_json::from_value::<Template>(file).unwrap(), sized);
}

/// Bug: after a resize the crop counts in the old cells and shows another part.
#[test]
fn a_crop_shows_the_same_part_after_a_resize() {
    let art = own(&[
        "########@@@@@@@@",
        "########@@@@@@@@",
        "########@@@@@@@@",
        "%%%%%%%%********",
        "%%%%%%%%********",
        "%%%%%%%%********",
    ]);
    let quarter = Crop {
        left: 8,
        bottom: 3,
        ..Crop::default()
    };
    let larger = size(32, 12);
    let crop = quarter.scaled(art.cells(), larger.unwrap().cells());
    let template = only(&art.id, crop, larger);
    let screen = drawn(&template, std::slice::from_ref(&art), 112, 40);
    let shown: Vec<&str> = screen.iter().map(|r| r.trim_end()).collect();
    assert_eq!(shown, vec!["@".repeat(16); 6]);
}

/// The arms of the box characters that the picture below uses: up, right, down, left.
fn arms(c: char) -> [bool; 4] {
    let of = |s: &str| ["U", "R", "D", "L"].map(|a| s.contains(a));
    of(match c {
        '─' => "RL",
        '│' => "UD",
        '┌' => "RD",
        '┐' => "DL",
        '└' => "UR",
        '┘' => "UL",
        '├' => "URD",
        '┤' => "UDL",
        '┬' => "RDL",
        '┴' => "URL",
        '┼' => "URDL",
        _ => "",
    })
}

/// Bug: a box comes apart, or grows loose ends, at some size.
#[test]
fn the_lines_of_a_box_stay_joined_at_every_size() {
    let art = own(&[
        "┌──────┬─────┐  ",
        "│      │     │  ",
        "│      ├─────┼─┐",
        "│      │     │ │",
        "├──────┴─────┘ │",
        "│              │",
        "└──────────────┘",
    ]);
    for columns in 8..=48 {
        for rows in 3..=21 {
            let resized = art::resized(&art, ArtSize { columns, rows });
            let grid: Vec<Vec<char>> = resized.lines.iter().map(|l| l.chars().collect()).collect();
            let arm = |x: i32, y: i32, side: usize| {
                let row = usize::try_from(y).ok().and_then(|y| grid.get(y));
                let cell = usize::try_from(x).ok().and_then(|x| row?.get(x));
                cell.is_some_and(|&c| arms(c)[side])
            };
            for y in 0..i32::from(rows) {
                for x in 0..i32::from(columns) {
                    for (side, dx, dy) in [(0, 0, -1), (1, 1, 0), (2, 0, 1), (3, -1, 0)] {
                        if arm(x, y, side) {
                            assert!(
                                arm(x + dx, y + dy, (side + 2) % 4),
                                "{columns}x{rows} at {x},{y}:\n{}",
                                resized.lines.join("\n")
                            );
                        }
                    }
                }
            }
        }
    }
}

/// Bug: a picture too wide for the window gives way to another drawing, or is cut.
#[test]
fn a_size_that_does_not_fit_shrinks_in_proportion() {
    let art = piece("midnight-moon-mountains-large");
    let template = only(&art.id, Crop::default(), size(100, 30));
    let screen = drawn(&template, &[], 50, 60);
    assert_eq!(screen.len(), 15);
    let low = drawn(&template, &[], 112, 14);
    assert_eq!(low.len(), 12);
    assert!(low.iter().all(|r| r.chars().skip(40).all(|c| c == ' ')));
}
