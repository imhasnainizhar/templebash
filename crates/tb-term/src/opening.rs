//! The block a view opens with, such as a start screen. The terminal draws it and the shell never
//! sees it. Until a command runs, a new size composes it again, above the lines the shell wrote.

use std::time::{Duration, Instant};

use alacritty_terminal::grid::{Dimensions, Row};
use alacritty_terminal::index::{Column, Line, Point};
use alacritty_terminal::term::TermMode;
use alacritty_terminal::term::cell::{Cell, Flags, Hyperlink};
use alacritty_terminal::vte;
use alacritty_terminal::vte::ansi::Color;
use tb_core::color::Rgb;
use tb_core::geom::GridSize;

use crate::View;

/// How long the size and the shell's output must be still before the block is composed again.
const SETTLE: Duration = Duration::from_millis(200);
/// Set on the first cell of each row of the block. It is not drawn or copied, it stays through
/// reflow, and whatever the shell writes over the row removes it.
const TAG: &str = "templebash:opening";

type Compose = Box<dyn FnMut(GridSize) -> Vec<u8> + Send>;

pub(crate) struct Opening {
    compose: Compose,
    /// The block had rows, so none left on the screen means that the user cleared it.
    drawn: bool,
    /// The size has changed since the block was first drawn.
    resized: bool,
    /// When a new size is to be drawn.
    due: Option<Instant>,
}

impl View {
    /// Draws the block that `compose` gives for the size of the view. Call it before the first
    /// [`Self::poll_events`].
    ///
    /// Not composed again on Windows: ConPTY places the cursor by row number, so rows must not
    /// move under it. [`Self::recolor_opening`] still works there.
    pub fn open_with(&mut self, compose: impl FnMut(GridSize) -> Vec<u8> + Send + 'static) {
        let mut compose: Compose = Box::new(compose);
        let bytes = compose(self.size());
        let drawn = self.draw_opening(&bytes);
        self.opening = Some(Opening {
            compose,
            drawn,
            resized: false,
            due: None,
        });
    }

    /// Gives the fixed colours of the opening block others, where it stands: each `(from, to)`.
    /// Does nothing once a command has run.
    pub fn recolor_opening(&mut self, colors: &[(Rgb, Rgb)]) {
        if self.opening.is_none() {
            return;
        }
        let grid = self.term.grid_mut();
        let mut inside = false;
        let mut wrapped = false;
        for line in -(grid.history_size() as i32)..grid.screen_lines() as i32 {
            let row = &mut grid[Line(line)];
            inside = tagged(row) || (inside && wrapped);
            wrapped = wraps(row);
            if !inside {
                continue;
            }
            for col in 0..grid.columns() {
                let cell = &mut grid[Line(line)][Column(col)];
                let Color::Spec(spec) = cell.fg else {
                    continue;
                };
                let was = Rgb {
                    r: spec.r,
                    g: spec.g,
                    b: spec.b,
                };
                if let Some(&(_, to)) = colors.iter().find(|(from, _)| *from == was) {
                    cell.fg = Color::Spec(vte::ansi::Rgb {
                        r: to.r,
                        g: to.g,
                        b: to.b,
                    });
                }
            }
        }
    }

    /// True while no command has run since the view opened with its block.
    pub fn has_opening(&self) -> bool {
        self.opening.is_some()
    }

    /// Draws another block in place of the one the view opened with, at once. Does nothing once a
    /// command has run, and never on Windows.
    pub fn reopen_with(&mut self, compose: impl FnMut(GridSize) -> Vec<u8> + Send + 'static) {
        if cfg!(windows) {
            return;
        }
        if let Some(opening) = &mut self.opening {
            opening.compose = Box::new(compose);
            self.redraw_opening();
        }
    }

    pub(crate) fn size(&self) -> GridSize {
        let grid = self.term.grid();
        GridSize::new(grid.columns() as u16, grid.screen_lines() as u16)
    }

    pub(crate) fn opening_resized(&mut self) {
        if cfg!(windows) {
            return;
        }
        if let Some(opening) = &mut self.opening {
            opening.resized = true;
            opening.due = Some(Instant::now() + SETTLE);
            if let Ok(mut deadline) = self.pty.shared.settle_deadline.lock() {
                *deadline = opening.due;
            }
        }
    }

    /// Call when the shell has marked a prompt. After a size change that can be the shell drawing
    /// its prompt again, later than the block was composed, so compose once more.
    pub(crate) fn prompt_marked(&mut self) {
        if self.opening.as_ref().is_some_and(|o| o.resized) {
            self.opening_resized();
        }
    }

    /// Call at the end of a poll; `drew` says that the shell is still writing. True when the block
    /// was drawn again.
    pub(crate) fn settle_opening(&mut self, drew: bool) -> bool {
        let Some(opening) = &mut self.opening else {
            return false;
        };
        let Some(due) = opening.due else {
            return false;
        };
        let now = Instant::now();
        if drew {
            opening.due = Some(now + SETTLE);
        } else if due <= now {
            opening.due = None;
            return self.redraw_opening();
        }
        if let Ok(mut deadline) = self.pty.shared.settle_deadline.lock() {
            *deadline = opening.due;
        }
        false
    }

