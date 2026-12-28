//! Cursor motion: blink, glide and trail, with the values of the approved preview. All time comes
//! from the caller's clock.

use std::collections::HashMap;
use std::time::Duration;

use tb_core::geom::{CellPos, GridSize};
use tb_core::id::ViewId;

/// `transition: transform calc(120ms / speed) cubic-bezier(.2,.9,.25,1)`
const GLIDE: f32 = 0.120;
const GLIDE_CURVE: [f32; 4] = [0.2, 0.9, 0.25, 1.0];
/// The trail fades from .42 to nothing in 460ms / speed, `ease-out`.
const TRAIL: f32 = 0.460;
const TRAIL_OPACITY: f32 = 0.42;
const TRAIL_CURVE: [f32; 4] = [0.0, 0.0, 0.58, 1.0];
/// Blink of 1.2s / speed: `0%,45%{opacity:1} 65%,90%{opacity:.05} 100%{opacity:1}`, `ease-in-out`.
const BLINK: f32 = 1.2;
const DARK: f32 = 0.05;
const BLINK_CURVE: [f32; 4] = [0.42, 0.0, 0.58, 1.0];

const FRAME: Duration = Duration::from_millis(16);

/// Which motions are on for the focused cursor.
#[derive(Debug, Clone, Copy)]
pub struct Motion {
    pub blink: bool,
    pub glide: bool,
    pub trail: bool,
    pub speed: f32,
}

/// What a cursor is, this frame.
#[derive(Debug, Clone, Copy)]
pub struct Target {
    pub pos: CellPos,
    pub grid: GridSize,
    pub scroll: usize,
}

/// A layer's cursor: by view, or by layer number for chrome.
pub type Id = (Option<ViewId>, usize);

/// A fading span of one row, from column `from` to column `to`, both included.
#[derive(Debug, Clone, Copy)]
pub struct Trail {
    pub row: u16,
    pub from: u16,
    pub to: u16,
    pub opacity: f32,
    start: Duration,
}

/// What to draw.
pub struct Pose {
    /// Column and row, between cells while gliding.
    pub at: (f32, f32),
    pub opacity: f32,
    pub trails: Vec<Trail>,
    /// When the picture changes next. `None` when it stays as it is.
    pub next: Option<Duration>,
}

#[derive(Debug)]
struct State {
    pos: CellPos,
    grid: GridSize,
    scroll: usize,
    /// The blink starts over here.
    moved: Duration,
    glide: Option<(f32, f32)>,
    trails: Vec<Trail>,
    seen: bool,
}

#[derive(Debug, Default)]
pub struct Animator {
    states: HashMap<Id, State>,
}

impl Animator {
    /// Call before a frame.
    pub fn begin(&mut self) {
        for state in self.states.values_mut() {
            state.seen = false;
        }
    }

    /// Call after a frame: a cursor that was not drawn starts fresh next time.
    pub fn end(&mut self) {
        self.states.retain(|_, state| state.seen);
    }

    /// Follows the cursor and returns what to draw. `motion` is `None` for a layer without focus.
    pub fn pose(&mut self, id: Id, target: Target, motion: Option<Motion>, now: Duration) -> Pose {
        let fresh = || State {
            pos: target.pos,
            grid: target.grid,
            scroll: target.scroll,
            moved: now,
            glide: None,
            trails: Vec::new(),
            seen: true,
        };
        let state = self.states.entry(id).or_insert_with(fresh);
        if state.grid != target.grid || state.scroll != target.scroll {
            *state = fresh();
        }
        state.seen = true;

        let speed = motion.map_or(1.0, |m| clamp_speed(m.speed));
        let glide_time = Duration::from_secs_f32(GLIDE / speed);
        // Chrome has no identity between frames, so it does not travel.
        let travels = motion.filter(|_| id.0.is_some());
        if state.pos != target.pos {
            if travels.is_some_and(|m| m.glide) {
                state.glide = Some(position(state, now, glide_time));
            } else {
                state.glide = None;
            }
            if travels.is_some_and(|m| m.trail) && state.pos.row == target.pos.row {
                state.trails.push(Trail {
                    row: target.pos.row,
                    from: state.pos.col.min(target.pos.col),
                    to: state.pos.col.max(target.pos.col),
                    opacity: TRAIL_OPACITY,
                    start: now,
                });
            }
            state.pos = target.pos;
            state.moved = now;
        }
        if motion.is_none() {
            state.glide = None;
            state.trails.clear();
        }

        let at = position(state, now, glide_time);
        let mut next = None;
        if state.glide.is_some() {
            if now.saturating_sub(state.moved) < glide_time {
                next = Some(FRAME);
            } else {
                state.glide = None;
            }
        }

        let trail_time = TRAIL / speed;
        state
            .trails
            .retain(|t| now.saturating_sub(t.start).as_secs_f32() < trail_time);
        let trails: Vec<Trail> = state
            .trails
            .iter()
            .map(|t| {
                let done = now.saturating_sub(t.start).as_secs_f32() / trail_time;
                Trail {
                    opacity: TRAIL_OPACITY * (1.0 - bezier(TRAIL_CURVE, done)),
                    ..*t
                }
            })
            .collect();
        if !trails.is_empty() {
            next = Some(FRAME);
        }

        let mut opacity = 1.0;
        if motion.is_some_and(|m| m.blink) {
            let (value, change) = blink(now.saturating_sub(state.moved), BLINK / speed);
            opacity = value;
            next = Some(next.map_or(change, |n: Duration| n.min(change)));
        }
        Pose {
            at,
            opacity,
            trails,
            next,
        }
    }
}

