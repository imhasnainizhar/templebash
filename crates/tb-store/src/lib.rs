//! The settings file: load, validate, save atomically, undo and redo.
//!
//! Every change is saved before `apply` returns, by writing a new file and
//! renaming it over the old one. When two windows or processes use one file,
//! each writes all of its own settings: the last write wins, and the file is
//! never a mix of the two. A `Store` does not see what another one wrote.

mod edit;
mod file;
mod newer;
mod theme_file;

use std::collections::VecDeque;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use tb_core::change::Change;
use tb_core::clock::Clock;
use tb_core::id::{TemplateId, ThemeId};
use tb_core::settings::Settings;

use crate::edit::State;
use crate::newer::Kept;

pub use crate::theme_file::{export_theme, import_theme};

/// The most changes that can be undone.
const MAX_UNDO: usize = 80;
/// Changes of one kind to one target closer together than this are one undo step.
const MERGE_WITHIN: Duration = Duration::from_millis(800);

/// Why `Store::open` started with defaults (BR-set-09).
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
}

/// A change that was not made. Settings and file are as before.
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
    path: PathBuf,
    clock: Arc<dyn Clock>,
    state: State,
    kept: Kept,
    undo: VecDeque<State>,
    redo: Vec<State>,
    /// The key and time of the newest undo step, while more may join it.
    last: Option<(String, Duration)>,
    keep_off: Option<&'static str>,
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
            path,
            clock,
            state: loaded.state,
            kept: loaded.kept,
            undo: VecDeque::new(),
            redo: Vec::new(),
            last: None,
            keep_off: loaded.keep_off,
        };
        (store, loaded.problem)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The current settings. A later change makes a new value and leaves this one.
    pub fn snapshot(&self) -> Arc<Settings> {
        Arc::clone(&self.state.settings)
    }

    /// Makes one change and saves it.
    pub fn apply(&mut self, change: Change) -> Result<Applied, StoreError> {
        let mut next = self.state.clone();
        let applied = edit::apply(&mut next, &change)?;
        if next == self.state {
            return Ok(applied);
        }
        self.save(&next)?;
        let before = std::mem::replace(&mut self.state, next);
        // Having been set up is not something to undo.
        if matches!(change, Change::SetSetupDone(_)) {
            return Ok(applied);
        }

        let now = self.clock.now();
        let key = edit::merge_key(&change, &applied);
        let joins = matches!(
            (&self.last, &key),
            (Some((last, at)), Some(key)) if last == key && now.saturating_sub(*at) < MERGE_WITHIN
        );
        if !joins {
            self.undo.push_back(before);
            if self.undo.len() > MAX_UNDO {
                self.undo.pop_front();
            }
            self.redo.clear();
        }
        self.last = key.map(|key| (key, now));
        Ok(applied)
    }

    /// False when there was nothing to undo.
    pub fn undo(&mut self) -> Result<bool, StoreError> {
        let Some(earlier) = self.undo.back() else {
            return Ok(false);
        };
        let current = self.restore(earlier.clone())?;
        self.undo.pop_back();
        self.redo.push(current);
        Ok(true)
    }

    /// False when there was nothing to redo.
    pub fn redo(&mut self) -> Result<bool, StoreError> {
        let Some(later) = self.redo.last() else {
            return Ok(false);
        };
        let current = self.restore(later.clone())?;
        self.redo.pop();
        self.undo.push_back(current);
        Ok(true)
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Saves and takes on an earlier or later state. Returns the one it replaces.
    fn restore(&mut self, mut state: State) -> Result<State, StoreError> {
        let setup_done = self.state.settings.setup_done;
        if state.settings.setup_done != setup_done {
            Arc::make_mut(&mut state.settings).setup_done = setup_done;
        }
        self.save(&state)?;
        self.last = None;
        Ok(std::mem::replace(&mut self.state, state))
    }

    fn save(&self, state: &State) -> Result<(), StoreError> {
        if let Some(why) = self.keep_off {
            let refused = io::Error::new(io::ErrorKind::PermissionDenied, why);
            return Err(StoreError::Write(refused));
        }
        file::save(&self.path, state, &self.kept).map_err(StoreError::Write)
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
