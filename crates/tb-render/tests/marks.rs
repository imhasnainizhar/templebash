//! A program can print any number of combining marks on one character; only the first ones are
//! drawn.

use std::io::Write;
use std::sync::Arc;

use tb_core::builtin;
use tb_core::clock::ManualClock;
use tb_core::geom::{CellPos, GridSize, PixelSize};
use tb_core::grid::GridSnapshot;
use tb_core::id::ViewId;
use tb_core::settings::{CursorSettings, WindowSettings};
use tb_render::{Frame, Image, Layer, RenderError, RenderStyle, Renderer};

fn draw(renderer: &mut Renderer, marks: String) -> Image {
    let mut grid = GridSnapshot::blank(GridSize::new(3, 3));
    let cell = grid.cell_mut(CellPos::new(1, 1)).expect("in the grid");
    cell.ch = 'a';
    cell.combining = Some(marks.into());
    renderer
        .render_to_image(&Frame {
            size: grid.size(),
            layers: &[Layer {
                view: Some(ViewId(1)),
                origin: CellPos::new(0, 0),
                grid: &grid,
                focused: false,
            }],
        })
        .expect("render")
}

#[test]
fn marks_past_the_limit_are_not_shaped() {
    let style = RenderStyle {
        theme: builtin::themes()[1].clone(),
        font_size: 14,
        cursor: CursorSettings::default(),
        window: WindowSettings::default(),
        reduced_motion: true,
    };
    let clock = Arc::new(ManualClock::default());
    let mut renderer = match Renderer::offscreen(PixelSize::default(), 2.0, style, clock) {
        Ok(renderer) => renderer,
        Err(RenderError::NoAdapter) => {
            assert!(
                !(cfg!(target_os = "linux") && std::env::var_os("CI").is_some()),
                "CI on Linux must have a graphics adapter"
            );
            let _ = writeln!(
                std::io::stderr(),
                "SKIPPED: no graphics adapter, a tb-render test did not run"
            );
            return;
        }
        Err(error) => panic!("renderer: {error}"),
    };
    let cell = renderer.cell_metrics();
    let size = PixelSize {
        width: 3 * cell.width,
        height: 3 * cell.height,
    };
    renderer.resize(size, 2.0);

    let many = "\u{301}".repeat(200);
    let without = draw(&mut renderer, many.clone());
    let with = draw(&mut renderer, format!("{many}\u{323}"));
    assert!(with == without, "the 201st mark was drawn");
    // A mark in reach of the limit is drawn.
    let below = draw(&mut renderer, "\u{323}".into());
    let plain = draw(&mut renderer, String::new());
    assert!(below != plain, "a single mark was not drawn");
}
