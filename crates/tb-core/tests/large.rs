//! The large size, from 160 columns: designed for 200 by 56 (BH-start-53, BH-start-55).

use std::collections::HashMap;

use tb_core::builtin;
use tb_core::geom::CELL_ADVANCE;
use tb_core::id::{ArtId, PieceId, TemplateId};
use tb_core::layout;
use tb_core::settings::Settings;
use tb_core::start::{Canvas, CommandValues, Screen, compose, in_view};
use tb_core::template::{
    Anchor, Arrangement, ArtColor, ArtSize, ArtSource, BoxLine, Charset, Crop, Field, Layout,
    LayoutMode, LineValue, Piece, PieceKind, SizeClass, Template, TextBox, WideArt,
};

fn values(template: &Template) -> HashMap<Field, String> {
    let lines = template.pieces.iter().filter_map(|p| match &p.kind {
        PieceKind::Text(text) => Some(&text.lines),
        PieceKind::Art { .. } => None,
    });
    let fields = lines.flatten().filter_map(|line| match line.value {
        LineValue::Field(field) => Some((field, "12 of 34".to_owned())),
        _ => None,
    });
    fields.collect()
}

fn composed(template: &Template, theme_art: &ArtId, columns: u16, rows: u16) -> Canvas {
    compose(&Screen {
        template,
        columns,
        rows,
        cell_width: 8.4,
        theme_art,
        own_art: &[],
        values: &values(template),
        time_ms: 0,
    })
}

fn lines(template: &Template, columns: u16, rows: u16) -> Vec<String> {
    let art = ArtId::new("midnight-moon");
    let canvas = composed(template, &art, columns, rows);
    let row = |cells: &[tb_core::start::Cell]| cells.iter().map(|c| c.ch).collect();
    canvas.rows().iter().map(|cells| row(cells)).collect()
}

/// The column and the row of `word`.
fn find(lines: &[String], word: &str) -> Option<(usize, usize)> {
    let at = |line: &String| line.find(word).map(|byte| line[..byte].chars().count());
    let mut rows = lines.iter().enumerate();
    rows.find_map(|(row, line)| Some((at(line)?, row)))
}

fn picture(of: &str, at: (u16, u16)) -> Piece {
    let source = ArtId::new(of);
    let drawn = tb_core::art::find(&source).unwrap();
    Piece {
        id: PieceId::new("art"),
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
            widest: None,
        },
    }
}

