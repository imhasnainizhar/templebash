//! A window wider than its size is designed for: pictures take the free width, text boxes stay
//! (BH-start-48 to BH-start-50).

use std::collections::HashMap;

use tb_core::builtin;
use tb_core::geom::CellRect;
use tb_core::id::{ArtId, PieceId, TemplateId};
use tb_core::layout;
use tb_core::start::{Canvas, Screen, compose};
use tb_core::template::{
    Anchor, ArtColor, ArtSource, BoxLine, Charset, Crop, Field, Layout, LayoutMode, LineValue,
    Piece, PieceKind, Template, TextBox, WideArt,
};

const ROWS: u16 = 55;

fn art(id: &str, of: &str, at: (u16, u16), widest: Option<u16>) -> Piece {
    let source = ArtId::new(of);
    let drawn = tb_core::art::find(&source).unwrap();
    Piece {
        id: PieceId::new(id),
        visible: true,
        x: at.0,
        y: at.1,
        width: drawn.columns,
        height: drawn.rows,
        kind: PieceKind::Art {
            source: ArtSource::Piece(source),
            charset: Charset::Ascii,
            color: ArtColor::Theme,
            crop: Crop::default(),
            size: None,
            frame: None,
            widest,
        },
    }
}

/// A box whose only text is `word`.
fn text(word: &str, at: (u16, u16)) -> Piece {
    Piece {
        id: PieceId::new(word),
        visible: true,
        x: at.0,
        y: at.1,
        width: 34,
        height: 0,
        kind: PieceKind::Text(TextBox {
            lines: vec![BoxLine {
                label: String::new(),
                value: LineValue::Text(word.to_owned()),
            }],
            ..TextBox::default()
        }),
    }
}

fn template(layout: Layout, pieces: Vec<Piece>) -> Template {
    Template::new(TemplateId::new("mine"), "Mine", layout, pieces)
}

fn composed(template: &Template, columns: u16) -> Canvas {
    compose(&Screen {
        template,
        columns,
        rows: ROWS,
        cell_width: 8.4,
        theme_art: &ArtId::new("midnight-moon"),
        own_art: &[],
        values: &HashMap::<Field, String>::new(),
        time_ms: 0,
    })
}

fn lines(template: &Template, columns: u16) -> Vec<String> {
    let canvas = composed(template, columns);
    let row = |cells: &[tb_core::start::Cell]| cells.iter().map(|c| c.ch).collect();
    canvas.rows().iter().map(|cells| row(cells)).collect()
}

/// The column and the row of `word`.
fn find(lines: &[String], word: &str) -> (usize, usize) {
    let at = |line: &String| line.find(word).map(|byte| line[..byte].chars().count());
    let mut rows = lines.iter().enumerate();
    rows.find_map(|(row, line)| Some((at(line)?, row))).unwrap()
}

/// The first and the last column with a drawn cell, in the rows before `end`.
fn inked(lines: &[String], end: usize) -> (usize, usize) {
    let columns = lines[..end].iter().flat_map(|line| {
        let drawn = line.chars().enumerate();
        drawn
            .filter(|(_, c)| !matches!(c, ' ' | '\0'))
            .map(|(at, _)| at)
    });
    let all: Vec<usize> = columns.collect();
    (*all.iter().min().unwrap(), *all.iter().max().unwrap())
}

fn over_text(layout: Layout) -> Template {
    let pieces = vec![
        art("art", "temple-full", (0, 0), None),
        text("WORD", (0, 31)),
    ];
    template(layout, pieces)
}

/// BH-start-48. Bug: a picture alone in its rows stays at its design width in a maximized window.
#[test]
fn a_picture_reaches_the_edge_and_leaves_rows_for_the_prompt() {
    for columns in [140, 180, 228, 300] {
        let lines = lines(&over_text(Layout::default()), columns);
        let (_, row) = find(&lines, "WORD");
        let (left, right) = inked(&lines, row);
        assert!(left <= 2, "{columns}: {left}");
        assert!(right + 3 >= usize::from(columns), "{columns}: {right}");
        assert!(lines.len() + 6 <= usize::from(ROWS), "{columns}");
    }
}

/// BR-start-19. Bug: text under a picture jumps beside it in a maximized window, or moves apart.
#[test]
fn text_keeps_its_column_and_stays_under_the_picture() {
    for anchor in [Anchor::Left, Anchor::Spread] {
        let layout = Layout {
            anchor,
            ..Layout::default()
        };
        let pieces = vec![
            art("art", "night-train", (38, 0), None),
            text("LEFT", (0, 23)),
            text("NEXT", (40, 23)),
        ];
        let template = template(layout, pieces);
        let own = lines(&template, 112);
        for columns in [113, 150, 200, 300] {
            let wide = lines(&template, columns);
            for word in ["LEFT", "NEXT"] {
                let (col, row) = find(&wide, word);
                assert_eq!(col, find(&own, word).0, "{anchor:?} {columns} {word}");
                assert!(row >= 23, "{anchor:?} {columns} {word}: {row}");
            }
        }
    }
}

