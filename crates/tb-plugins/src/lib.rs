//! The coding agents' plugins and MCP servers, through each tool's command line and saved files.
//!
//! Every call blocks until the tool answers, so run it off the event loop. Keep the
//! adapter's [`Cancel`] to stop it from the UI thread.

mod agent;
mod catalog;
mod claude;
mod codex;
mod find;
mod json_edit;
mod mcp;
mod mcp_claude;
mod mcp_file;
mod mcp_json;
mod mcp_toml;
mod plugin_cli;
mod process;
mod saved_file;
mod shell_path;
pub mod skills;

use std::io;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

pub use agent::{
    Agent, McpKind, McpSupport, PluginSupport, SkillSupport, Support, agent, agents, holds,
    installed_agents,
};
pub use catalog::{
    AvailablePlugin, Catalog, Marketplace, MarketplaceAction, Marketplaces, shown_source,
};
pub use claude::Claude;
pub use codex::Codex;
pub use find::{claude_program, claude_settings, codex_config, path_for, search_dirs};
pub use mcp::{
    MCP_REGISTRY_URL, McpAction, McpAdapter, McpCheck, McpChecks, McpListing, McpScope, McpServer,
    McpState, McpTarget, NewMcpServer, NewMcpTarget, WebTransport, installed_mcp, installed_mcp_in,
    is_server_address, is_server_name, mcp_login, shown_address, shown_program,
};
pub use mcp_claude::ClaudeMcp;
pub use mcp_json::{JsonProblem, PastedServer, parse_servers};
pub use mcp_toml::CodexMcp;
pub use shell_path::learn_shell_path;
#[cfg(unix)]
pub use shell_path::shell_path;

/// Where account plugins are changed (BH-plug-04).
pub const ACCOUNT_PLUGINS_URL: &str = "https://claude.ai/customize/plugins/yours";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tool {
    Claude,
    Codex,
    Grok,
    Gemini,
    Antigravity,
    Copilot,
    Devin,
    Cursor,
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
    /// Claude: from the installed plugin's own manifest. Codex: what its list says.
    pub description: Option<String>,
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
/// already made is still listed and reported as it went; only a cancel asked for while that list
/// runs stops it.
#[derive(Debug, Clone, Default)]
pub struct Cancel(Arc<Flags>);

#[derive(Debug, Default)]
struct Flags {
    asked: AtomicBool,
    /// A change is made and is being confirmed.
    held: AtomicBool,
    /// Asked for while held.
    again: AtomicBool,
    ended: AtomicBool,
    leave: Leave,
}

/// What is dropped when a change is made.
#[derive(Default)]
struct Leave(Mutex<Option<Box<dyn Send>>>);

impl Leave {
    fn put(&self, new: Option<Box<dyn Send>>) {
        let old = std::mem::replace(
            &mut *self.0.lock().unwrap_or_else(PoisonError::into_inner),
            new,
        );
        // Outside the lock: dropping it runs the caller's own code.
        drop(old);
    }
}

impl std::fmt::Debug for Leave {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Leave")
    }
}

impl Cancel {
    pub fn cancel(&self) {
        if self.0.held.load(Ordering::Relaxed) {
            self.0.again.store(true, Ordering::Relaxed);
        }
        self.0.asked.store(true, Ordering::Relaxed);
    }

    /// Keeps `leave` until the adapter's change is made, and drops it then, before the change is
    /// confirmed. It replaces what was kept before.
    pub fn drop_when_made(&self, leave: impl Send + 'static) {
        self.0.leave.put(Some(Box::new(leave)));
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
        let asked = if self.0.held.load(Ordering::Relaxed) {
            &self.0.again
        } else {
            &self.0.asked
        };
        self.0.ended.load(Ordering::Relaxed) || asked.load(Ordering::Relaxed)
    }

    /// The change is made. Until the result is dropped, only a [`Cancel::cancel`] asked for from
    /// now on stops a call.
    pub(crate) fn hold(&self) -> Held {
        self.0.again.store(false, Ordering::Relaxed);
        self.0.held.store(true, Ordering::Relaxed);
        self.0.leave.put(None);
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
    /// Adds a plugin from a git address or a folder's full path, where
    /// [`PluginSupport::address`] says so. An address with a password or key is refused. `Ok` only
    /// when a new listing shows a plugin that was not there before (BR-plug-07).
    ///
    /// The caller has already shown `source` to the user and got a yes: Gemini CLI is run with
    /// `--consent`, which skips the agent's own question.
    fn add_from(&self, _source: &str) -> Result<(), PluginError> {
        Err(PluginError::Unsupported(self.tool()))
    }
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

/// Claude is always there, and says `NotInstalled` when it is missing. The others are there only
/// when installed (BR-plug-02).
pub fn installed_in(dirs: &[PathBuf], codex_config: PathBuf) -> Vec<Box<dyn PluginAdapter>> {
    let mut adapters: Vec<Box<dyn PluginAdapter>> = vec![Box::new(Claude {
        program: find::find("claude", dirs).unwrap_or_default(),
        limits: Limits::default(),
    })];
    for agent in agents() {
        if agent.tool == Tool::Claude {
            continue;
        }
        let Some(program) = agent.program(dirs) else {
            continue;
        };
        if agent.tool == Tool::Codex {
            adapters.push(Box::new(Codex {
                program,
                config: codex_config.clone(),
                limits: Limits::default(),
            }));
        } else {
            adapters.extend(plugin_cli::adapter(agent.tool, program));
        }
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
