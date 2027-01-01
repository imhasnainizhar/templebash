//! A narrow window: text boxes move to a new row, pictures are cropped round their best point
//! (BH-start-43 to BH-start-47).

use std::collections::HashMap;

use tb_core::art::{self, Focus, TextArt};
use tb_core::builtin;
use tb_core::geom::{CellRect, GridSize};
use tb_core::id::{ArtId, PieceId, TemplateId};
use tb_core::layout::{self, Placed};
use tb_core::start::{CommandValues, Screen, WIDE_REST, compose, compose_narrowest_with};
use tb_core::template::{
    Anchor, ArtColor, ArtSize, ArtSource, BoxLine, Charset, Crop, Field, Layout, LineStyle,
    LineValue, Piece, PieceKind, Template, TextBox,
};

fn text_box(id: &str, x: u16, width: u16) -> Piece {
    let line = BoxLine {
        label: "Host".to_owned(),
        value: LineValue::Field(Field::Host),
    };
    Piece {
        id: PieceId::new(id),
        visible: true,
        x,
        y: 0,
        width,
        height: 0,
        kind: PieceKind::Text(TextBox {
            title: id.to_owned(),
            border: LineStyle::Thin,
            lines: vec![line],
            ..TextBox::default()
        }),
    }
}

fn template(pieces: Vec<Piece>) -> Template {
    let layout = Layout {
        stack_when_small: false,
        anchor: Anchor::Left,
        ..Layout::default()
    };
    Template::new(TemplateId::new("mine"), "Mine", layout, pieces)
}

/// Three boxes side by side, 36 of the 112 design columns each.
fn three() -> Template {
    template(vec![
        text_box("one", 0, 36),
        text_box("two", 38, 36),
        text_box("six", 76, 36),
    ])
}

fn drawn(template: &Template, own_art: &[TextArt], columns: u16, narrowest: u16) -> Vec<String> {
    let art = ArtId::new("midnight-moon");
    let values = HashMap::from([(Field::Host, "temple".to_owned())]);
    let screen = Screen {
        template,
        columns,
        rows: 200,
        cell_width: 8.4,
        theme_art: &art,
        own_art,
        values: &values,
        time_ms: 0,
    };
    let none = CommandValues::new();
    let canvas = compose_narrowest_with(&screen, &values, &none, &none, narrowest);
    let row = |cells: &Vec<tb_core::start::Cell>| {
        let text = cells.iter().map(|c| c.ch).filter(|&c| c != WIDE_REST);
        text.collect::<String>().trim_end().to_owned()
    };
    canvas.rows().iter().map(row).collect()
}

/// The row of the title of each box, in the order given.
fn title_rows(screen: &[String]) -> Vec<usize> {
    let row = |title: &str| screen.iter().position(|r| r.contains(title));
    ["one", "two", "six"]
        .map(|t| row(t).unwrap_or_else(|| panic!("no box {t}: {screen:#?}")))
        .to_vec()
}

/// BH-start-43. Bugs: a narrow window squeezes the boxes instead of moving one to a new row, or
/// they stay below when there is room again.
#[test]
fn a_squeezed_box_moves_to_a_new_row_and_back() {
    let template = three();
    // 23 columns each.
    assert_eq!(title_rows(&drawn(&template, &[], 72, 24)), [0, 0, 3]);
    assert_eq!(title_rows(&drawn(&template, &[], 112, 24)), [0, 0, 0]);
    // Narrower than the limit: each takes the whole view.
    let narrow = drawn(&template, &[], 20, 24);
    assert_eq!(title_rows(&narrow), [0, 3, 6]);
    assert_eq!(narrow[0].chars().count(), 20);
}

/// BH-start-44. Bug: the limit is read but the screen is drawn with the default one.
#[test]
fn the_limit_decides_which_boxes_are_squeezed() {
    assert_eq!(title_rows(&drawn(&three(), &[], 72, 20)), [0, 0, 0]);
    assert_eq!(title_rows(&drawn(&three(), &[], 72, 36)), [0, 3, 6]);
}

/// BH-start-43. Bug: a box that was made narrow on purpose is moved although nothing squeezes it.
#[test]
fn a_box_made_narrow_keeps_its_width() {
    let template = template(vec![
        text_box("one", 0, 14),
        text_box("two", 16, 14),
        text_box("six", 32, 14),
    ]);
    assert_eq!(title_rows(&drawn(&template, &[], 112, 24)), [0, 0, 0]);
}

fn rects(template: &Template, columns: u16) -> Vec<CellRect> {
    let placed = layout::arrange(template, columns);
    placed.into_iter().map(|Placed { rect, .. }| rect).collect()
}

/// Bug: a box that moved lands on a picture or on another box.
#[test]
fn nothing_overlaps_in_any_built_in_template() {
    for template in builtin::templates() {
        for columns in 20..=160 {
            let all = rects(template, columns);
            for (i, a) in all.iter().enumerate() {
                for b in &all[i + 1..] {
                    let across = a.origin.col < b.origin.col + b.size.cols
                        && b.origin.col < a.origin.col + a.size.cols;
                    let down = a.origin.row < b.origin.row + b.size.rows
                        && b.origin.row < a.origin.row + a.size.rows;
                    assert!(
                        !(across && down),
                        "{} at {columns}: {a:?} {b:?}",
                        template.id.as_str()
                    );
                }
            }
        }
    }
}

