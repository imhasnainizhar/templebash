use tb_core::action::Direction;
use tb_core::geom::{CellPos, CellRect, GridSize};
use tb_core::id::ViewId;
use tb_panes::{Closed, MIN_VIEW, PaneError, SplitDirection, Workspace};

const AREA: GridSize = GridSize::new(100, 30);

fn view(n: u64) -> ViewId {
    ViewId(n)
}

fn outer(workspace: &Workspace, n: u64) -> CellRect {
    let layout = workspace.layout();
    let pane = layout.panes.iter().find(|p| p.view == view(n));
    pane.expect("the view is on screen").outer
}

/// Views 1 | 2 over 3, side by side.
fn three() -> Workspace {
    let mut workspace = Workspace::new(view(1), AREA);
    workspace
        .split(view(1), SplitDirection::Right, view(2))
        .unwrap();
    workspace
        .split(view(2), SplitDirection::Down, view(3))
        .unwrap();
    workspace
}

/// Each cell of the area belongs to exactly one view, and no view is under the minimum.
fn assert_tiles(workspace: &Workspace, area: GridSize) {
    let layout = workspace.layout();
    for row in 0..area.rows {
        for col in 0..area.cols {
            let holders = layout.panes.iter().filter(|p| {
                let r = p.outer;
                (r.origin.col..r.origin.col + r.size.cols).contains(&col)
                    && (r.origin.row..r.origin.row + r.size.rows).contains(&row)
            });
            assert_eq!(holders.count(), 1, "cell {col},{row}: {layout:?}");
        }
    }
    for pane in &layout.panes {
        let size = pane.inner.size;
        assert!(
            size.cols >= MIN_VIEW.cols && size.rows >= MIN_VIEW.rows,
            "{pane:?}"
        );
    }
}

// Bug: rounding leaves a gap or an overlap after splits and drags; a drag to the edge squeezes a
// view under 20 by 4 (BH-term-04).
#[test]
fn dragged_dividers_keep_the_area_tiled_and_every_view_usable() {
    let mut workspace = three();
    assert_tiles(&workspace, AREA);
    for index in 0..2 {
        for to in [CellPos::new(0, 0), CellPos::new(99, 29)] {
            let divider = workspace.layout().dividers[index].id;
            workspace.drag_divider(divider, to);
            assert_tiles(&workspace, AREA);
        }
    }
}

// Bug: a split that cannot fit is made anyway, or leaves a half-made tree behind.
#[test]
fn a_split_without_room_is_refused_and_changes_nothing() {
    let mut workspace = three();
    let before = workspace.layout();
    // The left view, 50 columns, splits once; its 25 column half cannot hold two of 24.
    let refused = workspace
        .split(view(1), SplitDirection::Right, view(4))
        .and_then(|()| workspace.split(view(4), SplitDirection::Right, view(5)));
    assert_eq!(refused, Err(PaneError::TooSmall));
    workspace.close(view(4)).unwrap();
    assert_eq!(workspace.layout().panes, before.panes);
}

// Bug: closing the middle view moves every view, or leaves its space empty.
#[test]
fn the_neighbour_takes_the_space_of_a_closed_view() {
    let mut workspace = three();
    let (left, top, bottom) = (
        outer(&workspace, 1),
        outer(&workspace, 2),
        outer(&workspace, 3),
    );
    workspace.focus(view(2)).unwrap();
    assert_eq!(workspace.close(view(2)), Ok(Closed::Focus(view(3))));
    assert_eq!(outer(&workspace, 1), left);
    let taken = outer(&workspace, 3);
    assert_eq!(taken.origin, top.origin);
    assert_eq!(taken.size.rows, top.size.rows + bottom.size.rows);
    assert_tiles(&workspace, AREA);
}

// Bug: shrinking the window and growing it again forgets where the user put the dividers.
#[test]
fn the_window_keeps_proportions_through_a_resize() {
    let mut workspace = three();
    let divider = workspace.layout().dividers[0].id;
    workspace.drag_divider(divider, CellPos::new(69, 0));
    let chosen = workspace.layout();
    assert_eq!(outer(&workspace, 1).size.cols, 70);

    workspace.resize(GridSize::new(200, 60));
    assert_eq!(outer(&workspace, 1).size.cols, 140);
    workspace.resize(GridSize::new(30, 8));
    workspace.resize(AREA);
    assert_eq!(workspace.layout(), chosen);
}

// Bug: an arrow key focuses a view that is not on that side.
#[test]
fn arrows_move_to_the_view_on_that_side() {
    let mut workspace = three();
    assert!(!workspace.focus_towards(Direction::Right));
    assert!(workspace.focus_towards(Direction::Up));
    assert_eq!(workspace.focused(), view(2));
    assert!(workspace.focus_towards(Direction::Left));
    assert_eq!(workspace.focused(), view(1));
    assert!(!workspace.focus_towards(Direction::Up));
}