fn word(word: &str, at: (u16, u16)) -> Piece {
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

fn template(pieces: Vec<Piece>) -> Template {
    Template::new(TemplateId::new("mine"), "Mine", Layout::default(), pieces)
}

fn with_large(mut template: Template, pieces: Vec<Piece>) -> Template {
    let layout = Layout {
        stack_when_small: false,
        ..Layout::default()
    };
    template.large = Some(Arrangement { layout, pieces });
    template
}

/// BH-start-05. Bug: the large size starts one column early or late.
#[test]
fn the_large_size_starts_at_160_columns() {
    let mine = with_large(
        template(vec![word("WIDE", (0, 0))]),
        vec![word("LARGE", (0, 0))],
    );
    assert!(find(&lines(&mine, 159, 56), "WIDE").is_some());
    assert!(find(&lines(&mine, 160, 56), "LARGE").is_some());
}

/// BH-start-53. Bug: an automatic large size is placed as if designed for 200 columns, so a centred
/// start screen moves to the left and its pictures stop growing.
#[test]
fn an_automatic_large_size_looks_like_the_wide_one_grown() {
    let mut mine = template(vec![picture("temple-full", (0, 0)), word("WORD", (0, 31))]);
    mine.layout.anchor = Anchor::Center;
    let shown = lines(&mine, 223, 65);
    // Centred as 112 columns are: (223 - 112) / 2.
    assert_eq!(find(&shown, "WORD").unwrap().0, 55);
    assert!(
        shown
            .iter()
            .any(|line| line.trim_end().chars().count() > 200)
    );
}

/// BH-start-53. Bug: the first edit of an automatic large size moves, resizes or recrops what was
/// shown.
#[test]
fn the_first_edit_of_a_large_size_does_not_jump() {
    let theme = &builtin::themes()[0];
    for built_in in builtin::templates() {
        for anchor in [built_in.layout.anchor, Anchor::Center] {
            let mut automatic = built_in.clone();
            automatic.large = None;
            automatic.layout.anchor = anchor;
            let settled = layout::settled(&automatic, SizeClass::Large, 24, &theme.art, &[]);
            let mut own = automatic.clone();
            own.large = Some(settled);
            let shown = |t| composed(t, &theme.art, 200, 56);
            assert!(
                shown(&own) == shown(&automatic),
                "{} {anchor:?}",
                built_in.name
            );
        }
    }
}

/// BH-start-55. Bug: in a window with too few rows an own large size swaps or drops its picture, or
/// runs past the view, instead of making the picture lower.
#[test]
fn too_few_rows_make_the_pictures_of_a_large_size_lower() {
    let pieces = vec![picture("temple-full", (0, 0)), word("WORD", (0, 31))];
    let mine = with_large(template(pieces.clone()), pieces);
    let (all, short) = (lines(&mine, 180, 56), lines(&mine, 180, 20));
    assert_eq!(all.len(), 32);
    assert_eq!(short.len(), 18);
    assert_eq!(find(&short, "WORD"), Some((0, 17)));
    // The same drawing with rows cut off, not a smaller one.
    assert!(short[..16].iter().all(|line| all[..31].contains(line)));
}

/// The column after the last drawn cell.
fn right_edge(lines: &[String]) -> usize {
    let ends = lines.iter().map(|line| line.trim_end().chars().count());
    ends.max().unwrap_or(0)
}

/// BH-start-55. Bug: a large size set to never crop loses the top and bottom of its picture in a
/// low window.
#[test]
fn a_picture_that_is_never_cropped_gets_smaller_in_proportion() {
    let pieces = vec![picture("temple-full", (0, 0)), word("WORD", (0, 31))];
    let mut mine = with_large(template(pieces.clone()), pieces);
    mine.large.as_mut().unwrap().layout.wide_art = WideArt::Whole;
    let short = lines(&mine, 180, 20);
    assert_eq!(find(&short, "WORD"), Some((0, 17)));
    // 104 by 30 cells in the 16 rows that are left: about 55 columns.
    let right = right_edge(&short[..16]);
    assert!((45..=60).contains(&right), "{right}");
}

/// The first edit of `automatic` at 200 by 56 changes nothing that is shown, with `settings`.
fn stays(automatic: &Template, settings: &Settings, cell_width: f32) -> Template {
    let mut own = automatic.clone();
    own.large = Some(settings.settled(automatic, SizeClass::Large));
    let theme = &settings.find_theme(&settings.theme).unwrap().art;
    let shown = |template: &Template| {
        let values = values(template);
        compose(&Screen {
            template,
            columns: 200,
            rows: 56,
            cell_width,
            theme_art: theme,
            own_art: &[],
            values: &values,
            time_ms: 0,
        })
    };
    assert_eq!(text(&shown(&own)), text(&shown(automatic)));
    own
}

fn text(canvas: &Canvas) -> Vec<String> {
    let row = |cells: &[tb_core::start::Cell]| cells.iter().map(|c| c.ch).collect();
    canvas.rows().iter().map(|cells| row(cells)).collect()
}

/// BH-start-53. Bug: a picture with less than half its width left is drawn narrower after the first
/// edit of the large size: its size is held to a limit and its crop is not.
#[test]
fn the_first_edit_keeps_a_picture_that_is_cropped_to_a_strip() {
    let mut strip = picture("temple-full", (0, 0));
    strip.width = 34;
    if let PieceKind::Art { crop, size, .. } = &mut strip.kind {
        (crop.left, crop.right) = (40, 30);
        *size = Some(ArtSize::new(104, 30));
    }
    stays(&template(vec![strip]), &Settings::default(), 8.4);
}

/// BH-start-53. Bug: under a narrow maximum width, the first edit of a size puts the one column of
/// boxes over all the columns of that size.
#[test]
fn the_first_edit_keeps_one_column_under_a_narrow_maximum_width() {
    let mut automatic = builtin::templates()
        .iter()
        .find(|t| t.id.as_str() == "boxed")
        .unwrap()
        .clone();
    automatic.id = TemplateId::new("mine");
    automatic.layout.mode = LayoutMode::MaxWidth;
    automatic.layout.max_width_px = 400;
    automatic.layout.stack_when_small = true;
    (automatic.large, automatic.medium) = (None, None);
    let settings = Settings::default();
    stays(&automatic, &settings, 8.4);

    let medium = settings.settled(&automatic, SizeClass::Medium);
    let mut own = automatic.clone();
    own.medium = Some(medium);
    let widest = |template: &Template| {
        let placed = layout::arrange(template, 76);
        placed.iter().map(|p| p.rect.size.cols).max()
    };
    assert_eq!(widest(&own), widest(&automatic));
}

/// BH-start-53. Bug: with another font size the first edit counts other columns under a maximum
/// width than the terminal has.
#[test]
fn the_first_edit_counts_the_cells_of_the_font() {
    let mut automatic = template(vec![word("LEFT", (0, 0)), word("RIGHT", (60, 0))]);
    automatic.layout.mode = LayoutMode::MaxWidth;
    automatic.layout.max_width_px = 960;
    let settings = Settings {
        font_size: 20,
        ..Settings::default()
    };
    stays(&automatic, &settings, 20.0 * CELL_ADVANCE);
}

/// Bug: under a maximum width, a picture of the large size that is made wider than the gap beside
/// it counts its columns as those of 200, and is drawn at less than half its size.
#[test]
fn a_picture_keeps_its_size_beside_another_under_a_maximum_width() {
    let sized = |id: &str, x| {
        let mut art = picture("temple-full", (x, 0));
        art.id = PieceId::new(id);
        (art.width, art.height) = (30, 9);
        if let PieceKind::Art { size, .. } = &mut art.kind {
            *size = Some(ArtSize::new(30, 9));
        }
        art
    };
    let mut automatic = template(vec![sized("left", 0), sized("right", 36)]);
    automatic.layout.mode = LayoutMode::MaxWidth;
    automatic.layout.max_width_px = 720;
    let mut own = stays(&automatic, &Settings::default(), 8.4);
    let pieces = &mut own.large.as_mut().unwrap().pieces;
    if let PieceKind::Art { size, .. } = &mut pieces[0].kind {
        *size = Some(ArtSize::new(31, 9));
    }
    pieces[0].width = 31;
    let placed = layout::arrange(&own, 200);
    let left = placed.iter().find(|p| p.piece == PieceId::new("left"));
    assert_eq!(left.unwrap().rect.size.cols, 31);
}

/// BH-start-55. Bug: a box that has nothing to say counts as left out, so that the large size gives
/// way to the wide one in a window that holds all of it.
#[test]
fn a_box_with_nothing_to_say_does_not_send_the_large_size_away() {
    let mut reading = word("GPU", (60, 0));
    if let PieceKind::Text(text) = &mut reading.kind {
        text.lines[0].value = LineValue::Field(Field::GpuTemp);
    }
    let pieces = vec![word("LARGE", (0, 0)), reading];
    let mine = with_large(template(vec![word("WIDE", (0, 0))]), pieces);
    let values = HashMap::new();
    let none = CommandValues::new();
    let screen = Screen {
        template: &mine,
        columns: 200,
        rows: 56,
        cell_width: 8.4,
        theme_art: &builtin::default_theme().art,
        own_art: &[],
        values: &values,
        time_ms: 0,
    };
    let shown = in_view(&screen, &values, &none, &none, 24);
    assert_eq!((shown.size, shown.left_out), (SizeClass::Large, 0));
}

/// Bug: under a maximum width, pictures beside each other in a large size keep their widths and
/// land under each other.
#[test]
fn pictures_of_a_large_size_shrink_side_by_side_under_a_maximum_width() {
    let mut mine = builtin::templates()
        .iter()
        .find(|t| t.id.as_str() == "gallery-triptych")
        .unwrap()
        .clone();
    let large = mine.large.as_mut().unwrap();
    large.layout.mode = LayoutMode::MaxWidth;
    large.layout.max_width_px = 720;
    let art: Vec<PieceId> = large
        .pieces
        .iter()
        .filter(|p| matches!(p.kind, PieceKind::Art { .. }))
        .map(|p| p.id.clone())
        .collect();
    let placed = layout::arrange(&mine, 200);
    let rows: Vec<u16> = placed
        .iter()
        .filter(|p| art.contains(&p.piece))
        .map(|p| p.rect.origin.row)
        .collect();
    assert_eq!(rows, [rows[0]; 3]);
}

/// Bug: a picture cropped to a strip grows to a whole of millions of cells, and the start screen
/// takes gigabytes.
#[test]
fn a_picture_cropped_to_a_strip_grows_within_the_largest_size() {
    let mut strip = picture("temple-full", (0, 0));
    strip.width = 10;
    if let PieceKind::Art { crop, size, .. } = &mut strip.kind {
        (crop.left, crop.right) = (51, 51);
        *size = Some(ArtSize::new(112, 30));
    }
    let settled = Settings::default().settled(&template(vec![strip]), SizeClass::Large);
    let PieceKind::Art { size, .. } = settled.pieces[0].kind else {
        panic!("a picture");
    };
    let size = size.unwrap();
    assert!(size.columns <= ArtSize::MAX_CELLS, "{size:?}");
    assert!(size.rows <= ArtSize::MAX_CELLS, "{size:?}");
}
