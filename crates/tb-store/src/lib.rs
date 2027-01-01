//! The settings file: load, validate, save atomically, undo and redo.
//!
//! Every change is saved before `apply` returns, by writing a new file and
//! renaming it over the old one. Processes that share the file take turns with
//! a lock: a `Store` reads what another one wrote and makes its own change to
//! that, so neither is lost, also in one group such as the window's. It sees theirs
//! only when it next saves.

mod commands;
mod edit;
mod file;
mod lock;
mod merge;
mod newer;
mod pictures;
mod theme_file;

use std::collections::VecDeque;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use tb_core::change::{Change, ThemeEdit};
use tb_core::clock::Clock;
use tb_core::id::{TemplateId, ThemeId};
use tb_core::settings::Settings;

use crate::edit::State;
use crate::newer::Kept;

pub use crate::commands::{allow_command, allowed_commands, command_allowed, take_back_command};
pub use crate::pictures::{keep_picture, kept_picture, picture_key};
pub use crate::theme_file::{export_theme, import_theme};

/// The most changes that can be undone.
const MAX_UNDO: usize = 80;
/// Changes of one kind to one target closer together than this are one undo step, as are all
/// of one drag.
const MERGE_WITHIN: Duration = Duration::from_millis(800);

/// Why `Store::open` started with defaults, for everything (BR-set-09) or for what is in use.
#[derive(Debug, thiserror::Error)]
pub enum LoadProblem {
    #[error("the settings file is damaged and was kept as {}: {reason}", kept_as.display())]
    Damaged { kept_as: PathBuf, reason: String },
    #[error(
        "a newer templebash wrote the settings file (version {version}); \
         it is left as it is, and changes cannot be saved"
    )]
    Newer { version: u32 },
    #[error("the settings file cannot be read")]
    Unreadable(#[source] io::Error),
    /// The rest of the file is used, and the entry stays in it.
    #[error("the {what} {name:?} in the settings file is not used: {reason}")]
    NotUsed {
        what: &'static str,
        name: String,
        reason: String,
    },
}

/// A change that was not saved. The file is as before, and so are the settings,
/// except as [`Store::apply`] says.
#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("the settings file cannot be written")]
    Write(#[source] io::Error),
    #[error("there is no theme {0:?}")]
    UnknownTheme(ThemeId),
    #[error("there is no template {0:?}")]
    UnknownTemplate(TemplateId),
    #[error("built-in themes and templates cannot be deleted")]
    BuiltIn,
    #[error("not allowed: {0}")]
    Invalid(&'static str),
}

/// What a change created, so that the caller can point at it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Applied {
    /// A theme that was added, or the copy made to edit a built-in one.
    pub new_theme: Option<ThemeId>,
    /// A template that was added, or the copy made to edit a built-in one.
    pub new_template: Option<TemplateId>,
}

/// The only owner of the settings.
pub struct Store {
    /// `None` for a store with no file.
    path: Option<PathBuf>,
    clock: Arc<dyn Clock>,
    state: State,
    /// What this store last read from the file or wrote to it. `state` differs
    /// only by what could not be saved.
    synced: State,
    /// The bytes of the file then.
    seen: Option<Vec<u8>>,
    /// The settings as the caller knows them: the last snapshot, with its own changes since.
    /// A change to a group is made from these.
    shown: Mutex<Arc<Settings>>,
    kept: Kept,
    undo: VecDeque<Step>,
    redo: Vec<Step>,
    /// The key and time of the newest undo step, while more may join it.
    last: Option<(String, Duration)>,
    keep_off: Option<&'static str>,
    /// Kept pictures that were deleted.
    shelf: pictures::Shelf,
}

/// An undo step: the settings before and after what this store did.
struct Step {
    before: State,
    after: State,
}

fn refused(why: &'static str) -> StoreError {
    StoreError::Write(io::Error::new(io::ErrorKind::PermissionDenied, why))
}

impl Store {
    /// Loads the file at `path`. A missing file gives defaults and no problem.
    /// `clock` decides which changes join into one undo step.
    ///
    /// When the file cannot be read, or a newer templebash wrote it, it is left
    /// alone and every change fails with `StoreError::Write`.
    pub fn open(path: PathBuf, clock: Arc<dyn Clock>) -> (Self, Option<LoadProblem>) {
        let loaded = file::load(&path);
        let store = Self {
            path: Some(path),
            clock,
            synced: loaded.state.clone(),
            shown: Mutex::new(Arc::clone(&loaded.state.settings)),
            state: loaded.state,
            seen: loaded.seen,
            kept: loaded.kept,
            undo: VecDeque::new(),
            redo: Vec::new(),
            last: None,
            keep_off: loaded.keep_off,
            shelf: pictures::Shelf::default(),
        };
        (store, loaded.problem)
    }

