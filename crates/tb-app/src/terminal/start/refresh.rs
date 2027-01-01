//! Values that change: brought up to date every [`EVERY`] while the start screen is in view
//! (BH-start-37). A thread of its own takes the readings, the commands of the user run on theirs
//! (BR-start-41), and the screen is drawn again where it stands.

use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

use tb_core::id::ViewId;
use tb_core::settings::Settings;
use tb_core::start::CommandValues;
use tb_core::template::{Field, LineValue, PieceKind, Template};

#[cfg(unix)]
use super::command::{Allowed, Commands};
use super::readings::Sampler;
use super::{Shared, lock};
use crate::platform;
use crate::terminal::Terminal;

const EVERY: Duration = Duration::from_secs(2);
/// What the line of an allowed command says until it has answered.
const WAITING: &str = "…";

/// What reads the values, and when it is next asked.
pub(in crate::terminal) struct Refresh {
    /// The fields of the start screen that change. Empty when there is nothing to read.
    fields: Vec<Field>,
    /// The commands that lines of the start screen show.
    lines: Vec<String>,
    /// The permissions are kept beside it (BR-start-40). Without one, no command is allowed.
    pub(super) settings_file: Option<PathBuf>,
    /// What each command printed when it last ran.
    printed: CommandValues,
    #[cfg(unix)]
    commands: Commands,
    due: Option<Instant>,
    /// A reading has not come back yet.
    asked: bool,
    reader: Option<Reader>,
}

impl Default for Refresh {
    fn default() -> Self {
        Self {
            fields: Vec::new(),
            lines: Vec::new(),
            settings_file: platform::settings_path(),
            printed: CommandValues::new(),
            #[cfg(unix)]
            commands: Commands::default(),
            due: None,
            asked: false,
            reader: None,
        }
    }
}

/// The thread that reads. It ends when this is dropped.
struct Reader {
    ask: Sender<(ViewId, Vec<Field>)>,
    answers: Receiver<HashMap<Field, String>>,
}

impl Reader {
    /// `wake` is called when the answer to what a view asked is there.
    fn start(wake: Arc<dyn Fn(ViewId) + Send + Sync>) -> Self {
        let (ask, asked) = mpsc::channel::<(ViewId, Vec<Field>)>();
        let (answer, answers) = mpsc::channel();
        thread::spawn(move || {
            let mut sampler = Sampler::default();
            for (view, fields) in asked {
                if answer.send(sampler.read(&fields)).is_err() {
                    break;
                }
                wake(view);
            }
        });
        Self { ask, answers }
    }
}

fn changes(field: Field) -> bool {
    matches!(
        field,
        Field::Date
            | Field::Uptime
            | Field::Memory
            | Field::Disk
            | Field::Load
            | Field::Processes
            | Field::CpuUse
            | Field::CpuTemp
            | Field::GpuUse
            | Field::GpuTemp
            | Field::NetDown
            | Field::NetUp
            | Field::NetReceived
            | Field::NetSent
    )
}

/// The fields that the text of `template` names, in any of its sizes.
pub(super) fn fields(template: &Template) -> impl Iterator<Item = Field> {
    let own = template.own_sizes().flat_map(|a| &a.pieces);
    template
        .pieces
        .iter()
        .chain(own)
        .filter_map(|p| match &p.kind {
            PieceKind::Text(text) if p.visible => Some(&text.lines),
            _ => None,
        })
        .flatten()
        .filter_map(|l| match l.value {
            LineValue::Field(field) => Some(field),
            LineValue::Text(_) | LineValue::Command(_) => None,
        })
}

impl Refresh {
    /// Takes the fields of the start screen of `settings` that change, and its commands.
    pub(super) fn follow(&mut self, settings: &Settings) {
        let template = settings.find_template(&settings.template);
        let template = template.filter(|_| settings.start_screen);
        let mut wanted: Vec<Field> = Vec::new();
        for field in template.into_iter().flat_map(fields) {
            if changes(field) && !wanted.contains(&field) {
                wanted.push(field);
            }
        }
        self.fields = wanted;
        let commands = template.map(Template::commands).unwrap_or_default();
        self.lines = commands.into_iter().map(str::to_owned).collect();
    }

    /// [`Refresh::follow`] before a layout, which must know what its command lines show.
    pub(super) fn prepare(&mut self, settings: &Settings, shared: &Shared) {
        self.follow(settings);
        self.ask_permission(shared);
    }

