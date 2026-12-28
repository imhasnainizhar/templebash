//! The settings file: load, validate, save atomically, undo and redo.

// Stubs: the slice that implements this crate removes this line.
#![allow(unused_variables)]

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use tb_core::change::Change;
use tb_core::clock::Clock;
use tb_core::id::{TemplateId, ThemeId};
use tb_core::settings::Settings;
use tb_core::theme::Theme;

/// Why `Store::open` started with defaults (BR-set-09).
#[derive(Debug, thiserror::Error)]
pub enum LoadProblem {
    #[error("the settings file is damaged and was kept as {}: {reason}", kept_as.display())]
    Damaged { kept_as: PathBuf, reason: String },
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
    _private: (),
}

impl Store {
    /// Loads the file at `path`. A missing file gives defaults and no problem.
    /// `clock` decides which changes join into one undo step.
    pub fn open(path: PathBuf, clock: Arc<dyn Clock>) -> (Self, Option<LoadProblem>) {
        todo!()
    }

    pub fn path(&self) -> &Path {
        todo!()
    }

    /// The current settings. A later change makes a new value and leaves this one.
    pub fn snapshot(&self) -> Arc<Settings> {
        todo!()
    }

    /// Makes one change and saves it.
    pub fn apply(&mut self, change: Change) -> Result<Applied, StoreError> {
        todo!()
    }

    /// False when there was nothing to undo.
    pub fn undo(&mut self) -> Result<bool, StoreError> {
        todo!()
    }

    /// False when there was nothing to redo.
    pub fn redo(&mut self) -> Result<bool, StoreError> {
        todo!()
    }

    pub fn can_undo(&self) -> bool {
        todo!()
    }

    pub fn can_redo(&self) -> bool {
        todo!()
    }
}

/// A theme file that was refused (BH-set-07).
#[derive(Debug, thiserror::Error)]
pub enum ThemeFileError {
    #[error("that is not valid JSON")]
    Json(#[from] serde_json::Error),
    #[error("this is not a templebash theme file")]
    NotATheme,
    #[error("a colour is missing or is not a hex value like #1a2b3c: {0}")]
    Color(String),
}

/// The text of a theme file.
pub fn export_theme(theme: &Theme) -> String {
    todo!()
}

/// Reads a theme file. Add the result with `Change::AddTheme`.
pub fn import_theme(text: &str) -> Result<Theme, ThemeFileError> {
    todo!()
}
