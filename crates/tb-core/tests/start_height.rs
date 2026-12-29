//! The start screen in a low view.

use std::collections::HashMap;

use tb_core::art::{self, TextArt};
use tb_core::builtin;
use tb_core::id::ArtId;
use tb_core::start::{Screen, compose};

/// Bug: a picture with no smaller version, taller than the view, is drawn anyway and its top
/// scrolls away above the prompt (BR-start-09).
#[test]
fn art_taller_than_the_view_is_left_out() {
    let id = ArtId::new("tall");
    let mut tall: TextArt = art::library()[0].clone();
    tall.id = id.clone();
    tall.fallback = None;
    (tall.columns, tall.rows) = (4, 30);
    tall.lines = vec!["####".to_owned(); 30];
    tall.roles = vec!["tttt".to_owned(); 30];
    let drawn = |rows| {
        let canvas = compose(&Screen {
            template: &builtin::templates()[2],
            columns: 100,
            rows,
            cell_width: 8.4,
            theme_art: &id,
            own_art: std::slice::from_ref(&tall),
            values: &HashMap::new(),
        });
        canvas.rows().iter().flatten().any(|cell| cell.ch == '#')
    };

    assert!(drawn(32));
    assert!(!drawn(31));
}
