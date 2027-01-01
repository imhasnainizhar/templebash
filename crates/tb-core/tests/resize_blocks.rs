//! Enlarged block lettering made of half blocks.

use tb_core::art;
use tb_core::template::ArtSize;

/// Bug: a letter stroke drawn as two half blocks keeps half cells where it is enlarged, so that
/// the enlarged letters have teeth.
#[test]
fn an_enlarged_stroke_of_half_blocks_is_solid() {
    let mut letters = art::library()[0].clone();
    (letters.columns, letters.rows) = (2, 2);
    letters.lines = vec!["▐▌".into(); 2];
    letters.roles = vec!["tt".into(); 2];
    letters.frames = Vec::new();

    let large = art::resized(&letters, ArtSize::new(8, 4));

    assert_eq!(large.lines, vec!["  ████  "; 4]);
}
