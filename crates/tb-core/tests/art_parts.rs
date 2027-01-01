//! The part of a picture that a crop leaves, and pictures that move.

use std::collections::HashMap;

use tb_core::art::{self, TextArt};
use tb_core::builtin;
use tb_core::geom::GridSize;
use tb_core::id::ArtId;
use tb_core::start::{self, Screen};
use tb_core::template::{ArtSource, Crop, PieceKind, Template};

fn piece(id: &str) -> &'static TextArt {
    art::library().iter().find(|a| a.id.as_str() == id).unwrap()
}

/// A template with nothing but the picture `id`.
fn only(id: &str, crop: Crop) -> Template {
    let mut template = builtin::templates()[0].clone();
    template
        .pieces
        .retain(|p| matches!(p.kind, PieceKind::Art { .. }));
    if let PieceKind::Art {
        source, crop: cut, ..
    } = &mut template.pieces[0].kind
    {
        (*source, *cut) = (ArtSource::Piece(ArtId::new(id)), crop);
    }
    (template.medium, template.small) = (None, None);
    template.large = None;
    template.layout.stack_when_small = false;
    template
}

/// The rows of the start screen without the blanks at their ends.
fn drawn(template: &Template, columns: u16, time_ms: u64) -> Vec<String> {
    let canvas = start::compose(&Screen {
        template,
        columns,
        rows: 60,
        cell_width: 8.4,
        theme_art: &ArtId::new("midnight-moon"),
        own_art: &[],
        values: &HashMap::new(),
        time_ms,
    });
    let row = |row: &Vec<start::Cell>| row.iter().map(|c| c.ch).collect::<String>();
    let rows = canvas.rows().iter().map(row);
    rows.map(|row| row.trim_end().to_owned()).collect()
}

/// The part of `art` from `(left, top)`, `columns` by `rows`.
fn part(art: &TextArt, (left, top): (usize, usize), columns: usize, rows: usize) -> Vec<String> {
    let lines = art.lines.iter().skip(top).take(rows);
    let cut = |line: &String| line.chars().skip(left).take(columns).collect::<String>();
    lines.map(|l| cut(l).trim_end().to_owned()).collect()
}

/// BR-start-20. Bugs: a side is cut by another side's number; the rows under a cropped picture stay
/// blank; the smaller version in a narrow window shows another part, or all of it.
#[test]
fn a_crop_shows_the_same_part_at_every_size() {
    let large = piece("midnight-moon-mountains-large");
    assert_eq!((large.columns, large.rows), (72, 22));
    let crop = Crop {
        left: 8,
        top: 2,
        right: 4,
        bottom: 6,
    };
    let template = only(large.id.as_str(), crop);
    let screen = drawn(&template, 112, 0);
    let screen: Vec<_> = screen.into_iter().take_while(|r| !r.is_empty()).collect();
    assert_eq!(screen, part(large, (8, 2), 60, 14)[..screen.len()]);
    assert!(screen.len() >= 12);
    // Cropped, it is 60 columns wide and does not have to give way at 60.
    assert_eq!(drawn(&template, 60, 0)[..screen.len()], screen);

    let large = piece("aquarium");
    let small = piece(large.fallback.as_ref().unwrap().as_str());
    let half = Crop {
        left: large.columns / 2,
        ..Crop::default()
    };
    let narrow = drawn(&only("aquarium", half), small.columns / 2, 0);
    let half = usize::from(small.columns / 2);
    let expected = part(small, (half, 0), half, usize::from(small.rows));
    assert_eq!(narrow[..expected.len()], expected);
}

/// Bug: a crop in the settings file that is larger than the picture, after a hand edit or a changed
/// picture, stops the program.
#[test]
fn a_crop_larger_than_the_picture_leaves_a_cell() {
    let all = Crop {
        left: u16::MAX,
        top: u16::MAX,
        right: u16::MAX,
        bottom: u16::MAX,
    };
    for id in ["midnight-moon", "midnight-moon-mountains-large"] {
        for columns in [10, 60, 112] {
            drawn(&only(id, all), columns, 0);
        }
    }
    assert_eq!(all.of(piece("midnight-moon").cells()), GridSize::new(1, 1));
}

/// Bug: a cropped template loses its crop in the file, or 0.6.0 reads it and saves it without.
#[test]
fn a_crop_is_kept_in_the_file() {
    let crop = Crop {
        left: 3,
        ..Crop::default()
    };
    let template = only("midnight-moon", crop);
    let file = serde_json::to_value(&template).unwrap();
    assert_eq!(file["layout"]["mode"], "anchored");
    assert_eq!(serde_json::from_value::<Template>(file).unwrap(), template);
}

/// BR-start-21. Bugs: the frames do not follow each other in time or do not start again; a still
/// picture is redrawn again and again.
#[test]
fn moving_art_shows_one_frame_after_the_other() {
    let moving: Vec<_> = art::library().iter().filter(|a| a.moves()).collect();
    assert!(moving.len() >= 3, "three pieces that move");
    for art in moving {
        let crop = Crop::default();
        let template = only(art.id.as_str(), crop);
        let theme = ArtId::new("midnight-moon");
        assert_eq!(start::pace(&template, &theme, &[]), Some(art.frame_ms));
        let frame = u64::from(art.frame_ms);
        let at = |ms| drawn(&template, 112, ms);
        let first = at(0);
        let count = art.frames.len() as u64 + 1;
        // A piece may hold a frame, so the second need not differ.
        assert!((1..count).any(|i| at(i * frame) != first), "{}", art.name);
        assert_eq!(at(frame - 1), first);
        assert_eq!(at(frame * count), first);
    }
    let still = only("midnight-moon", Crop::default());
    assert_eq!(start::pace(&still, &ArtId::new("midnight-moon"), &[]), None);
}
