//! Cursor motion: blink, glide and trail, with the values of the approved preview. All time comes
//! from the caller's clock.

use std::collections::HashMap;
use std::time::Duration;

use tb_core::geom::{CellPos, GridSize};
use tb_core::id::ViewId;
use tb_core::settings::{MAX_CURSOR_SPEED, MIN_CURSOR_SPEED};

/// `transition: transform calc(120ms / speed) cubic-bezier(.2,.9,.25,1)`
const GLIDE: f32 = 0.120;
const GLIDE_CURVE: [f32; 4] = [0.2, 0.9, 0.25, 1.0];
/// The trail fades from .42 to nothing in 460ms / speed, `ease-out`.
const TRAIL: f32 = 0.460;
const TRAIL_OPACITY: f32 = 0.42;
const TRAIL_CURVE: [f32; 4] = [0.0, 0.0, 0.58, 1.0];
/// Blink of 1.2s / speed: `0%,45%{opacity:1} 65%,90%{opacity:.05} 100%{opacity:1}`, `ease-in-out`.
/// The fades are a few steps, because every change redraws the whole window.
const BLINK: f32 = 1.2;
/// Opacity from each point of the period, in thousandths of it, until the next.
const BLINK_STEPS: [(u32, f32); 6] = [
    (0, 1.0),
    (483, 0.79),
    (550, 0.26),
    (617, 0.05),
    (925, 0.53),
    (975, 1.0),
];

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
            let (value, change) = blink(
                now.saturating_sub(state.moved),
                Duration::from_secs_f32(BLINK / speed),
            );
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
        speed.clamp(MIN_CURSOR_SPEED, MAX_CURSOR_SPEED)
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
fn blink(since: Duration, period: Duration) -> (f32, Duration) {
    let period = period.as_nanos();
    let into = since.as_nanos() % period;
    let at = |step: usize| period * u128::from(BLINK_STEPS[step].0) / 1000;
    let step = (0..BLINK_STEPS.len())
        .rfind(|&step| at(step) <= into)
        .unwrap_or(0);
    let opacity = BLINK_STEPS[step].1;
    // The last step and the first are the same opacity, so the change after it is in the next period.
    let change = if step + 1 < BLINK_STEPS.len() {
        at(step + 1)
    } else {
        period + at(1)
    };
    (opacity, Duration::from_nanos((change - into) as u64))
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

    #[test]
    fn an_idle_blink_asks_for_no_redraw_before_the_next_visible_change() {
        let mut cursors = Animator::default();
        let motion = Motion {
            blink: true,
            glide: true,
            trail: true,
            speed: 1.0,
        };
        let target = Target {
            pos: CellPos::new(2, 0),
            grid: GridSize::new(20, 1),
            scroll: 0,
        };
        let id = (Some(ViewId(1)), 0);
        let mut pose = |at| cursors.pose(id, target, Some(motion), at);
        let (mut now, mut redraws) = (Duration::ZERO, 0);
        // Ten periods of 1.2s.
        while now < Duration::from_secs(12) {
            let shown = pose(now);
            let wait = shown.next.expect("a blink has a next change");
            let before = pose(now + wait - Duration::from_nanos(1));
            assert_eq!(before.opacity, shown.opacity, "changed unasked at {now:?}");
            now += wait;
            assert_ne!(
                pose(now).opacity,
                shown.opacity,
                "redraw for nothing at {now:?}"
            );
            redraws += 1;
        }
        assert!(redraws <= 60, "{redraws} redraws in ten periods");
    }
}
