//! A template with numbers no settings window would write.

use std::collections::HashMap;

use tb_core::builtin;
use tb_core::id::ArtId;
use tb_core::layout;
use tb_core::start::{Screen, compose};

/// Bug: `u16` additions overflow (a panic in debug builds, a loop without end in release).
#[test]
fn the_largest_positions_and_sizes_do_not_overflow() {
    let art = ArtId::new("midnight-moon");
    for (at, size) in [
        (u16::MAX, 8),
        (0, u16::MAX),
        (u16::MAX, u16::MAX),
        (u16::MAX - 1, 1),
    ] {
        for template in builtin::templates() {
            let mut template = template.clone();
            for piece in &mut template.pieces {
                (piece.x, piece.y, piece.width) = (at, at, size);
            }
            for columns in [1, 40, 112, u16::MAX] {
                layout::arrange(&template, columns);
            }
            compose(&Screen {
                template: &template,
                columns: 112,
                rows: 40,
                cell_width: 8.4,
                theme_art: &art,
                own_art: &[],
                values: &HashMap::new(),
            });
        }
    }
}
