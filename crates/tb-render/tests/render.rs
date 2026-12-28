//! What a picture of the grid must show, checked by properties: drivers differ too much for
//! golden images.

use std::cell::OnceCell;
use std::io::Write;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use tb_core::builtin;
use tb_core::clock::ManualClock;
use tb_core::color::Rgb;
use tb_core::geom::{CellPos, GridSize, PixelSize};
use tb_core::grid::{Attrs, CellColor, CellWidth, CursorState, GridSnapshot};
use tb_core::id::ViewId;
use tb_core::settings::{CursorSettings, WindowSettings};
use tb_render::{Frame, Image, Layer, RenderError, RenderStyle, Renderer};

fn style() -> RenderStyle {
    RenderStyle {
        theme: builtin::themes()[1].clone(),
        font_size: 14,
        cursor: CursorSettings::default(),
        window: WindowSettings::default(),
        reduced_motion: false,
    }
}

/// One test at a time on the GPU until its thread ends: the Vulkan loader can segfault when one
/// thread uses a device while another destroys one.
fn take_gpu() {
    static GPU: Mutex<()> = Mutex::new(());
    thread_local!(static HELD: OnceCell<MutexGuard<'static, ()>> = const { OnceCell::new() });
    HELD.with(|held| {
        held.get_or_init(|| GPU.lock().unwrap_or_else(PoisonError::into_inner));
    });
}

/// A renderer sized for `grid`, or `None`, said out loud, on a machine with no adapter.
fn renderer(
    grid: GridSize,
    scale: f64,
    style: RenderStyle,
) -> Option<(Renderer, Arc<ManualClock>)> {
    take_gpu();
    let clock = Arc::new(ManualClock::default());
    let empty = PixelSize::default();
    let mut renderer = match Renderer::offscreen(empty, scale, style, clock.clone()) {
        Ok(renderer) => renderer,
        Err(RenderError::NoAdapter) => {
            assert!(
                !(cfg!(target_os = "linux") && std::env::var_os("CI").is_some()),
                "CI on Linux must have a graphics adapter"
            );
            // Written past the test harness, which would swallow `eprintln!`.
            let _ = writeln!(
                std::io::stderr(),
                "SKIPPED: no graphics adapter, a tb-render test did not run"
            );
            return None;
        }
        Err(error) => panic!("renderer: {error}"),
    };
    let cell = renderer.cell_metrics();
    renderer.resize(
        PixelSize {
            width: u32::from(grid.cols) * cell.width,
            height: u32::from(grid.rows) * cell.height,
        },
        scale,
    );
    Some((renderer, clock))
}

fn draw(renderer: &mut Renderer, grid: &GridSnapshot) -> Image {
    renderer
        .render_to_image(&Frame {
            size: grid.size(),
            layers: &[Layer {
                view: Some(ViewId(1)),
                origin: CellPos::new(0, 0),
                grid,
                focused: true,
            }],
        })
        .expect("render")
}

fn pixel(image: &Image, x: u32, y: u32) -> [u8; 4] {
    let at = (y * image.size.width + x) as usize * 4;
    image.rgba[at..at + 4].try_into().expect("four bytes")
}

fn put(grid: &mut GridSnapshot, col: u16, row: u16, ch: char) {
    grid.cell_mut(CellPos::new(col, row))
        .expect("in the grid")
        .ch = ch;
}

#[test]
fn joined_box_lines_have_no_gap_at_a_fractional_scale() {
    const SIZE: GridSize = GridSize::new(6, 4);
    let Some((mut renderer, _)) = renderer(SIZE, 1.25, style()) else {
        return;
    };
    let cell = renderer.cell_metrics();
    for chars in ["┌┐└┘─│", "╭╮╰╯─│", "┏┓┗┛━┃", "╔╗╚╝═║"]
    {
        let c: Vec<char> = chars.chars().collect();
        let mut grid = GridSnapshot::blank(SIZE);
        for col in 1..5 {
            put(&mut grid, col, 0, c[4]);
            put(&mut grid, col, 3, c[4]);
        }
        for row in 1..3 {
            put(&mut grid, 0, row, c[5]);
            put(&mut grid, 5, row, c[5]);
        }
        for (col, row, ch) in [(0, 0, c[0]), (5, 0, c[1]), (0, 3, c[2]), (5, 3, c[3])] {
            put(&mut grid, col, row, ch);
        }
        let image = draw(&mut renderer, &grid);
        let background = pixel(&image, image.size.width / 2, image.size.height / 2);
        let ink = |x, y| pixel(&image, x, y) != background;

        // Every pixel row of the top line, from inside one corner to inside the other.
        let rows: Vec<u32> = (0..cell.height)
            .filter(|&y| ink(2 * cell.width, y))
            .collect();
        assert!(!rows.is_empty(), "{chars}: no top line");
        for y in rows {
            for x in cell.width - 1..=5 * cell.width {
                assert!(ink(x, y), "{chars}: gap in the top line at {x},{y}");
            }
        }
        let columns: Vec<u32> = (0..cell.width)
            .filter(|&x| ink(x, cell.height + cell.height / 2))
            .collect();
        assert!(!columns.is_empty(), "{chars}: no left line");
        for x in columns {
            for y in cell.height - 1..=3 * cell.height {
                assert!(ink(x, y), "{chars}: gap in the left line at {x},{y}");
            }
        }
    }
}

#[test]
fn a_wide_character_is_not_cut_by_its_second_cell() {
    const SIZE: GridSize = GridSize::new(2, 1);
    let Some((mut renderer, _)) = renderer(SIZE, 2.0, style()) else {
        return;
    };
    let cell = renderer.cell_metrics();
    let mut grid = GridSnapshot::blank(SIZE);
    for (col, width) in [(0, CellWidth::Wide), (1, CellWidth::Spacer)] {
        let c = grid.cell_mut(CellPos::new(col, 0)).expect("in the grid");
        c.width = width;
        c.bg = CellColor::Indexed(4);
    }
    // Centred over both cells, so its strokes are on both sides of the border between them.
    put(&mut grid, 0, 0, 'M');
    let image = draw(&mut renderer, &grid);
    let background = pixel(&image, 0, 0);
    let inked = |from: u32| {
        (from..from + cell.width)
            .flat_map(|x| (0..cell.height).map(move |y| (x, y)))
            .filter(|&(x, y)| pixel(&image, x, y) != background)
            .count()
    };
    let (left, right) = (inked(0), inked(cell.width));
    assert!(left > 0 && right > left / 2, "left {left}, right {right}");
}

#[test]
fn a_full_glyph_atlas_drops_no_text() {
    // Far more large glyphs than one atlas page holds, and than are kept between frames.
    const SIZE: GridSize = GridSize::new(40, 28);
    let Some((mut renderer, _)) = renderer(SIZE, 7.0, style()) else {
        return;
    };
    let cell = renderer.cell_metrics();
    let chars: Vec<char> = ('!'..='~').chain('À'..='ž').collect();
    let styles = [
        Attrs::empty(),
        Attrs::BOLD,
        Attrs::ITALIC,
        Attrs::BOLD | Attrs::ITALIC,
    ];
    let mut grid = GridSnapshot::blank(SIZE);
    let mut cells = 0;
    for (attrs, &ch) in styles
        .iter()
        .flat_map(|a| chars.iter().map(move |c| (a, c)))
    {
        if cells == SIZE.cells() {
            break;
        }
        let at = CellPos::new(
            u16::try_from(cells % 40).expect("a column"),
            u16::try_from(cells / 40).expect("a row"),
        );
        let c = grid.cell_mut(at).expect("in the grid");
        (c.ch, c.attrs) = (ch, *attrs);
        cells += 1;
    }
    assert_eq!(cells, SIZE.cells());
    let first = draw(&mut renderer, &grid);
    let background = pixel(&first, 0, 0);
    for i in 0..u32::from(SIZE.cols) * u32::from(SIZE.rows) {
        let (left, top) = (i % 40 * cell.width, i / 40 * cell.height);
        let drawn = (left..left + cell.width)
            .any(|x| (top..top + cell.height).any(|y| pixel(&first, x, y) != background));
        assert!(drawn, "cell {i} is empty");
    }
    // The next frame starts from an emptied atlas and must look the same.
    assert!(
        draw(&mut renderer, &grid) == first,
        "the second frame differs"
    );
}

#[test]
fn reduced_motion_stops_blink_glide_and_trail() {
    const SIZE: GridSize = GridSize::new(20, 1);
    let cursor_at = |col| {
        let mut grid = GridSnapshot::blank(SIZE);
        grid.cursor = CursorState {
            pos: CellPos::new(col, 0),
            visible: true,
            shape: None,
            blink: None,
        };
        grid
    };
    // The picture just after a move and one in the dark part of the blink.
    let pictures = |reduced_motion| {
        let (mut renderer, clock) = renderer(
            SIZE,
            1.0,
            RenderStyle {
                reduced_motion,
                ..style()
            },
        )?;
        draw(&mut renderer, &cursor_at(2));
        clock.advance(Duration::from_millis(10));
        let moved = draw(&mut renderer, &cursor_at(12));
        clock.advance(Duration::from_millis(900));
        Some((moved, draw(&mut renderer, &cursor_at(12))))
    };
    let (Some(still), Some(moving)) = (pictures(true), pictures(false)) else {
        return;
    };
    let cell_width = still.0.size.width / 20;
    let cursor = builtin::themes()[1].colors.cursor;
    let at = |image: &Image, col: u32| pixel(image, col * cell_width + 1, 1);
    let solid = [cursor.r, cursor.g, cursor.b, 255];
    assert_eq!(at(&still.0, 12), solid, "it did not jump to the new cell");
    assert_ne!(at(&still.0, 7), solid, "a trail was left");
    assert!(still.0 == still.1, "something still moves");
    assert_ne!(at(&moving.0, 12), solid, "no glide with motion on");
    assert_ne!(at(&moving.1, 12), solid, "no blink with motion on");
}

#[test]
fn keeping_text_readable_limits_transparency() {
    const SIZE: GridSize = GridSize::new(4, 1);
    let background = |keep_text_readable| {
        let window = WindowSettings {
            transparency: 100,
            keep_text_readable,
            ..WindowSettings::default()
        };
        let (mut renderer, _) = renderer(SIZE, 1.0, RenderStyle { window, ..style() })?;
        Some(pixel(
            &draw(&mut renderer, &GridSnapshot::blank(SIZE)),
            0,
            0,
        ))
    };
    let (Some(kept), Some(free)) = (background(true), background(false)) else {
        return;
    };
    assert_eq!(free[3], 0, "the limit applies although it is off");
    // Over a white desktop, the worst case for a dark theme.
    let [r, g, b, a] = kept.map(u32::from);
    let over_white = |c: u32| u8::try_from((c * a + 255 * (255 - a)) / 255).expect("a channel");
    let seen = Rgb {
        r: over_white(r),
        g: over_white(g),
        b: over_white(b),
    };
    let dim = builtin::themes()[1].colors.dim;
    assert!(dim.contrast_ratio(seen) >= 4.5, "dim text on {seen}");
}

#[test]
fn a_window_of_size_zero_draws_nothing_and_recovers() {
    const SIZE: GridSize = GridSize::new(4, 2);
    let Some((mut renderer, _)) = renderer(SIZE, 1.0, style()) else {
        return;
    };
    let grid = GridSnapshot::blank(SIZE);
    let full = draw(&mut renderer, &grid);
    renderer.resize(PixelSize::default(), 1.0);
    assert_eq!(renderer.grid_size(), GridSize::new(0, 0));
    assert!(draw(&mut renderer, &grid).rgba.is_empty());
    renderer.resize(full.size, 1.0);
    assert!(draw(&mut renderer, &grid) == full);
}