/// BH-start-48. Bug: a picture grows over the text at its right.
#[test]
fn a_picture_stops_at_its_neighbour() {
    let pieces = vec![
        art("art", "night-train", (0, 0), None),
        text("WORD", (76, 2)),
    ];
    let template = template(Layout::default(), pieces);
    assert_eq!(lines(&template, 228), {
        let own = lines(&template, 112);
        let pad = " ".repeat(228 - 112);
        own.iter().map(|l| format!("{l}{pad}")).collect::<Vec<_>>()
    });
}

/// Bug: a box in another column slides down, away from the one above it, when the picture beside
/// them gets taller.
#[test]
fn a_box_in_another_column_keeps_its_row() {
    let picture = art("picture", "rainy-city", (38, 0), None);
    let under = picture.height + 1;
    let pieces = vec![
        picture,
        text("aside", (0, under + 1)),
        text("below", (38, under)),
    ];
    let mine = template(Layout::default(), pieces);
    let (before, after) = (lines(&mine, 112), lines(&mine, 200));
    assert_eq!(find(&after, "aside"), find(&before, "aside"));
    assert!(find(&after, "below") > find(&before, "below"));
}

/// BH-start-49. Bug: a picture that is not to be cropped loses its top or bottom, or the setting of
/// one size changes another.
#[test]
fn a_size_can_keep_its_pictures_whole() {
    let whole = Layout {
        wide_art: WideArt::Whole,
        ..Layout::default()
    };
    let width = |template: &Template, columns| {
        let lines = lines(template, columns);
        let (_, row) = find(&lines, "WORD");
        (inked(&lines, row).1, row)
    };
    let mut template = over_text(whole);
    let (right, row) = width(&template, 228);
    // 104 by 30 cells, in the rows that are free.
    let proportion = right as f32 / row as f32;
    assert!((proportion - 104.0 / 30.0).abs() < 0.25, "{right} {row}");
    assert!(right > 130 && right < 200, "{right}");

    template.layout.wide_art = WideArt::Crop;
    assert!(width(&template, 228).0 > 220);
}

/// BH-start-50. Bug: the planet, a small simple drawing, is blown up to the whole window.
#[test]
fn a_simple_drawing_keeps_its_size_unless_the_user_sets_one() {
    let right = |widest| {
        let pieces = vec![art("art", "midnight-moon", (0, 0), widest)];
        let lines = lines(&template(Layout::default(), pieces), 228);
        inked(&lines, lines.len()).1
    };
    assert!(right(None) < 34);
    assert!((50..60).contains(&right(Some(60))));
}

/// BH-start-50. Bug: a detailed picture passes the width that the user set for it.
#[test]
fn a_picture_grows_no_wider_than_the_user_lets_it() {
    for (widest, most) in [(40, 72), (72, 72), (120, 120)] {
        let pieces = vec![art("art", "night-train", (0, 0), Some(widest))];
        let lines = lines(&template(Layout::default(), pieces), 228);
        let right = inked(&lines, lines.len()).1;
        assert!(right < most && right + 4 > most, "{widest}: {right}");
    }
}

/// BR-start-18. Bug: a maximum width grows its pictures too.
#[test]
fn nothing_grows_with_a_maximum_width() {
    let layout = Layout {
        mode: LayoutMode::MaxWidth,
        max_width_px: 1000,
        ..Layout::default()
    };
    let lines = lines(&over_text(layout), 228);
    assert!(inked(&lines, lines.len()).1 <= 119);
}

/// Bug: one more column makes the picture jump to another size.
#[test]
fn a_picture_grows_step_by_step() {
    let template = over_text(Layout::default());
    let mut last = 104;
    for columns in 112..=160 {
        let lines = lines(&template, columns);
        let (_, row) = find(&lines, "WORD");
        let right = inked(&lines, row).1;
        assert!(right <= last + 6, "{columns}: {last} {right}");
        last = right;
    }
}

/// Bug: the two settings are lost on saving, or are written into files that do not use them.
#[test]
fn the_settings_are_saved_only_when_set() {
    let plain = over_text(Layout::default());
    let file = serde_json::to_string(&plain).unwrap();
    assert!(!file.contains("wide_art") && !file.contains("widest"));
    assert_eq!(serde_json::from_str::<Template>(&file).unwrap(), plain);

    let layout = Layout {
        wide_art: WideArt::Whole,
        ..Layout::default()
    };
    let set = template(layout, vec![art("art", "night-train", (0, 0), Some(90))]);
    let file = serde_json::to_string(&set).unwrap();
    assert_eq!(serde_json::from_str::<Template>(&file).unwrap(), set);
}