/// BH-start-05. Bug: the default limit rearranges a built-in template in a wide window.
#[test]
fn the_default_limit_leaves_wide_built_in_templates_as_they_are() {
    for template in builtin::templates() {
        for columns in 100..=112 {
            let narrowest = |limit| {
                layout::place_narrowest(template, columns, 8.4, limit, |piece, width| {
                    let cols = match piece.kind {
                        PieceKind::Art { .. } => width.min(piece.width),
                        PieceKind::Text(_) => width,
                    };
                    Some(GridSize::new(cols, piece.height.max(1)))
                })
            };
            assert_eq!(
                narrowest(24),
                narrowest(0),
                "{} at {columns}",
                template.id.as_str()
            );
        }
    }
}

/// A picture 40 columns wide: `.` with a mark of `#` at its column `mark`.
fn marked(mark: usize, focus: Focus) -> TextArt {
    let mut art = art::library()[0].clone();
    art.id = ArtId::new("own-marked");
    art.fallback = None;
    (art.columns, art.rows) = (40, 3);
    let line: String = (0..40).map(|x| if x == mark { '#' } else { '.' }).collect();
    art.lines = vec![line; 3];
    art.roles = vec!["t".repeat(40); 3];
    (art.frame_ms, art.frames, art.focus) = (0, Vec::new(), focus);
    art
}

fn only(art: &TextArt, crop: Crop, size: Option<ArtSize>) -> Template {
    template(vec![Piece {
        id: PieceId::new("art"),
        visible: true,
        x: 0,
        y: 0,
        width: art.columns,
        height: art.rows,
        kind: PieceKind::Art {
            source: ArtSource::Piece(art.id.clone()),
            charset: Charset::Ascii,
            color: ArtColor::Theme,
            crop,
            size,
            frame: None,
            widest: None,
        },
    }])
}

/// BH-start-45. Bug: a picture with no smaller version is left out, or cropped from one side so
/// that its subject is lost.
#[test]
fn a_picture_that_is_too_wide_is_cropped_round_its_best_point() {
    let art = marked(34, Focus { x: 85, y: 50 });
    let template = only(&art, Crop::default(), None);
    let screen = drawn(&template, std::slice::from_ref(&art), 20, 24);
    assert_eq!(screen.len(), 3);
    assert_eq!(screen[0].chars().count(), 20);
    assert!(screen[0].contains('#'), "{screen:?}");
}

/// BH-start-45. Bug: a picture with a size of its own is made so small that it cannot be read.
#[test]
fn a_resized_picture_stops_shrinking_and_is_cropped() {
    let art = marked(20, Focus::MIDDLE);
    let size = Some(ArtSize {
        columns: 40,
        rows: 12,
    });
    let template = only(&art, Crop::default(), size);
    // Half of 40 is the least: 6 rows of it, and 12 of its 20 columns.
    let screen = drawn(&template, std::slice::from_ref(&art), 12, 24);
    assert_eq!(screen.len(), 6, "{screen:?}");
}

/// BH-start-45, BR-start-20. Bug: the crop the user made is changed to fit a narrow window.
#[test]
fn a_crop_of_the_user_wins() {
    let art = marked(34, Focus { x: 85, y: 50 });
    let crop = Crop {
        right: 10,
        ..Crop::default()
    };
    let template = only(&art, crop, None);
    let own = std::slice::from_ref(&art);
    assert_eq!(drawn(&template, own, 40, 24)[0].chars().count(), 30);
    assert_eq!(drawn(&template, own, 20, 24), Vec::<String>::new());
}

/// BH-start-46. Bugs: a built-in picture loses its best point, or a middle one is written into
/// the settings file, which an older version then cannot read.
#[test]
fn the_best_point_is_written_only_where_it_is_not_the_middle() {
    let written = |art: &TextArt| serde_json::to_string(art).unwrap().contains("\"focus\"");
    let lighthouse = art::find(&ArtId::new("lighthouse-small")).unwrap();
    assert_eq!(lighthouse.focus, Focus { x: 78, y: 46 });
    assert!(written(lighthouse));
    assert!(!written(&marked(0, Focus::MIDDLE)));
}

/// BH-start-47. Bug: a label cut in a narrow box runs into its value.
#[test]
fn a_cut_label_keeps_a_free_cell() {
    let mut narrow = text_box("one", 0, 16);
    if let PieceKind::Text(text) = &mut narrow.kind {
        text.lines[0].label = "Processes".to_owned();
    }
    let template = template(vec![narrow]);
    let art = ArtId::new("midnight-moon");
    let values = HashMap::from([(Field::Host, "temple".to_owned())]);
    let canvas = compose(&Screen {
        template: &template,
        columns: 112,
        rows: 50,
        cell_width: 8.4,
        theme_art: &art,
        own_art: &[],
        values: &values,
        time_ms: 0,
    });
    let line: String = canvas.rows()[1].iter().map(|c| c.ch).collect();
    assert_eq!(line.trim_end(), "│ Proce temple │");
}
