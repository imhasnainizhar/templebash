//! Claude and Codex plugins, through each tool's command line.

// Stubs: the slice that implements this crate removes this line.
#![allow(unused_variables)]

use std::io;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tool {
    Claude,
    Codex,
}

/// Where a plugin belongs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    Local,
    /// The Claude account. Changed only in the browser (BH-plug-04).
    Account,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plugin {
    pub tool: Tool,
    pub id: String,
    pub name: String,
    pub version: Option<String>,
    pub enabled: bool,
    pub origin: Origin,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Listing {
    Plugins(Vec<Plugin>),
    /// A format this version does not know. Show it and change nothing.
    Unknown(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PluginAction {
    Add(String),
    Remove(String),
    Enable(String),
    Disable(String),
    Update(String),
}

#[derive(Debug, thiserror::Error)]
pub enum PluginError {
    #[error("{0:?} is not installed")]
    NotInstalled(Tool),
    /// The tool's own error text (BR-plug-07).
    #[error("{0}")]
    Failed(String),
    #[error("{0:?} cannot do this")]
    Unsupported(Tool),
    #[error("input or output failed")]
    Io(#[from] io::Error),
}

/// One tool's plugins. Calls block, so run them off the event loop.
pub trait PluginAdapter: Send {
    fn tool(&self) -> Tool;
    fn list(&self) -> Result<Listing, PluginError>;
    fn run(&self, action: &PluginAction) -> Result<(), PluginError>;
}

pub struct Claude {
    pub program: PathBuf,
}

impl PluginAdapter for Claude {
    fn tool(&self) -> Tool {
        todo!()
    }

    fn list(&self) -> Result<Listing, PluginError> {
        todo!()
    }

    fn run(&self, action: &PluginAction) -> Result<(), PluginError> {
        todo!()
    }
}

pub struct Codex {
    pub program: PathBuf,
    /// `~/.codex/config.toml`, where plugins are turned on and off.
    pub config: PathBuf,
}

impl PluginAdapter for Codex {
    fn tool(&self) -> Tool {
        todo!()
    }

    fn list(&self) -> Result<Listing, PluginError> {
        todo!()
    }

    fn run(&self, action: &PluginAction) -> Result<(), PluginError> {
        todo!()
    }
}

/// The adapter of each installed tool. Codex only when installed (BR-plug-02).
pub fn installed() -> Vec<Box<dyn PluginAdapter>> {
    todo!()
}
