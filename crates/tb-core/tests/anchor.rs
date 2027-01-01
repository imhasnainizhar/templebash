//! Where the start screen stands in a window wider than its size is designed for.

use tb_core::builtin;
use tb_core::layout;
use tb_core::template::{Anchor, PieceKind, SizeClass, Template};

/// Every piece as column, row and width.
fn places(template: &Template, columns: u16) -> Vec<(u16, u16, u16)> {
    let placed = layout::arrange(template, columns);
    let at = |p: &layout::Placed| (p.rect.origin.col, p.rect.origin.row, p.rect.size.cols);
    placed.iter().map(at).collect()
}

/// BR-start-19. Bug: a built-in template drifts to the middle, or apart, in a wide window.
#[test]
fn every_built_in_template_stays_at_the_left() {
    for template in builtin::templates() {
        // A size arranged by hand for large windows starts where the wide one ends.
        let sizes: &[(u16, u16)] = if template.large.is_some() {
            &[(44, 59), (76, 99), (112, 159), (200, 400)]
        } else {
            &[(44, 59), (76, 99), (112, 400)]
        };
        for &(design, wider) in sizes {
            let own = places(template, design);
            let wide = places(template, wider);
            let starts = |all: &[(u16, u16, u16)]| -> Vec<_> {
                all.iter().map(|&(col, row, _)| (col, row)).collect()
            };
            // A box in one column takes the width there is.
            assert_eq!(starts(&wide), starts(&own), "{} {wider}", template.name);
            let left = own.iter().map(|p| p.0).min();
            assert_eq!(left, Some(0), "{} {design}", template.name);
        }
    }
}

/// BR-start-19. Bug: a box comes before the picture, except where that is the template's idea.
#[test]
fn the_picture_comes_first() {
    for template in builtin::templates() {
        if ["side-right", "art-below", "gallery-launch-night"].contains(&template.id.as_str()) {
            continue;
        }
        for columns in [44, 76, 112] {
            let placed = layout::arrange(template, columns);
            let first = placed
                .iter()
                .min_by_key(|p| (p.rect.origin.row, p.rect.origin.col));
            let first = &first.unwrap().piece;
            let sized = template.at(SizeClass::of(columns));
            let piece = sized.pieces.iter().find(|p| &p.id == first).unwrap();
            let art = matches!(piece.kind, PieceKind::Art { .. });
            assert!(art, "{} {columns}", template.name);
        }
    }
}

/// BR-start-19. Bug: older versions no longer read a template saved before there was an anchor, or
/// its text boxes move apart in a wide window.
#[test]
fn a_template_of_an_older_file_keeps_its_text_in_place() {
    let mut old = builtin::templates()
        .iter()
        .find(|t| t.id.as_str() == "side-left")
        .unwrap()
        .clone();
    old.layout.anchor = Anchor::Spread;
    (old.medium, old.small) = (None, None);
    let file = serde_json::to_value(&old).unwrap();
    assert_eq!(file["layout"]["mode"], "responsive");
    assert!(file["layout"].get("anchor").is_none());

    let read: Template = serde_json::from_value(file).unwrap();
    assert_eq!(read, old);
    let text = |columns| places(&read, columns)[1].0;
    assert_eq!(text(200), text(112));
}