    /// Asks the store once which commands are allowed, and says in `shared` what each line shows:
    /// for an allowed command what it last printed, or that it waits, and for another nothing, so
    /// that its line says that it is not allowed. Returns the allowed ones, and whether what is
    /// shown changed.
    fn ask_permission(&self, shared: &Shared) -> (BTreeSet<String>, bool) {
        let allowed = match &self.settings_file {
            Some(file) if !self.lines.is_empty() => tb_store::allowed_commands(file),
            _ => BTreeSet::new(),
        };
        let shown = |command: &String| {
            // Commands do not run on Windows yet: their lines are left out there.
            let value = if !cfg!(unix) {
                None
            } else if allowed.contains(command) {
                let last = self.printed.get(command).cloned();
                last.unwrap_or_else(|| Some(WAITING.to_owned()))
            } else {
                return None;
            };
            Some((command.clone(), value))
        };
        let values: CommandValues = self.lines.iter().filter_map(shown).collect();
        let mut commands = lock(&shared.commands);
        let changed = *commands != values;
        *commands = values;
        drop(commands);
        (allowed, changed)
    }

    /// Keeps and shows what the commands that have ended printed. True when one had ended.
    #[cfg(unix)]
    fn take_ended(&mut self, shared: &Shared) -> bool {
        let ended = self.commands.ended();
        let any = !ended.is_empty();
        let mut shown = lock(&shared.commands);
        for (command, value) in ended {
            if let Some(line) = shown.get_mut(&command) {
                line.clone_from(&value);
            }
            self.printed.insert(command, value);
        }
        any
    }

    #[cfg(not(unix))]
    fn take_ended(&mut self, _: &Shared) -> bool {
        false
    }

    /// Nothing is read or run any more, until the next [`Refresh::follow`].
    pub(super) fn stop(&mut self) {
        self.fields.clear();
        self.lines.clear();
        #[cfg(unix)]
        self.commands.stop();
    }
}

impl Terminal {
    /// Brings the values of the start screen in front up to date when that is due, and runs its
    /// allowed commands. `minimised` is asked before anything is read or run. Returns when to call
    /// again: `None` while there is nothing to do or it is out of sight, until something else
    /// happens in the window.
    ///
    /// Not on Windows, where an open start screen is not drawn again yet.
    pub fn refresh_start_screen(
        &mut self,
        now: Instant,
        minimised: impl FnOnce() -> bool,
    ) -> Option<Instant> {
        let refresh = &mut self.start_refresh;
        if cfg!(windows) || (refresh.fields.is_empty() && refresh.lines.is_empty()) {
            return None;
        }
        let answer = refresh
            .reader
            .as_ref()
            .and_then(|r| r.answers.try_recv().ok());
        let mut answered = answer.is_some();
        if let Some(found) = answer {
            refresh.asked = false;
            lock(&self.start_motion.shared.live).extend(found);
        }
        answered |= refresh.take_ended(&self.start_motion.shared);
        let due = refresh.due.is_none_or(|due| due <= now);
        if !answered && !due {
            return refresh.due;
        }
        // What has come is drawn, and drawing tells whether the block is in sight.
        let view = self.play_openings()?;
        let refresh = &mut self.start_refresh;
        let read = !refresh.asked && !refresh.fields.is_empty();
        if due && (read || !refresh.lines.is_empty()) {
            if minimised() {
                return None;
            }
            refresh.due = Some(now + EVERY);
            if read {
                let reader = refresh
                    .reader
                    .get_or_insert_with(|| Reader::start(Arc::clone(&self.spawner.wake)));
                refresh.asked = reader.ask.send((view, refresh.fields.clone())).is_ok();
            }
            #[cfg(unix)]
            self.run_start_commands(view, now);
        }
        // A slow reading is not asked for again: its answer wakes the window.
        self.start_refresh.due.filter(|due| *due > now)
    }

    /// Starts the commands that are allowed right now and whose time has come. Only for when
    /// `view`, which has the start screen, shows it (BR-start-41).
    #[cfg(unix)]
    fn run_start_commands(&mut self, view: ViewId, now: Instant) {
        if self.start_refresh.lines.is_empty() {
            return;
        }
        let (allowed, changed) = self.start_refresh.ask_permission(&self.start_motion.shared);
        if changed {
            self.play_openings();
        }
        let refresh = &mut self.start_refresh;
        for line in &refresh.lines {
            if let Some(command) = Allowed::check(line, |line| allowed.contains(line)) {
                let wake = Arc::clone(&self.spawner.wake);
                refresh.commands.start(&command, now, move || wake(view));
            }
        }
    }
}