    /// A store with no file, for when there is no place for one: it starts with the defaults and
    /// keeps every change for as long as it lives. Nothing is read or written.
    pub fn unsaved(clock: Arc<dyn Clock>) -> Self {
        Self {
            path: None,
            clock,
            state: State::default(),
            synced: State::default(),
            seen: None,
            shown: Mutex::default(),
            kept: Kept::default(),
            undo: VecDeque::new(),
            redo: Vec::new(),
            last: None,
            keep_off: None,
            shelf: pictures::Shelf::default(),
        }
    }

    /// The settings file; empty for a store with none.
    pub fn path(&self) -> &Path {
        self.path.as_deref().unwrap_or(Path::new(""))
    }

    /// The current settings. A later change makes a new value and leaves this one.
    pub fn snapshot(&self) -> Arc<Settings> {
        let now = Arc::clone(&self.state.settings);
        *self.shown.lock().unwrap_or_else(PoisonError::into_inner) = Arc::clone(&now);
        now
    }

    /// Makes one change and saves it, where there is a file. When another process wrote the file
    /// since this store did, the change is made to what it wrote. Of a change that carries a group
    /// of settings, only what differs from the last [`Store::snapshot`] is made.
    ///
    /// An error means nothing was changed, with one exception: a file that
    /// turned damaged or newer while this store was running is left alone, and
    /// the change is kept in memory, can be undone, and is saved with the next
    /// one once the file can be read again.
    pub fn apply(&mut self, change: Change) -> Result<Applied, StoreError> {
        let _lock = self.lock();
        // After a change that failed nothing joins the newest step: what would join it may
        // belong to the change that is not there.
        let closed = self.take_in().inspect_err(|_| self.last = None)?;
        if matches!(change, Change::EditTheme(_, ThemeEdit::PickColor(..))) {
            self.last = None;
        }
        let shown = self.shown.get_mut().unwrap_or_else(PoisonError::into_inner);
        let meant = merge::rebase(&change, shown, &self.state.settings);
        let mut next = self.state.clone();
        let applied = edit::apply(&mut next, &meant)?;
        if next == self.state {
            self.follow_caller(&change);
            return Ok(applied);
        }
        if closed.is_none() {
            self.save(&next).inspect_err(|_| self.last = None)?;
        }
        self.follow_caller(&change);
        let before = std::mem::replace(&mut self.state, next);
        // While the file must not be written it still names the pictures.
        if closed.is_none() {
            self.follow(&before);
        }
        let done = closed.map_or(Ok(applied.clone()), |why| Err(refused(why)));
        // Having been set up is not something to undo.
        if matches!(change, Change::SetSetupDone(_)) {
            return done;
        }

        let now = self.clock.now();
        let key = edit::merge_key(&change, &applied);
        // A drag joins the change it began with, however long it was held still.
        let dragging = matches!(
            change,
            Change::EditTheme(
                _,
                ThemeEdit::DragColor(..) | ThemeEdit::Restore { joins: true, .. }
            )
        );
        let joins = matches!(
            (&self.last, &key),
            (Some((last, at)), Some(key))
                if last == key && (dragging || now.saturating_sub(*at) < MERGE_WITHIN)
        );
        let after = self.state.clone();
        match self.undo.back_mut() {
            Some(step) if joins => step.after = after,
            _ => {
                self.undo.push_back(Step { before, after });
                if self.undo.len() > MAX_UNDO {
                    self.undo.pop_front();
                }
                self.redo.clear();
            }
        }
        self.last = key.map(|key| (key, now));
        done
    }

    /// Takes back what this store did last; what other processes changed
    /// stays. False when there was nothing to undo. Errors are as for `apply`.
    pub fn undo(&mut self) -> Result<bool, StoreError> {
        if self.undo.is_empty() {
            return Ok(false);
        }
        let _lock = self.lock();
        let closed = self.take_in()?;
        let Some(step) = self.undo.back() else {
            return Ok(false);
        };
        let next = self.stepped(&step.after, &step.before);
        if closed.is_none() {
            self.save(&next)?;
        }
        self.shown = Mutex::new(Arc::clone(&next.settings));
        let before = std::mem::replace(&mut self.state, next);
        if closed.is_none() {
            self.follow(&before);
        }
        self.last = None;
        self.redo.extend(self.undo.pop_back());
        closed.map_or(Ok(true), |why| Err(refused(why)))
    }

