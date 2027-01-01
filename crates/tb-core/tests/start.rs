//! The start screen in windows of different widths.

use std::collections::HashMap;

use tb_core::art::{self, TextArt};
use tb_core::builtin;
use tb_core::id::ArtId;
use tb_core::layout::{self, Placed};
use tb_core::start::{Canvas, Screen, compose};
use tb_core::template::{
    Anchor, ArtSource, Field, LayoutMode, LineValue, PieceKind, SizeClass, StackAlign, Template,
};

fn piece(id: &str) -> &'static TextArt {
    art::library().iter().find(|a| a.id.as_str() == id).unwrap()
}

const FIELDS: [Field; 14] = {
    use Field::{
        App, Cpu, Disk, Gpu, Host, Kernel, Load, Memory, Os, Processes, Shell, TerminalSize,
        ThemeName, Uptime,
    };
    [
        App,
        Cpu,
        Disk,
        Gpu,
        Host,
        Kernel,
        Load,
        Memory,
        Os,
        Processes,
        Shell,
        TerminalSize,
        ThemeName,
        Uptime,
    ]
};

/// Long enough to wrap in every box. Each ends in its own short mark.
fn values() -> HashMap<Field, String> {
    FIELDS
        .into_iter()
        .enumerate()
        .map(|(i, f)| (f, format!("a long machine name indeed [{i}]")))
        .collect()
}

/// The fields that the text boxes of a template show at this width and that have a value here.
fn marks(template: &Template, columns: u16) -> Vec<String> {
    let drawn = template.at(SizeClass::of(columns)).pieces;
    let lines = drawn.iter().filter_map(|p| match &p.kind {
        PieceKind::Text(text) => Some(&text.lines),
        PieceKind::Art { .. } => None,
    });
    lines
        .flatten()
        .filter_map(|line| match line.value {
            LineValue::Field(field) => FIELDS.iter().position(|&f| f == field),
            LineValue::Text(_) | LineValue::Command(_) => None,
        })
        .map(|i| format!("[{i}]"))
        .collect()
}

fn draw(template: &Template, art: &ArtId, columns: u16, rows: u16) -> String {
    let canvas: Canvas = compose(&Screen {
        template,
        columns,
        rows,
        cell_width: 8.4,
        theme_art: art,
        own_art: &[],
        values: &values(),
        time_ms: 0,
    });
    let rows = canvas.rows().iter().map(|row| {
        assert_eq!(row.len(), usize::from(columns));
        row.iter().map(|c| c.ch).collect::<String>()
    });
    rows.collect::<Vec<_>>().join("\n")
}

/// Every row of the picture is on the screen, unbroken.
fn whole(screen: &str, art: &TextArt) -> bool {
    art.lines
        .iter()
        .all(|line| screen.contains(line.trim_end_matches(' ')))
}

/// BR-start-09. Bugs: at some width a box lands on the art or on another box, a value is cut away,
/// or the art is clipped.
#[test]
fn nothing_is_cut_or_covered_at_any_width() {
    for theme in builtin::themes() {
        for template in builtin::templates() {
            for columns in [20, 34, 40, 57, 58, 60, 80, 112, 200] {
                let screen = draw(template, &theme.art, columns, 200);
                let at = format!("{} {} {columns}:\n{screen}", theme.name, template.name);
                for mark in marks(template, columns) {
                    assert!(screen.contains(&mark), "{mark} {at}");
                }
                if template.id.as_str() == "sym-boxes" {
                    for title in ["Hardware", "Software", "Session"] {
                        assert!(screen.contains(title), "{title} {at}");
                    }
                } else if columns >= 34
                    && !(columns >= 160 && template.large.is_some())
                    && shows_theme_art(template)
                {
                    assert!(whole(&screen, piece(theme.art.as_str())), "{at}");
                }
            }
        }
    }
}

fn shows_theme_art(template: &Template) -> bool {
    template.pieces.iter().any(|p| {
        matches!(
            p.kind,
            PieceKind::Art {
                source: ArtSource::Theme,
                ..
            }
        )
    })
}

/// Bug: a large picture in a narrow or low window is clipped instead of giving way (BR-start-09).
#[test]
fn art_that_does_not_fit_gives_way_to_its_smaller_version() {
    let template = builtin::templates()
        .iter()
        .find(|t| t.id.as_str() == "center-top")
        .unwrap();
    let large = ArtId::new("midnight-moon-mountains-large");
    let full = piece(large.as_str());
    let small = piece("midnight-moon");

    assert!(whole(&draw(template, &large, 112, 60), full));
    assert!(whole(&draw(template, &large, 60, 60), small));
    assert!(whole(&draw(template, &large, 112, 24), small));
}

/// BH-start-05. Bugs: the maximum width or the left alignment of a template is ignored.
#[test]
fn the_layout_settings_of_a_template_are_followed() {
    let mut template = builtin::templates()
        .iter()
        .find(|t| t.id.as_str() == "wide-banner")
        .unwrap()
        .clone();
    template.layout.mode = LayoutMode::MaxWidth;
    template.layout.anchor = Anchor::Center;
    let columns: Vec<_> = layout::arrange(&template, 200)
        .into_iter()
        .map(|Placed { rect, .. }| (rect.origin.col, rect.origin.col + rect.size.cols))
        .collect();
    // 720 pixels are 85 cells of 8.4.
    assert!(
        columns.iter().all(|&(a, b)| a >= 57 && b <= 142),
        "{columns:?}"
    );

    template.layout.anchor = Anchor::Left;
    let left = layout::arrange(&template, 200);
    assert!(left.iter().any(|p| p.rect.origin.col == 0), "{left:?}");

    template.layout.stack_align = StackAlign::Left;
    let stacked = layout::arrange(&template, 40);
    assert!(
        stacked.iter().all(|p| p.rect.origin.col == 0),
        "{stacked:?}"
    );
}