/// BR-start-19. Bug: a grown picture of a built-in template covers a box, or pushes the prompt out.
#[test]
fn built_in_templates_grow_without_overlaps() {
    for template in builtin::templates() {
        for columns in [59, 99, 160, 228, 340] {
            let placed = layout::arrange(template, columns);
            // As if the user had set no limit, which is the most that can grow.
            let grown = layout::grow(template, columns, ROWS, 8.4, placed, |_| u16::MAX);
            let places: Vec<CellRect> = grown.iter().map(|p| p.rect).collect();
            for (i, a) in places.iter().enumerate() {
                let right = a.origin.col + a.size.cols;
                assert!(right <= columns, "{} {columns}", template.name);
                for b in &places[i + 1..] {
                    let apart = right <= b.origin.col
                        || b.origin.col + b.size.cols <= a.origin.col
                        || a.origin.row + a.size.rows <= b.origin.row
                        || b.origin.row + b.size.rows <= a.origin.row;
                    assert!(apart, "{} {columns}: {a:?} {b:?}", template.name);
                }
            }
        }
    }
}

/// The places of `ids` in the built-in template `of`, as the start screen draws them.
fn places(of: &str, columns: u16, ids: &[&str]) -> Vec<CellRect> {
    let wanted = TemplateId::new(of);
    let template = builtin::templates().iter().find(|t| t.id == wanted);
    let template = template.unwrap();
    let placed = layout::arrange(template, columns);
    let capped = |piece: &Piece| match &piece.kind {
        PieceKind::Art { widest, .. } => widest.unwrap_or(u16::MAX),
        PieceKind::Text(_) => 0,
    };
    let grown = layout::grow(template, columns, ROWS, 8.4, placed, capped);
    let place = |id: &&str| grown.iter().find(|p| p.piece == PieceId::new(*id));
    ids.iter().map(|id| place(id).unwrap().rect).collect()
}

/// BH-start-51. Bug: only the last frame of a row grows, so that the others stay small beside it, or
/// the first row takes all of the free height.
#[test]
fn pictures_side_by_side_grow_together() {
    let end = |r: &CellRect| r.origin.col + r.size.cols;
    for columns in [140, 180, 228] {
        for (id, rows) in [
            ("gallery-launch-night", vec![["art", "art-2"]]),
            (
                "gallery-night-shift",
                vec![["art-2", "art-3"], ["art-4", "art-5"]],
            ),
            ("magazine", vec![["art-2", "art-3"], ["art-4", "art-5"]]),
        ] {
            let rows: Vec<_> = rows.iter().map(|ids| places(id, columns, ids)).collect();
            for row in &rows {
                let [left, right] = row[..] else { panic!() };
                assert_eq!(left.origin.row, right.origin.row, "{id} {columns}");
                assert_eq!(left.size.rows, right.size.rows, "{id} {columns}");
                assert!(left.size.cols.abs_diff(right.size.cols) <= 1, "{id}");
                assert!(end(&left) < right.origin.col, "{id} {columns}");
                assert_eq!(end(&right), columns, "{id}");
            }
            let tall = |row: &Vec<CellRect>| row[0].size.rows;
            let even = rows.iter().all(|r| tall(r).abs_diff(tall(&rows[0])) <= 2);
            assert!(even, "{id} {columns}: {rows:?}");
        }
    }
}

/// BH-start-51. Bug: a picture moves away from the text that the user put under it.
#[test]
fn a_picture_with_text_under_it_keeps_its_column() {
    let pieces = vec![
        art("left", "night-train-small", (0, 0), None),
        art("right", "temple-lake-small", (40, 0), None),
        text("caption", (40, 13)),
    ];
    let set = template(Layout::default(), pieces);
    let placed = layout::arrange(&set, 200);
    let grown = layout::grow(&set, 200, ROWS, 8.4, placed, |_| u16::MAX);
    let right = grown.iter().find(|p| p.piece == PieceId::new("right"));
    assert_eq!(right.unwrap().rect.origin.col, 40);
}

/// BH-start-52. Bug: the sea of Lighthouse watch ends in the middle of the window.
#[test]
fn the_sea_goes_from_edge_to_edge() {
    for columns in [100, 105, 112, 150, 228, 300] {
        let sea = places("lighthouse-watch", columns, &["art"])[0];
        assert_eq!(sea.origin.col, 0);
        assert!(sea.size.cols >= columns, "{columns}: {sea:?}");
    }
}

/// BH-start-05. Bugs: in a window a little narrower than the design, a frame no longer fits beside
/// the next one and drops under it, or a box of Magazine leaves its column.
#[test]
fn frames_of_one_row_stay_in_it_in_every_wide_window() {
    for columns in 100..=112 {
        for (id, pairs) in [
            ("gallery-launch-night", vec![["Lift off", "Temple lake"]]),
            (
                "gallery-night-shift",
                vec![["Cabin", "Lift off"], ["Lighthouse", "Rain in town"]],
            ),
        ] {
            let wanted = TemplateId::new(id);
            let built_in = builtin::templates().iter().find(|t| t.id == wanted);
            let drawn = lines(built_in.unwrap(), columns);
            for [left, right] in pairs {
                let row = |word| find(&drawn, word).1;
                assert_eq!(row(left), row(right), "{id} {columns}");
            }
        }
        let boxes = places("magazine", columns, &["system", "load"]);
        assert_eq!(boxes[0].origin.col, boxes[1].origin.col, "{columns}");
    }
}
