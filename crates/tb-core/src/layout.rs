//! Placing a template's pieces in a window of a given width.

use crate::geom::CellRect;
use crate::id::PieceId;
use crate::template::Template;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Placed {
    pub piece: PieceId,
    pub rect: CellRect,
}

/// Where the visible pieces of `template` go in a window `columns` wide.
#[allow(unused_variables)] // stub
pub fn arrange(template: &Template, columns: u16) -> Vec<Placed> {
    todo!()
}
