//! What a view of a window shows of a template: which of its sizes, and what gives way where the
//! view is too low. The terminal and Settings both ask here.

use std::collections::HashMap;

use super::{Canvas, CommandValues, Screen, Values, compose_counted, silent};
use crate::layout;
use crate::template::{Field, Piece, PieceKind, SizeClass, Template};

/// What a view shows.
pub struct InView {
    pub canvas: Canvas,
    /// The size that is shown, so the one to edit.
    pub size: SizeClass,
    /// The pieces that are missing for lack of room. One that has nothing to say is not one.
    pub left_out: usize,
}

/// `screen`, whose rows are those of the view. `laid` and `laid_commands` are the values that keep
/// their rows. A large size of its own that would leave a piece out gives way to the wide size,
/// where that leaves out fewer (BH-start-55).
pub fn in_view(
    screen: &Screen<'_>,
    laid: &HashMap<Field, String>,
    laid_commands: &CommandValues,
    commands: &CommandValues,
    narrowest: u16,
) -> InView {
    let shown = trimmed(screen, laid, laid_commands, commands, narrowest);
    let own_large = screen.template.drawn(screen.columns) == SizeClass::Large;
    if shown.left_out == 0 || !own_large {
        return shown;
    }
    let wide = Template {
        large: None,
        ..screen.template.clone()
    };
    let screen = Screen {
        template: &wide,
        ..*screen
    };
    let other = trimmed(&screen, laid, laid_commands, commands, narrowest);
    if other.left_out < shown.left_out {
        InView {
            size: SizeClass::Wide,
            ..other
        }
    } else {
        shown
    }
}

/// The size that [`in_view`] shows of a screen that is composed anew.
pub fn size_in_view(screen: &Screen<'_>, commands: &CommandValues, narrowest: u16) -> SizeClass {
    let class = SizeClass::of(screen.columns);
    // Only a large size of its own can give way: nothing has to be composed to know the rest.
    if class != SizeClass::Large || screen.template.large.is_none() {
        return class;
    }
    in_view(screen, screen.values, commands, commands, narrowest).size
}

/// The template of `screen` as it fits. Where it would not fit above the prompt, it goes without
/// its art, and then without its lowest boxes (BR-start-09).
fn trimmed(
    screen: &Screen<'_>,
    laid: &HashMap<Field, String>,
    laid_commands: &CommandValues,
    commands: &CommandValues,
    narrowest: u16,
) -> InView {
    let compose = |template: &Template, rows: u16| {
        let screen = Screen {
            template,
            rows,
            ..*screen
        };
        compose_counted(&screen, laid, laid_commands, commands, narrowest)
    };
    let (mut canvas, mut shown) = compose(screen.template, screen.rows);
    // With the blank line under it, it would scroll away at the top.
    let too_tall = |canvas: &Canvas| canvas.rows().len() + 2 > usize::from(screen.rows);
    if too_tall(&canvas) {
        let mut bare = without_art(screen.template);
        (canvas, shown) = compose(&bare, screen.rows);
        let stacked = layout::area(&bare, screen.columns, screen.cell_width).stacked;
        while too_tall(&canvas) && drop_lowest(&mut bare, stacked) {
            (canvas, shown) = compose(&bare, screen.rows);
        }
    }
    let arranged = screen.template.at(screen.template.drawn(screen.columns));
    // A box with nothing to say is not one that found no room.
    let laid = Values {
        fields: laid,
        commands: laid_commands,
    };
    let pieces = arranged.pieces.iter().filter(|p| p.visible);
    let pieces = pieces
        .filter(|p| !matches!(&p.kind, PieceKind::Text(text) if silent(laid, text)))
        .count();
    InView {
        canvas,
        size: SizeClass::of(screen.columns),
        left_out: pieces.saturating_sub(shown),
    }
}

/// The pieces of the wide size and of each own size, with the columns their positions count in.
fn sizes(template: &mut Template) -> impl Iterator<Item = (&mut Vec<Piece>, u16)> {
    let wide = (&mut template.pieces, SizeClass::Wide.design_columns());
    let large = template.large.as_mut().map(|a| (a, SizeClass::Large));
    let medium = template.medium.as_mut().map(|a| (a, SizeClass::Medium));
    let small = template.small.as_mut().map(|a| (a, SizeClass::Small));
    let own = large.into_iter().chain(medium).chain(small);
    let own = own.map(|(a, size)| (&mut a.pieces, size.design_columns()));
    std::iter::once(wide).chain(own)
}

/// `template` without its art, the boxes moved up into its place and across the whole width: for a
/// view too low for both (BR-start-09).
fn without_art(template: &Template) -> Template {
    let mut bare = template.clone();
    let art = |p: &Piece| p.visible && matches!(p.kind, PieceKind::Art { .. });
    for (pieces, design_columns) in sizes(&mut bare) {
        let had_art = pieces.iter().any(art);
        pieces.retain(|p| p.visible && !matches!(p.kind, PieceKind::Art { .. }));
        let top = pieces.iter().map(|p| p.y).min().unwrap_or(0);
        for piece in pieces {
            piece.y -= top;
            // As `layout::place` does when it is the one that leaves the art out.
            if had_art {
                (piece.x, piece.width) = (0, design_columns);
            }
        }
    }
    bare
}

/// Takes the lowest box out of every size of a template [`without_art`]: for a view too low for all
/// of them. `stacked` is that of the size the view takes: stacked boxes follow the template's order,
/// the others their row. `false` when none is left.
fn drop_lowest(template: &mut Template, stacked: bool) -> bool {
    let mut dropped = false;
    for (pieces, _) in sizes(template) {
        let each = pieces.iter().enumerate();
        let lowest = each.max_by_key(|(at, p)| if stacked { (0, *at) } else { (p.y, *at) });
        if let Some(at) = lowest.map(|(at, _)| at) {
            pieces.remove(at);
            dropped = true;
        }
    }
    dropped
}
