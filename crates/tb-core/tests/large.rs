//! The large size, from 160 columns: designed for 200 by 56 (BH-start-53, BH-start-55).

use std::collections::HashMap;

use tb_core::builtin;
use tb_core::id::{ArtId, PieceId, TemplateId};
use tb_core::layout;
use tb_core::start::{Canvas, Screen, compose};
use tb_core::template::{
    Anchor, Arrangement, ArtColor, ArtSource, BoxLine, Charset, Crop, Field, Layout, LineValue,
    Piece, PieceKind, SizeClass, Template, TextBox,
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