fn clamp_speed(speed: f32) -> f32 {
    if speed.is_finite() {
        speed.clamp(0.5, 2.0)
    } else {
        1.0
    }
}

/// Where the cursor is drawn now.
fn position(state: &State, now: Duration, glide_time: Duration) -> (f32, f32) {
    let to = (f32::from(state.pos.col), f32::from(state.pos.row));
    match state.glide {
        Some(from) => {
            let done = now.saturating_sub(state.moved).as_secs_f32() / glide_time.as_secs_f32();
            let k = bezier(GLIDE_CURVE, done);
            (from.0 + (to.0 - from.0) * k, from.1 + (to.1 - from.1) * k)
        }
        None => to,
    }
}

/// Opacity `since` the blink started, and the time until it changes.
fn blink(since: Duration, period: f32) -> (f32, Duration) {
    let phase = (since.as_secs_f64() % f64::from(period)) as f32 / period;
    let hold = |end: f32| Duration::from_secs_f32(((end - phase) * period).max(0.001));
    let fade = |from: f32, to: f32, start: f32, end: f32| {
        from + (to - from) * bezier(BLINK_CURVE, (phase - start) / (end - start))
    };
    match phase {
        p if p < 0.45 => (1.0, hold(0.45)),
        p if p < 0.65 => (fade(1.0, DARK, 0.45, 0.65), FRAME),
        p if p < 0.90 => (DARK, hold(0.90)),
        _ => (fade(DARK, 1.0, 0.90, 1.0), FRAME),
    }
}

/// CSS `cubic-bezier(x1, y1, x2, y2)` at time `t` from 0 to 1.
fn bezier([x1, y1, x2, y2]: [f32; 4], t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let at = |a: f32, b: f32, u: f32| {
        let v = 1.0 - u;
        3.0 * v * v * u * a + 3.0 * v * u * u * b + u * u * u
    };
    let (mut low, mut high) = (0.0, 1.0);
    for _ in 0..24 {
        let mid = (low + high) / 2.0;
        if at(x1, x2, mid) < t {
            low = mid;
        } else {
            high = mid;
        }
    }
    at(y1, y2, (low + high) / 2.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    // An offscreen frame cannot show when the next redraw is due, so this asks the animator.
    #[test]
    fn a_cursor_at_rest_asks_for_no_redraw() {
        let mut cursors = Animator::default();
        let motion = Motion {
            blink: false,
            glide: true,
            trail: true,
            speed: 1.0,
        };
        let target = |col| Target {
            pos: CellPos::new(col, 0),
            grid: GridSize::new(20, 1),
            scroll: 0,
        };
        let id = (Some(ViewId(1)), 0);
        let mut next = |col, at| {
            cursors
                .pose(id, target(col), Some(motion), Duration::from_millis(at))
                .next
        };
        assert_eq!(next(2, 0), None);
        assert!(next(12, 10).is_some(), "a glide needs frames");
        assert_eq!(next(12, 1000), None, "redraws after the motion ended");
    }
}
