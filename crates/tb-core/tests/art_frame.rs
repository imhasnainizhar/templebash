//! A picture with a frame (BH-start-30): the frame counts to the piece, gives way with the picture,
//! and a picture without one is drawn as before.

use std::collections::HashMap;

use tb_core::art::{self, TextArt};
use tb_core::color::ColorRole;
use tb_core::id::{ArtId, PieceId, TemplateId};
use tb_core::start::{Screen, compose};
use tb_core::template::{
    ArtColor, ArtFrame, ArtSource, Charset, Crop, Layout, LineStyle, Piece, PieceKind, Template,
};

const LARGE: &str = "midnight-moon-mountains-large";

fn art(id: &str) -> &'static TextArt {
    art::library().iter().find(|a| a.id.as_str() == id).unwrap()
}

fn template(frame: Option<ArtFrame>) -> Template {
    let whole = art(LARGE);
    let piece = Piece {
        id: PieceId::new("art"),
        visible: true,
        x: 0,
        y: 0,
        width: whole.columns + 4,
        height: whole.rows + 2,
        kind: PieceKind::Art {
            source: ArtSource::Piece(ArtId::new(LARGE)),
            charset: Charset::Ascii,
            color: ArtColor::Theme,
            crop: Crop::default(),
            size: None,
            frame,
            widest: None,
        },
    };
    Template::new(TemplateId::new("t"), "t", Layout::default(), vec![piece])
}

fn frame(border: LineStyle) -> ArtFrame {
    ArtFrame {
        title: "Lift off".into(),
        border,
        border_color: ColorRole::Faint,
        title_color: ColorRole::Accent,
    }
}

fn draw(template: &Template, columns: u16, rows: u16) -> Vec<String> {
    let theme = ArtId::new(LARGE);
    let canvas = compose(&Screen {
        template,
        columns,
        rows,
        cell_width: 8.4,
        theme_art: &theme,
        own_art: &[],
        values: &HashMap::new(),
        time_ms: 0,
    });
    let row = |r: &Vec<_>| {
        r.iter()
            .map(|c: &tb_core::start::Cell| c.ch)
            .collect::<String>()
    };
    canvas.rows().iter().map(row).collect()
}

fn inside_frame(screen: &[String], art: &TextArt) {
    assert!(screen[0].starts_with("╭─ Lift off "), "{}", screen[0]);
    assert_eq!(screen.len(), usize::from(art.rows) + 2);
    for (row, line) in screen[1..=usize::from(art.rows)].iter().zip(&art.lines) {
        let cells: Vec<char> = row.chars().collect();
        assert_eq!(cells[0], '│');
        assert_eq!(cells[1], ' ');
        let drawn: String = cells[2..2 + line.chars().count()].iter().collect();
        assert_eq!(&drawn, line);
        assert_eq!(cells[usize::from(art.columns) + 3], '│');
    }
    assert!(screen.last().unwrap().starts_with('╰'));
}

/// Bug: the frame is drawn over the picture, or the picture is clipped by it.
#[test]
fn the_picture_sits_inside_its_frame_at_every_width() {
    let whole = art(LARGE);
    let framed = template(Some(frame(LineStyle::Rounded)));
    for columns in [112, 102, 76] {
        inside_frame(&draw(&framed, columns, 60), whole);
    }
}

/// BH-start-48. Bug: the frame stays behind when its picture grows in a wider window.
#[test]
fn the_frame_grows_with_its_picture() {
    let framed = template(Some(frame(LineStyle::Rounded)));
    let screen = draw(&framed, 90, 60);
    assert!(screen[0].starts_with("╭─ Lift off ") && screen[0].ends_with('╮'));
    assert!(screen.last().unwrap().ends_with('╯'));
    let sides = &screen[1..screen.len() - 1];
    assert!(
        sides
            .iter()
            .all(|row| row.starts_with('│') && row.ends_with('│'))
    );
}

/// Bug: a frame stays at the big size while its picture gives way, or is left behind alone.
#[test]
fn the_frame_shrinks_with_the_smaller_picture() {
    let framed = template(Some(frame(LineStyle::Rounded)));
    let small = art("midnight-moon");
    let screen = draw(&framed, 112, 24);
    assert!(screen[0].starts_with("╭─ Lift off "));
    assert_eq!(screen.len(), usize::from(small.rows) + 2);
    assert!(screen.last().unwrap().starts_with('╰'));
    assert!(draw(&framed, 8, 60).iter().all(|row| !row.contains('╭')));
}

/// Bug: a frame without a border, or none at all, changes how a picture is drawn.
#[test]
fn a_picture_without_a_frame_is_drawn_as_before() {
    let plain = draw(&template(None), 112, 60);
    assert_eq!(
        draw(&template(Some(frame(LineStyle::None))), 112, 60),
        plain
    );
    assert!(plain.iter().all(|row| !row.contains('│')));
}

/// Bug: an older version rewrites a template with a frame and drops the frame; or a file from an
/// older version no longer loads.
#[test]
fn a_framed_template_is_marked_so_that_older_versions_leave_it_alone() {
    let framed = template(Some(frame(LineStyle::Heavy)));
    let json = serde_json::to_value(&framed).unwrap();
    assert_eq!(json["layout"]["mode"], "framed");
    assert_eq!(serde_json::from_value::<Template>(json).unwrap(), framed);

    let plain = serde_json::to_value(template(None)).unwrap();
    assert_ne!(plain["layout"]["mode"], "framed");
    assert!(plain.get("note").is_none());
    assert!(plain["pieces"][0]["kind"]["art"].get("frame").is_none());
}
