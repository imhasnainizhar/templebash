//! Claude and Codex plugins, through each tool's command line.
//!
//! Every call blocks until the tool answers, so run it off the event loop. Keep the
//! adapter's [`Cancel`] to stop it from the UI thread.

mod catalog;
mod claude;
mod codex;
mod find;
mod process;

use std::io;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

pub use catalog::{AvailablePlugin, Catalog, Marketplace, MarketplaceAction, Marketplaces};
pub use claude::Claude;
pub use codex::Codex;
pub use find::{claude_program, codex_config, search_dirs};

/// Where account plugins are changed (BH-plug-04).
pub const ACCOUNT_PLUGINS_URL: &str = "https://claude.ai/customize/plugins/yours";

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

/// Each holds a plugin's id. `Add` takes `name@marketplace`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PluginAction {
    Add(String),
    Remove(String),
    Enable(String),
    Disable(String),
    Update(String),
}

impl PluginAction {
    fn id(&self) -> &str {
        match self {
            Self::Add(id)
            | Self::Remove(id)
            | Self::Enable(id)
            | Self::Disable(id)
            | Self::Update(id) => id,
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum PluginError {
    #[error("{0:?} is not installed")]
    NotInstalled(Tool),
    /// The tool's own error text (BR-plug-07), or why the change was not made.
    #[error("{0}")]
    Failed(String),
    #[error("{0:?} cannot do this")]
    Unsupported(Tool),
    /// The change may be partly made: list again.
    #[error("no answer within {} seconds", .0.as_secs())]
    TimedOut(Duration),
    #[error("cancelled")]
    Cancelled,
    #[error("input or output failed: {0}")]
    Io(#[from] io::Error),
}

/// Stops an adapter's running and later calls. Make a new adapter to go on. A change the tool has
/// already made is still listed and reported as it went.
#[derive(Debug, Clone, Default)]
pub struct Cancel(Arc<Flags>);

#[derive(Debug, Default)]
struct Flags {
    asked: AtomicBool,
    held: AtomicBool,
    ended: AtomicBool,
}

impl Cancel {
    pub fn cancel(&self) {
        self.0.asked.store(true, Ordering::Relaxed);
    }

    /// Cancels, and stops the call that confirms a change too: for a caller that is going and
    /// has nobody left to tell.
    pub fn end(&self) {
        self.cancel();
        self.0.ended.store(true, Ordering::Relaxed);
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.asked.load(Ordering::Relaxed)
    }

    /// True when a call must stop now.
    pub(crate) fn stops(&self) -> bool {
        let held = self.0.held.load(Ordering::Relaxed);
        self.0.ended.load(Ordering::Relaxed) || self.is_cancelled() && !held
    }

    /// Until the result is dropped, [`Cancel::cancel`] stops no call.
    pub(crate) fn hold(&self) -> Held {
        self.0.held.store(true, Ordering::Relaxed);
        Held(Arc::clone(&self.0))
    }
}

pub(crate) struct Held(Arc<Flags>);

impl Drop for Held {
    fn drop(&mut self) {
        self.0.held.store(false, Ordering::Relaxed);
    }
}

#[derive(Debug, Clone)]
pub struct Limits {
    /// How long one command of the tool may take.
    pub timeout: Duration,
    pub cancel: Cancel,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            // Adding a plugin downloads it.
            timeout: Duration::from_secs(120),
            cancel: Cancel::default(),
        }
    }
}

/// One tool's plugins.
pub trait PluginAdapter: Send {
    fn tool(&self) -> Tool;
    fn canceller(&self) -> Cancel;
    fn list(&self) -> Result<Listing, PluginError>;
    /// `Ok` only when a new listing shows the change (BR-plug-07).
    fn run(&self, action: &PluginAction) -> Result<(), PluginError>;
    /// The plugins that can be added with [`PluginAction::Add`].
    fn available(&self) -> Result<Catalog, PluginError>;
    fn marketplaces(&self) -> Result<Marketplaces, PluginError>;
    /// `Ok` only when a new listing shows the change (BR-plug-07).
    fn run_marketplace(&self, action: &MarketplaceAction) -> Result<(), PluginError>;
}

/// The adapters of this computer's tools.
pub fn installed() -> Vec<Box<dyn PluginAdapter>> {
    installed_in(&search_dirs(), codex_config())
}

/// Claude is always there, and says `NotInstalled` when it is missing. Codex is there only
/// when installed (BR-plug-02).
pub fn installed_in(dirs: &[PathBuf], codex_config: PathBuf) -> Vec<Box<dyn PluginAdapter>> {
    let mut adapters: Vec<Box<dyn PluginAdapter>> = vec![Box::new(Claude {
        program: find::find("claude", dirs).unwrap_or_default(),
        limits: Limits::default(),
    })];
    if let Some(program) = find::find("codex", dirs) {
        adapters.push(Box::new(Codex {
            program,
            config: codex_config,
            limits: Limits::default(),
        }));
    }
    adapters
}

/// `name@marketplace` without the marketplace.
fn short_name(id: &str) -> String {
    id.split('@').next().unwrap_or(id).to_owned()
}

/// A plain `name` or `name@marketplace`: never an option, and nothing a Windows `.cmd`
/// launcher could read as more than one word.
fn safe_id(id: &str) -> bool {
    id.len() <= 200 && id.split('@').count() <= 2 && id.split('@').all(safe_name)
}

/// One side of a plugin's id: a marketplace's name, too.
fn safe_name(name: &str) -> bool {
    name.len() <= 200
        && name.starts_with(|c: char| c.is_ascii_alphanumeric())
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))
}

/// Checks the action against the list, performs it, and lists again to confirm it.
fn change(
    adapter: &impl PluginAdapter,
    action: &PluginAction,
    perform: impl FnOnce(&str) -> Result<(), PluginError>,
) -> Result<(), PluginError> {
    let id = action.id();
    let adding = matches!(action, PluginAction::Add(_));
    if !safe_id(id) || (adding && !id.contains('@')) {
        return Err(PluginError::Failed(format!("{id:?} is not a plugin name")));
    }
    let entries = || match adapter.list()? {
        Listing::Plugins(all) => Ok(all.into_iter().filter(|p| p.id == id).collect::<Vec<_>>()),
        Listing::Unknown(raw) => Err(PluginError::Failed(format!(
            "the list of plugins is in an unknown format:\n{raw}"
        ))),
    };

    let before = entries()?;
    if !adding {
        if before.is_empty() {
            return Err(PluginError::Failed(format!("{id} is not installed")));
        }
        if before.iter().all(|p| p.origin == Origin::Account) {
            return Err(PluginError::Unsupported(adapter.tool()));
        }
    }

    perform(id)?;

    // The change is made: a Cancel from here on must not keep it from being confirmed.
    let _held = adapter.canceller().hold();
    let mut after = entries()?;
    after.retain(|p| adding || p.origin == Origin::Local);
    let confirmed = match action {
        PluginAction::Remove(_) => after.is_empty(),
        PluginAction::Enable(_) => !after.is_empty() && after.iter().all(|p| p.enabled),
        PluginAction::Disable(_) => !after.is_empty() && after.iter().all(|p| !p.enabled),
        PluginAction::Add(_) | PluginAction::Update(_) => !after.is_empty(),
    };
    if confirmed {
        Ok(())
    } else {
        Err(PluginError::Failed(format!(
            "no error was reported, but the list does not show the change to {id}"
        )))
    }
}
