//! One view: a shell in a pseudo terminal, its grid, scrollback, selection and prompt marks.

// Stubs: the slice that implements this crate removes this line.
#![allow(unused_variables)]

mod input;
mod integration;
mod marks;

use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use tb_core::geom::GridSize;
use tb_core::grid::GridSnapshot;
use tb_core::id::ViewId;
use tb_core::input::{KeyEvent, MouseEvent};

/// The program a view runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShellCommand {
    pub program: PathBuf,
    pub args: Vec<OsString>,
    /// Added to the inherited environment.
    pub env: Vec<(OsString, OsString)>,
    pub cwd: Option<PathBuf>,
}

impl ShellCommand {
    /// The user's own shell (BR-shell-01).
    pub fn system_default() -> Self {
        todo!()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ViewOptions {
    pub command: ShellCommand,
    pub size: GridSize,
    pub scrollback_lines: usize,
}

/// Called from any thread when `View::poll_events` has something.
pub type Waker = Arc<dyn Fn() + Send + Sync>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExitStatus {
    pub code: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ViewEvent {
    /// The snapshot changed. Sent at most once between two polls.
    OutputReady,
    /// `None` restores the default title.
    Title(Option<String>),
    Bell,
    /// The shell reported its folder.
    Cwd(PathBuf),
    /// A program asked to put text on the clipboard.
    CopyToClipboard(String),
    /// Sent once. The view takes no more input.
    Exit(ExitStatus),
}

/// Where a mouse event went.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseOutcome {
    /// The running program uses the mouse (BR-term-13).
    SentToProgram,
    /// It made, changed or cleared a selection, or scrolled.
    Handled,
    /// Free for the caller, for example to open a menu.
    Ignored,
}

#[derive(Debug, thiserror::Error)]
pub enum TermError {
    #[error("cannot start {}: {reason}", program.display())]
    Spawn { program: PathBuf, reason: String },
    #[error("pseudo terminal: {0}")]
    Pty(String),
    #[error("input or output failed")]
    Io(#[from] io::Error),
    #[error("the shell has exited")]
    Exited,
}

/// One shell and its screen. Dropping it ends the shell.
pub struct View {
    _private: (),
}

impl View {
    pub fn spawn(id: ViewId, options: ViewOptions, waker: Waker) -> Result<Self, TermError> {
        todo!()
    }

    pub fn id(&self) -> ViewId {
        todo!()
    }

    /// Never blocks.
    pub fn poll_events(&mut self) -> Vec<ViewEvent> {
        todo!()
    }

    /// The visible screen, with cursor and selection.
    pub fn snapshot(&self) -> GridSnapshot {
        todo!()
    }

    /// Encodes the key for the program, as its terminal modes require.
    pub fn send_key(&mut self, event: &KeyEvent) -> Result<(), TermError> {
        todo!()
    }

    pub fn send_mouse(&mut self, event: &MouseEvent) -> Result<MouseOutcome, TermError> {
        todo!()
    }

    /// True for several lines into a program without bracketed paste (BR-term-14).
    pub fn paste_needs_confirmation(&self, text: &str) -> bool {
        todo!()
    }

    /// Pastes without asking.
    pub fn paste(&mut self, text: &str) -> Result<(), TermError> {
        todo!()
    }

    /// Draws `bytes` on the screen as if the program had written them. The shell does not see them.
    pub fn feed_output(&mut self, bytes: &[u8]) {
        todo!()
    }

    pub fn resize(&mut self, size: GridSize) -> Result<(), TermError> {
        todo!()
    }

    /// Positive scrolls up, into history.
    pub fn scroll(&mut self, lines: i32) {
        todo!()
    }

    pub fn scroll_to_bottom(&mut self) {
        todo!()
    }

    pub fn selection_text(&self) -> Option<String> {
        todo!()
    }

    pub fn clear_selection(&mut self) {
        todo!()
    }

    /// The shell shows a prompt with nothing typed, outside a full screen program (BR-term-10).
    pub fn at_empty_prompt(&self) -> bool {
        todo!()
    }

    /// A program other than the shell is running (BR-term-07).
    pub fn is_busy(&self) -> bool {
        todo!()
    }

    pub fn title(&self) -> Option<&str> {
        todo!()
    }

    pub fn cwd(&self) -> Option<&Path> {
        todo!()
    }

    pub fn exit_status(&self) -> Option<ExitStatus> {
        todo!()
    }
}
