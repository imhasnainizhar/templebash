//! New colours for the block a view opened with, where it cannot be drawn again.

#![cfg(unix)]

use tb_core::color::Rgb;
use tb_core::geom::GridSize;
use tb_core::grid::CellColor;
use tb_core::id::ViewId;
use tb_term::{ShellCommand, View, ViewOptions};

// Bug: a theme change recolours the shell's own text of that colour with the block's.
#[test]
fn recolouring_the_opening_block_leaves_other_text_alone() {
    let options = ViewOptions {
        command: ShellCommand {
            program: "/bin/sh".into(),
            args: vec!["-c".into(), "sleep 5".into()],
            env: Vec::new(),
            cwd: None,
        },
        size: GridSize::new(20, 8),
        scrollback_lines: 10,
    };
    let mut view = View::spawn(ViewId(1), options, std::sync::Arc::new(|| {})).expect("a shell");
    view.open_with(|_| b"\x1b[38;2;1;2;3mblock\x1b[0m\r\n".to_vec());
    view.feed_output(b"\x1b[38;2;1;2;3mother\x1b[0m");

    let (old, new) = (Rgb { r: 1, g: 2, b: 3 }, Rgb { r: 9, g: 8, b: 7 });
    view.recolor_opening(&[(old, new)]);
    let grid = view.snapshot();
    let colors: Vec<CellColor> = grid
        .cells()
        .iter()
        .step_by(20)
        .take(2)
        .map(|c| c.fg)
        .collect();
    assert_eq!(colors, [CellColor::Rgb(new), CellColor::Rgb(old)]);
}