    /// Draws at the cursor and tags the rows it took.
    fn draw_opening(&mut self, bytes: &[u8]) -> bool {
        self.feed_output(bytes);
        let grid = self.term.grid_mut();
        let top = -(grid.history_size() as i32);
        let end = grid.cursor.point.line.0;
        for line in top..end {
            let tag = Hyperlink::new(Some(TAG), TAG.to_owned());
            grid[Line(line)][Column(0)].set_hyperlink(Some(tag));
        }
        end > top
    }

    /// Replaces the block and keeps every line below it, with the cursor where it was among them.
    /// The shell moves only relative to its cursor, so it does not notice.
    fn redraw_opening(&mut self) -> bool {
        if self.term.mode().contains(TermMode::ALT_SCREEN) || self.pty.other_program_in_front() {
            return false;
        }
        let size = self.size();
        let Some(opening) = &mut self.opening else {
            return false;
        };
        let bytes = (opening.compose)(size);
        let drawn = opening.drawn;
        // Nothing there and nothing to draw: the rows stay where they are.
        if bytes.is_empty() && !drawn {
            return false;
        }

        let grid = self.term.grid();
        let top = -(grid.history_size() as i32);
        let bottom = grid.screen_lines() as i32;
        let mut after = top;
        let mut inside = false;
        for line in top..bottom {
            // A row that reflow wrapped carries its tag on its first line only.
            inside = tagged(&grid[Line(line)]) || (inside && wraps(&grid[Line(line - 1)]));
            if inside {
                after = line + 1;
            }
        }
        let cursor = grid.cursor.point;
        // Off the screen because the user cleared it (Ctrl+L), or the shell has moved up into it:
        // leave everything as it is.
        if (drawn && after <= 0) || cursor.line.0 < after {
            return false;
        }
        let last = (cursor.line.0..bottom)
            .rev()
            .find(|&line| !grid[Line(line)].is_clear())
            .unwrap_or(cursor.line.0);
        let mut rest: Vec<Row<Cell>> = (after..=last)
            .map(|line| grid[Line(line)].clone())
            .collect();
        let marked = self.prompt.start.0.cast_signed() - grid.history_size().cast_signed();
        if let Ok(prompt) = usize::try_from(marked - after as isize) {
            drop_stale(&mut rest, prompt);
        }
        let below_cursor = last - cursor.line.0;
        let was = self.cursor_in_history().0;

        let grid = self.term.grid_mut();
        let pen = std::mem::take(&mut grid.cursor.template);
        let needs_wrap = std::mem::take(&mut grid.cursor.input_needs_wrap);
        grid.clear_history();
        grid.reset_region(..);
        grid.cursor.point = Point::new(Line(0), Column(0));
        let drawn = self.draw_opening(&bytes);
        for (i, row) in rest.into_iter().enumerate() {
            if i > 0 {
                self.feed_output(b"\r\n");
            }
            let grid = self.term.grid_mut();
            let line = grid.cursor.point.line;
            grid[line] = row;
        }
        let grid = self.term.grid_mut();
        grid.cursor.point = Point::new(grid.cursor.point.line - below_cursor, cursor.column);
        grid.cursor.input_needs_wrap = needs_wrap;
        grid.cursor.template = pen;

        let moved = self.cursor_in_history().0.cast_signed() - was.cast_signed();
        self.prompt.start.0 = self.prompt.start.0.saturating_add_signed(moved);
        self.term.selection = None;
        if let Some(opening) = &mut self.opening {
            opening.drawn = drawn;
        }
        true
    }
}

/// A line that starts to wrap in a narrower view is redrawn by the shell further down, which
/// leaves the first rows of the old copy above it. `rest[prompt]` is the row the shell marked as its
/// prompt's; the rows above it that repeat what follows are that copy.
fn drop_stale(rest: &mut Vec<Row<Cell>>, prompt: usize) {
    let text = |row: &Row<Cell>| row.into_iter().map(|cell| cell.c).collect::<String>();
    let stale = (1..=prompt.min(rest.len().saturating_sub(prompt)))
        .rev()
        .find(|&k| {
            (prompt - k..prompt).all(|i| wraps(&rest[i]) && text(&rest[i]) == text(&rest[i + k]))
        });
    if let Some(k) = stale {
        rest.drain(prompt - k..prompt);
    }
}

fn tagged(row: &Row<Cell>) -> bool {
    row[Column(0)].hyperlink().is_some_and(|h| h.uri() == TAG)
}

fn wraps(row: &Row<Cell>) -> bool {
    row.into_iter()
        .next_back()
        .is_some_and(|cell| cell.flags.contains(Flags::WRAPLINE))
}