    /// False when there was nothing to redo.
    pub fn redo(&mut self) -> Result<bool, StoreError> {
        if self.redo.is_empty() {
            return Ok(false);
        }
        let _lock = self.lock();
        let closed = self.take_in()?;
        let Some(step) = self.redo.last() else {
            return Ok(false);
        };
        let next = self.stepped(&step.before, &step.after);
        if closed.is_none() {
            self.save(&next)?;
        }
        self.shown = Mutex::new(Arc::clone(&next.settings));
        let before = std::mem::replace(&mut self.state, next);
        if closed.is_none() {
            self.follow(&before);
        }
        self.last = None;
        self.undo.extend(self.redo.pop());
        closed.map_or(Ok(true), |why| Err(refused(why)))
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// The current settings, taken from `from` to `to` by an undo or redo step.
    fn stepped(&self, from: &State, to: &State) -> State {
        let mut next = self.state.carry(from, to);
        let setup_done = self.state.settings.setup_done;
        if next.settings.setup_done != setup_done {
            Arc::make_mut(&mut next.settings).setup_done = setup_done;
        }
        next
    }

    /// Makes the caller's own change to what it knows, as it asked for it.
    fn follow_caller(&mut self, change: &Change) {
        let shown = self.shown.get_mut().unwrap_or_else(PoisonError::into_inner);
        let mut view = State {
            settings: Arc::clone(shown),
            originals: self.state.originals.clone(),
        };
        // Fails for what names something the caller has not seen yet; no group is in that.
        if edit::apply(&mut view, change).is_ok() {
            *shown = view.settings;
        }
    }

    /// Deletes or brings back kept pictures after the settings changed from `before`.
    fn follow(&mut self, before: &State) {
        if let Some(path) = &self.path {
            self.shelf
                .follow(path, &before.settings, &self.state.settings);
        }
    }

    fn lock(&self) -> Option<lock::Lock> {
        let path = self.path.as_deref().filter(|_| self.keep_off.is_none())?;
        lock::hold(path)
    }

    /// Takes in what another process wrote to the file, keeping what this
    /// store could not save. Returns why the file must not be written now,
    /// when it must not. Call with the lock held.
    fn take_in(&mut self) -> Result<Option<&'static str>, StoreError> {
        // Nothing is read or written; `save` says why.
        let Some(path) = self.path.as_deref().filter(|_| self.keep_off.is_none()) else {
            return Ok(None);
        };
        let Some(bytes) = file::read(path).map_err(StoreError::Write)? else {
            return Ok(None);
        };
        if self.seen.as_ref() == Some(&bytes) {
            return Ok(None);
        }
        match file::parse(&bytes) {
            Ok((theirs, kept)) => {
                self.state = theirs.carry(&self.synced, &self.state);
                self.synced = theirs;
                self.seen = Some(bytes);
                self.kept = kept;
                // Joining the last step would make undo take their change back.
                self.last = None;
                Ok(None)
            }
            Err(file::Refused::Newer(_)) => Ok(Some(
                "a newer templebash wrote the settings file, so it is not overwritten",
            )),
            Err(file::Refused::Damaged(_)) => Ok(Some(
                "the settings file is damaged now, so it is not overwritten",
            )),
        }
    }

    fn save(&mut self, state: &State) -> Result<(), StoreError> {
        if let Some(why) = self.keep_off {
            return Err(refused(why));
        }
        if let Some(path) = &self.path {
            let bytes = file::save(path, state, &self.kept).map_err(StoreError::Write)?;
            self.seen = Some(bytes);
        }
        self.synced = state.clone();
        Ok(())
    }
}

/// A theme file that was refused (BH-set-07).
#[derive(Debug, thiserror::Error)]
pub enum ThemeFileError {
    #[error("that is not valid JSON")]
    Json(#[from] serde_json::Error),
    #[error("this is not a templebash theme file")]
    NotATheme,
    #[error("the theme file is too large")]
    TooLarge,
    #[error("this templebash cannot read that version of theme file")]
    Version,
    #[error("a colour is missing or is not a hex value like #1a2b3c: {0}")]
    Color(String),
}
