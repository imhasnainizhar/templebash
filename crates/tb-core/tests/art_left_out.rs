//! The boxes of a template whose art is left out.

use tb_core::builtin;
use tb_core::geom::GridSize;
use tb_core::layout;
use tb_core::template::PieceKind;

/// Bug: with the art left out, the boxes keep to its right and the left side is empty.
#[test]
fn boxes_take_the_side_of_art_that_is_left_out() {
    let art_left = &builtin::templates()[0];
    let placed = layout::place(art_left, 80, 8.4, |piece, width| match piece.kind {
        PieceKind::Art { .. } => None,
        PieceKind::Text(_) => Some(GridSize::new(width, 5)),
    });
    let across = (placed[0].rect.origin.col, placed[0].rect.size.cols);
    assert_eq!(across, (0, 80));
}
