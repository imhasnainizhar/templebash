//! Moving art on the start screen: when its next frame is due, and playing it in the view that has it.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use tb_core::id::ViewId;
use tb_core::settings::Settings;
use tb_core::start::{self, CommandValues};
use tb_core::template::Field;

use crate::terminal::{Session, Terminal};

/// What the composer of the start screen is told between two layouts of it.
#[derive(Default)]
pub(super) struct Shared {
    /// Milliseconds that the art has run.
    pub(super) time: AtomicU64,
    /// It is drawn again where it stands, so the layout it has stays.
    pub(super) in_place: AtomicBool,
    /// The newest of the values that change.
    pub(super) live: Mutex<HashMap<Field, String>>,
    /// What the lines with a command show.
    pub(super) commands: Mutex<CommandValues>,
    /// What the boxes said when the start screen was last laid out.
    pub(super) laid: Mutex<Readings>,
}

/// What the fields and the commands of the boxes say.
pub type Readings = (HashMap<Field, String>, CommandValues);

pub(super) fn lock<T>(value: &Mutex<T>) -> MutexGuard<'_, T> {
    value.lock().unwrap_or_else(PoisonError::into_inner)
}

pub struct Motion {
    pub(super) shared: Arc<Shared>,
    since: Instant,
    /// How long a frame shows. `None` when nothing on the start screen can move.
    every: Option<Duration>,
    /// The user and the system want motion.
    on: bool,
    due: Option<Instant>,
}

impl Default for Motion {
    fn default() -> Self {
        Self {
            shared: Arc::default(),
            since: Instant::now(),
            every: None,
            on: false,
            due: None,
        }
    }
}

impl Motion {
    /// Takes the pace of the art that the start screen of `settings` can show, at any size.
    pub(super) fn follow(&mut self, settings: &Settings) {
        self.every = pace(settings);
        self.due = None;
    }
}

fn pace(settings: &Settings) -> Option<Duration> {
    let template = settings.find_template(&settings.template)?;
    let theme = settings.find_theme(&settings.theme)?;
    let frame = start::pace(template, &theme.art, &settings.own_art)?;
    Some(Duration::from_millis(frame.into()))
}

impl Terminal {
    /// Whether moving art moves. Stopped, it stays at the frame it shows.
    pub fn set_start_motion(&mut self, on: bool) {
        self.start_motion.on = on;
    }

    /// Shows the next frame of moving art if it is due. Returns when to call again: `None` while
    /// there is nothing to play or it is out of sight, until something else happens in the window.
    pub fn play_start_screen(&mut self, now: Instant) -> Option<Instant> {
        let motion = &mut self.start_motion;
        let every = motion.every.filter(|_| motion.on)?;
        if let Some(due) = motion.due.filter(|due| *due > now) {
            return Some(due);
        }
        motion.due = None;
        let ran = now.saturating_duration_since(motion.since).as_millis() as u64;
        motion.shared.time.store(ran, Ordering::Relaxed);

        let playing = self.play_openings().is_some();
        let every_ms = every.as_millis() as u64;
        let next = Duration::from_millis((ran / every_ms + 1) * every_ms);
        self.start_motion.due = playing.then(|| self.start_motion.since + next);
        self.start_motion.due
    }

    /// Draws the start screen in sight again where it stands. Returns the view that has it: `None`
    /// when no view of the tab in front shows it.
    pub(super) fn play_openings(&mut self) -> Option<ViewId> {
        let views = self.tabs.views(self.tabs.panes.active_tab());
        let mut shown = None;
        self.start_motion
            .shared
            .in_place
            .store(true, Ordering::Relaxed);
        for id in views {
            // A plugin or MCP screen stands in front of the shell.
            if self.screen_of(id).is_some() {
                continue;
            }
            let session = self.tabs.sessions.get_mut(&id);
            if let Some(changed) = session
                .and_then(Session::view_mut)
                .and_then(|view| view.play_opening())
            {
                shown = Some(id);
                self.dirty |= changed;
            }
        }
        self.start_motion
            .shared
            .in_place
            .store(false, Ordering::Relaxed);
        shown
    }
}

#[cfg(all(test, unix))]
mod tests {
    use tb_core::action::default_shortcuts;
    use tb_core::builtin;
    use tb_core::geom::GridSize;
    use tb_core::id::{ArtId, TemplateId};
    use tb_core::template::{ArtSource, PieceKind, Template};
    use tb_term::ShellCommand;

    use super::*;
    use crate::terminal::Spawner;

    fn text(terminal: &Terminal) -> String {
        let grid = &terminal.panes(true)[0].grid;
        grid.cells().iter().map(|c| c.ch).collect()
    }

    fn showing(source: ArtSource) -> Settings {
        let mut template: Template = builtin::templates()
            .iter()
            .find(|t| t.id.as_str() == "side-left")
            .unwrap()
            .clone();
        template.id = TemplateId::new("mine");
        for piece in &mut template.pieces {
            if let PieceKind::Art { source: own, .. } = &mut piece.kind {
                *own = source.clone();
            }
        }
        Settings {
            template: template.id.clone(),
            own_templates: vec![template],
            ..Settings::default()
        }
    }

    /// BR-start-21. Bugs: with motion off the art still moves; with a still picture, or with the
    /// start screen gone, the window keeps waking.
    #[test]
    fn the_art_plays_only_while_motion_is_on_and_it_is_in_sight() {
        let spawner = Spawner {
            command: ShellCommand {
                program: "/bin/sh".into(),
                args: vec!["-c".into(), "sleep 5".into()],
                env: Vec::new(),
                cwd: None,
            },
            ids: Arc::new(AtomicU64::new(1)),
            wake: Arc::new(|_| {}),
            home: None,
        };
        let size = GridSize::new(112, 40);
        let mut terminal = Terminal::new(spawner, size, default_shortcuts());
        let moving = showing(ArtSource::Piece(ArtId::new("aquarium-small")));
        terminal.show_start_screen(&moving);
        let first = text(&terminal);
        let since = terminal.start_motion.since;
        let at = |ms| since + Duration::from_millis(ms);

        assert_eq!(terminal.play_start_screen(at(1000)), None, "motion is off");
        assert_eq!(text(&terminal), first);

        terminal.set_start_motion(true);
        assert_eq!(terminal.play_start_screen(at(1000)), Some(at(1050)));
        let second = text(&terminal);
        assert_ne!(second, first);
        // Not due yet.
        assert_eq!(terminal.play_start_screen(at(1040)), Some(at(1050)));
        assert_eq!(text(&terminal), second);

        terminal.redraw_start_screen(&showing(ArtSource::Theme));
        assert_eq!(
            terminal.play_start_screen(at(2000)),
            None,
            "it stands still"
        );
    }
}
