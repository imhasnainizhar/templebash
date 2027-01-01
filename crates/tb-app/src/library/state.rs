//! What the screen knows, and how what jobs answer changes it.

use std::fmt;
use std::ops::Range;
use std::path::PathBuf;
use std::time::Instant;

use tb_core::input::{Key, Modifiers};
use tb_plugins::{
    AvailablePlugin, Catalog, Listing, Marketplace, MarketplaceAction, Marketplaces, McpAction,
    McpCheck, McpChecks, McpListing, McpScope, McpServer, McpTarget, NewMcpServer, NewMcpTarget,
    Plugin, PluginAction, PluginError, Tool, WebTransport, agent, holds, is_server_address,
    is_server_name, shown_address, shown_program, shown_source,
};

use super::command::{CommandLine, split_pasted, variables};
use super::jobs::Permit;
use super::json_step::Pasted;
use super::skills::SkillTargets;
use super::targets::Targets;
use super::{CANCELLED, Change, ChangeName, Job, Library, Preview};

pub(super) fn tool_name(tool: Tool) -> &'static str {
    agent(tool).name
}

/// Whether adding a server to it asks where the server applies.
fn asks_scope(tool: Tool) -> bool {
    let mcp = agent(tool).mcp.here();
    mcp.is_some_and(|m| m.scopes.len() > 1)
}

/// The scope a server gets in `tool` when `wanted` was chosen: an agent without that one saves it
/// for every folder.
pub(super) fn scope_in(tool: Tool, wanted: McpScope) -> McpScope {
    let mcp = agent(tool).mcp.here();
    if mcp.is_some_and(|m| m.scopes.contains(&wanted)) {
        wanted
    } else {
        McpScope::User
    }
}

/// One list of a tool, as far as it is known.
#[derive(Debug, Default)]
pub(super) enum Load<T> {
    #[default]
    Waiting,
    Listed(Vec<T>),
    /// Output in a format this version does not know. Shown, and nothing is changed from it.
    Unknown(String),
    Missing,
    /// The tool's own error.
    Failed(String),
}

impl<T> Load<T> {
    pub fn rows(&self) -> &[T] {
        match self {
            Self::Listed(rows) => rows,
            _ => &[],
        }
    }

    fn of<L>(result: Result<L, PluginError>, read: impl FnOnce(L) -> Self) -> Self {
        match result {
            Ok(list) => read(list),
            Err(PluginError::NotInstalled(_)) => Self::Missing,
            Err(e) => Self::Failed(e.to_string()),
        }
    }
}

#[derive(Debug)]
pub(super) struct Side {
    pub tool: Tool,
    pub installed: Load<Plugin>,
    pub offers: Load<AvailablePlugin>,
    pub sources: Load<Marketplace>,
    pub servers: Load<McpServer>,
    /// `None` until a check is asked for.
    pub checks: Option<Load<McpCheck>>,
    /// The installed list has been asked for and has not answered.
    pub reading: bool,
    /// Offers that answered before it did.
    pub held: Option<Result<Catalog, PluginError>>,
}

impl Side {
    pub fn new(tool: Tool) -> Self {
        Self {
            tool,
            installed: Load::Waiting,
            offers: Load::Waiting,
            sources: Load::Waiting,
            servers: Load::Waiting,
            checks: None,
            reading: false,
            held: None,
        }
    }

    /// The installed list and the offers are asked for; offers still held are out of date.
    pub fn read_again(&mut self) {
        self.reading = true;
        self.held = None;
    }

    /// Any list said the tool is not there.
    pub fn missing(&self) -> bool {
        matches!(self.installed, Load::Missing) || matches!(self.servers, Load::Missing)
    }
}

/// Typed text. It can be a key, so [`fmt::Debug`] never shows it.
#[derive(Clone, Default, PartialEq, Eq)]
pub(super) struct Input(pub String);

impl fmt::Debug for Input {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Input(..)")
    }
}

/// What an action row does, on the screen it is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Act {
    Add,
    Remove,
    TurnOn,
    TurnOff,
    Update,
    Manage,
    SignIn,
    No,
    Yes,
}

/// The tabs, each with its own place in its list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Tab {
    /// The list `/mcp` opens on. It is not drawn as a tab.
    Agents,
    Installed,
    Discover,
    Marketplaces,
    Servers,
    Add,
}

impl Tab {
    pub fn name(self) -> &'static str {
        match self {
            Self::Agents => "Agents",
            Self::Installed => "Installed",
            Self::Discover => "Discover",
            Self::Marketplaces => "Marketplaces",
            Self::Servers => "Servers",
            Self::Add => "Add",
        }
    }
}

/// What a row stands for. Selection and clicks go by this, not by where the row stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum RowId {
    Plugin(Tool, String),
    Offer(Tool, String),
    Source(Tool, String),
    Server(Tool, String, McpScope),
    AddSource(Tool),
    /// Adding a plugin to this agent by its address.
    AddFrom(Tool),
    ClaudeAccount,
    AddServer,
    /// Adding a server from pasted JSON.
    PasteJson,
    /// An agent of the list `/mcp` opens on.
    Agent(Tool),
    /// An agent of the pick list.
    Target(Tool),
    /// All agents, also ones installed later.
    Everyone,
    /// A skill in this folder of skills.
    Skill(PathBuf, String),
    Check,
    Find,
    /// A choice of the form.
    Choice(usize),
    Do(Act),
}

/// Where a list or a page was left.
#[derive(Debug, Clone, Default)]
pub(super) struct Cursor {
    /// The row chosen. `None` until one is: then `index` says which is highlighted.
    pub id: Option<RowId>,
    pub index: usize,
    pub scroll: usize,
    /// The user scrolled away: the view does not jump back to the highlighted row.
    pub free: bool,
}

impl Cursor {
    /// The highlighted row of `ids`.
    pub fn among(&self, ids: &[&RowId]) -> Option<usize> {
        let found = self
            .id
            .as_ref()
            .and_then(|id| ids.iter().position(|&other| other == id));
        found.or_else(|| Some(self.index.min(ids.len().checked_sub(1)?)))
    }
}

/// What is open over a tab's list.
#[derive(Debug)]
pub(super) enum Screen {
    Plugin(Tool, String),
    Source(Tool, String),
    /// The marketplace being typed.
    AddSource(Tool, Input),
    Server(Tool, String, McpScope),
    /// Which agents the plugin with this id is added to.
    Targets(String, Targets),
    /// A change waiting for a yes (BR-plug-08, BH-mcp-07, BR-skill-07).
    Confirm {
        question: String,
        job: Job,
        /// What the two answers are called, no first.
        answers: [&'static str; 2],
    },
    /// The notice before Claude's sign-in (BR-plug-06).
    SignIn,
    /// The notice before a check (BH-mcp-05).
    StartCheck,
    /// The whole of a failed change's error (BR-plug-07).
    Error(String),
    /// How a change over several agents went for each (BR-plug-20).
    Results {
        what: String,
        /// By agent, or by folder for a skill.
        results: Vec<(String, Result<(), String>)>,
    },
    /// The plugin's address being typed.
    AddFrom(Tool, Input),
    Skill(PathBuf, String),
    /// Which of the skills of one source is looked at.
    SkillPick(Preview),
    /// What would be installed (BR-skill-04).
    SkillPreview(Preview, String),
    SkillTargets(SkillTargets),
}

/// The answers to a question before a removal.
pub(super) const REMOVE_ANSWERS: [&str; 2] = ["Keep", "Yes, remove"];

#[derive(Debug)]
pub(super) enum Target {
    Row(RowId),
    Tab(Tab),
    Key(Key, Modifiers),
}

/// A part of a row that can be clicked.
#[derive(Debug)]
pub(super) struct Hit {
    pub row: u16,
    pub cols: Range<u16>,
    pub target: Target,
}

/// What is running. One change at a time.
#[derive(Debug)]
pub(super) struct Busy {
    pub label: String,
    done: String,
    /// The change in a few words, with the tool that makes it.
    change: Option<String>,
    /// A change's, until the runner takes it along.
    permit: Option<Permit>,
    since: Instant,
    /// How long it has run, as last counted.
    seconds: u64,
}

impl Busy {
    /// Something that changes nothing, and so needs no permit.
    pub fn looking(label: &str, done: &str) -> Self {
        Self {
            label: label.into(),
            done: done.into(),
            change: None,
            permit: None,
            since: Instant::now(),
            seconds: 0,
        }
    }

    /// True when another whole second has passed.
    pub fn count(&mut self, now: Instant) -> bool {
        let seconds = now.saturating_duration_since(self.since).as_secs();
        std::mem::replace(&mut self.seconds, seconds) != seconds
    }

    /// The label, with the seconds once there is one to tell.
    pub fn line(&self) -> String {
        match self.seconds {
            0 => self.label.clone(),
            n => format!("{} {n} s", self.label),
        }
    }

    pub fn is_change(&self) -> bool {
        self.change.is_some()
    }

    pub fn change(&self) -> Option<String> {
        self.change.clone()
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Step {
    /// Which agents get the server (BH-mcp-12).
    Agents,
    /// Waiting for pasted JSON (BH-mcp-13).
    Json,
    #[default]
    Name,
    Kind,
    Target,
    Key,
    Value,
    Scope,
    Review,
}

/// The server being added.
#[derive(Debug, Default)]
pub(super) struct Form {
    pub step: Step,
    /// The agent whose screen the form is on.
    pub own: Option<Tool>,
    pub targets: Targets,
    pub name: Input,
    pub web: bool,
    /// A web server that speaks SSE and not HTTP.
    pub sse: bool,
    /// The command line or the web address.
    pub target: Input,
    /// The variables or headers entered so far.
    pub pairs: Vec<(String, Input)>,
    pub key: Input,
    pub value: Input,
    pub scope: Option<McpScope>,
    pub pasted: Pasted,
    /// The agents that already got this server, when another one failed.
    pub added: Vec<Tool>,
    /// The server on review is being added.
    sent: bool,
}

impl Form {
    /// Empties the form, for the screen of `own`. `can` are the agents that can get a server.
    pub fn restart(&mut self, own: Option<Tool>, can: impl Iterator<Item = Tool>) {
        *self = Self {
            own,
            ..Self::default()
        };
        self.targets.offer(can, own);
        self.step = self.first();
    }

    /// Whether the agents are asked for: not when there is only the one the screen is about.
    fn asks_agents(&self) -> bool {
        !matches!(self.targets.rows.as_slice(), [only] if Some(only.tool) == self.own)
    }

    fn first(&self) -> Step {
        if self.asks_agents() {
            Step::Agents
        } else {
            self.after_agents()
        }
    }

    pub fn after_agents(&self) -> Step {
        if self.pasted.wanted {
            Step::Json
        } else {
            Step::Name
        }
    }

    /// Asks for JSON and not for each part.
    pub fn ask_json(&mut self) {
        self.pasted.wanted = true;
        self.step = if self.step == Step::Agents {
            Step::Agents
        } else {
            Step::Json
        };
    }

    pub fn asks_scope(&self) -> bool {
        self.targets.ticked().any(asks_scope)
    }

    fn scope_or_review(&self) -> Step {
        if self.asks_scope() {
            Step::Scope
        } else {
            Step::Review
        }
    }

    /// Why a ticked agent does not get the server on review: it cannot hold it (BR-mcp-15).
    pub fn cannot(&self, tool: Tool) -> Option<String> {
        holds(agent(tool), &self.server().target).err()
    }

    /// The ticked agents that are still to get the server.
    pub fn takers(&self) -> Vec<Tool> {
        let ticked = self.targets.ticked();
        ticked
            .filter(|tool| !self.added.contains(tool) && self.cannot(*tool).is_none())
            .collect()
    }

    /// Goes to the next pasted server. False when there is none.
    pub fn next_pasted(&mut self) -> bool {
        let Some(mut server) = self.pasted.rest.pop_front() else {
            return false;
        };
        split_pasted(&mut server.target);
        self.pasted.at += 1;
        self.added.clear();
        self.sent = false;
        self.scope = None;
        self.web = matches!(server.target, NewMcpTarget::Web { .. });
        self.sse = matches!(
            server.target,
            NewMcpTarget::Web {
                transport: WebTransport::Sse,
                ..
            }
        );
        // The name typed before stays for a server that has none.
        let named = server.name.is_some();
        if let Some(name) = &server.name {
            self.name = Input(name.clone());
        }
        self.pasted.server = Some(server);
        self.step = if named {
            self.scope_or_review()
        } else {
            Step::Name
        };
        true
    }

    /// The field the current step types into.
    pub fn field(&mut self) -> Option<&mut Input> {
        match self.step {
            Step::Json => Some(&mut self.pasted.typed),
            Step::Name => Some(&mut self.name),
            Step::Target => Some(&mut self.target),
            Step::Key => Some(&mut self.key),
            Step::Value => Some(&mut self.value),
            Step::Agents | Step::Kind | Step::Scope | Step::Review => None,
        }
    }

    /// Takes typed or pasted text. In a variable or header, what follows `=` or `:` goes to the
    /// hidden value at once, so that a whole `NAME=value` never stands in the open. A value with
    /// no name before it is not taken, and the reason returned.
    pub fn type_text(&mut self, text: &str) -> Option<&'static str> {
        let separator = if self.web { ':' } else { '=' };
        if self.step == Step::Key
            && let Some((name, value)) = text.split_once(separator)
        {
            if self.key.0.trim().is_empty() && name.trim().is_empty() {
                return Some(if self.web {
                    "A header's name comes before the colon."
                } else {
                    "A variable's name comes before =."
                });
            }
            self.key.0.push_str(name);
            self.value.0 = value.to_owned();
            self.step = Step::Value;
        } else if let Some(field) = self.field() {
            field.0.push_str(text);
        }
        None
    }

    /// Goes on from a typed step. The reason when what is there will not do.
    pub fn next(&mut self) -> Option<&'static str> {
        match self.step {
            Step::Name => {
                let name = self.name.0.trim();
                if !is_server_name(name) {
                    return Some("A name holds letters, numbers, - and _.");
                }
                self.step = if self.pasted.server.is_some() {
                    self.scope_or_review()
                } else {
                    Step::Kind
                };
            }
            Step::Target => {
                let target = self.target.0.trim();
                let none = if self.web {
                    !is_server_address(target)
                } else {
                    CommandLine::read(target).words.is_empty()
                };
                if none {
                    return Some(if self.web {
                        "The address starts with https:// or http:// and holds no spaces."
                    } else {
                        "Type the command that starts the server."
                    });
                }
                self.step = Step::Key;
            }
            Step::Key if self.key.0.trim().is_empty() => {
                self.step = self.scope_or_review();
            }
            Step::Key => self.step = Step::Value,
            Step::Value => {
                let name = std::mem::take(&mut self.key.0).trim().to_owned();
                self.pairs.push((name, std::mem::take(&mut self.value)));
                self.step = Step::Key;
            }
            Step::Agents | Step::Json | Step::Kind | Step::Scope | Step::Review => {}
        }
        None
    }

    /// One step back. False at the first.
    pub fn back(&mut self) -> bool {
        let pasted = self.pasted.server.is_some();
        self.step = match self.step {
            Step::Name if pasted => {
                self.pasted.forget();
                Step::Json
            }
            Step::Agents => return false,
            Step::Name | Step::Json if self.asks_agents() => Step::Agents,
            Step::Name | Step::Json => return false,
            Step::Scope if pasted => Step::Name,
            Step::Review if pasted && !self.asks_scope() => Step::Name,
            Step::Kind => Step::Name,
            Step::Target => Step::Kind,
            Step::Key => match self.pairs.pop() {
                Some((name, value)) => {
                    (self.key.0, self.value) = (name, value);
                    Step::Value
                }
                None => Step::Target,
            },
            Step::Value => Step::Key,
            Step::Scope => Step::Key,
            Step::Review if self.asks_scope() => Step::Scope,
            Step::Review => Step::Key,
        };
        true
    }

    pub fn server(&self) -> NewMcpServer {
        let transport = if self.sse {
            WebTransport::Sse
        } else {
            WebTransport::Http
        };
        let new = |target| NewMcpServer {
            name: self.name.0.trim().to_owned(),
            scope: self.scope.unwrap_or(McpScope::User),
            target,
        };
        if let Some(pasted) = &self.pasted.server {
            let mut target = pasted.target.clone();
            if let NewMcpTarget::Web { transport: old, .. } = &mut target {
                *old = transport;
            }
            return new(target);
        }
        let pairs = self.pairs.iter().map(|(name, value)| {
            // `Authorization: Bearer x` is typed with a space after the colon.
            let value = if self.web {
                value.0.trim_start()
            } else {
                &value.0
            };
            (name.clone(), value.to_owned())
        });
        let target = if self.web {
            NewMcpTarget::Web {
                transport,
                address: self.target.0.trim().to_owned(),
                headers: pairs.collect(),
            }
        } else {
            let line = CommandLine::read(&self.target.0);
            let mut words = line.words.into_iter();
            NewMcpTarget::Command {
                program: words.next().unwrap_or_default(),
                args: words.collect(),
                env: variables(line.vars, pairs),
            }
        };
        new(target)
    }
}

/// A change in words.
#[derive(Debug, Default)]
pub(super) struct Words {
    /// While it runs.
    pub label: String,
    /// Once it went well.
    pub done: String,
    /// For a question about it, with the tool that makes it.
    pub change: String,
}

/// To do, doing and done.
type Verb = [&'static str; 3];

const ADD: Verb = ["add", "Adding", "Added"];
const REMOVE: Verb = ["remove", "Removing", "Removed"];
const TURN_ON: Verb = ["turn on", "Turning on", "Turned on"];
const TURN_OFF: Verb = ["turn off", "Turning off", "Turned off"];
const UPDATE: Verb = ["update", "Updating", "Updated"];

/// `None` for a job that changes nothing. `named` says what a plugin is called.
fn words<'a>(job: &'a Job, named: impl Fn(Tool, &'a str) -> &'a str) -> Option<Words> {
    let (change, tools) = match job {
        Job::Change { change, tools } => (change, tools),
        Job::Skill(change) => return Some(change.words()),
        _ => return None,
    };
    let first = *tools.first()?;
    // The kind stands before the name: in the question, and on the screen where it says more.
    let ([does, doing, did], kind, shown_kind, what) = match change {
        Change::Plugin(action) => {
            let (verb, id) = match action {
                PluginAction::Add(id) => (ADD, id),
                PluginAction::Remove(id) => (REMOVE, id),
                PluginAction::Enable(id) => (TURN_ON, id),
                PluginAction::Disable(id) => (TURN_OFF, id),
                PluginAction::Update(id) => (UPDATE, id),
            };
            (verb, "", "", named(first, id))
        }
        Change::PluginFrom(source) => (ADD, "", "", source.as_str()),
        Change::Marketplace(action) => {
            let (verb, what) = match action {
                MarketplaceAction::Add(from) => (ADD, from),
                MarketplaceAction::Remove(name) => (REMOVE, name),
                MarketplaceAction::Update(name) => (UPDATE, name),
            };
            (verb, "marketplace ", "marketplace ", what.as_str())
        }
        Change::Server(action) => {
            let (verb, name) = match action {
                McpAction::Add(new) => (ADD, &new.name),
                McpAction::Remove { name, .. } => (REMOVE, name),
                McpAction::Enable { name, .. } => (TURN_ON, name),
                McpAction::Disable { name, .. } => (TURN_OFF, name),
            };
            (verb, "server ", "", name.as_str())
        }
    };
    // A marketplace's source can hold a token; a name or an id is shown as it is.
    let what = shown_source(what);
    let agents: Vec<&str> = tools.iter().map(|&tool| tool_name(tool)).collect();
    Some(Words {
        label: format!("{doing} {shown_kind}{what}…"),
        done: format!("{did} {shown_kind}{what}."),
        change: format!("{}: {does} {kind}{what}", agents.join(", ")),
    })
}

impl Library {
    pub(super) fn restart_form(&mut self, own: Option<Tool>) {
        let can = self.agents.iter().copied();
        let can = can.filter(|&tool| agent(tool).mcp.here().is_some());
        self.form.restart(own, can);
        self.tabs[Tab::Add as usize] = Cursor::default();
    }

    /// Adds the server on review to the ticked agents that can hold it.
    pub(super) fn add_server(&mut self) {
        let tools = self.form.takers();
        if tools.is_empty() {
            return;
        }
        let change = Change::Server(McpAction::Add(self.form.server()));
        if self.start(Job::Change { change, tools }) {
            self.form.sent = true;
        }
    }

    pub(super) fn side(&self, tool: Tool) -> Option<&Side> {
        self.sides.iter().find(|side| side.tool == tool)
    }

    pub(super) fn side_mut(&mut self, tool: Tool) -> Option<&mut Side> {
        self.sides.iter_mut().find(|side| side.tool == tool)
    }

    pub(super) fn plugin(&self, tool: Tool, id: &str) -> Option<&Plugin> {
        let rows = self.side(tool)?.installed.rows();
        rows.iter().find(|p| p.id == id)
    }

    pub(super) fn offer(&self, tool: Tool, id: &str) -> Option<&AvailablePlugin> {
        let rows = self.side(tool)?.offers.rows();
        rows.iter().find(|p| p.id == id)
    }

    pub(super) fn server(&self, tool: Tool, name: &str, scope: McpScope) -> Option<&McpServer> {
        let rows = self.side(tool)?.servers.rows();
        rows.iter().find(|s| s.name == name && s.scope == scope)
    }

    /// A plugin's name, or its id when no list holds it.
    fn plugin_name<'a>(&'a self, tool: Tool, id: &'a str) -> &'a str {
        let installed = self.plugin(tool, id).map(|p| p.name.as_str());
        let name = installed.or_else(|| self.offer(tool, id).map(|o| o.name.as_str()));
        name.unwrap_or(id)
    }

    pub(super) fn busy_note(&self) -> Option<String> {
        let busy = self.busy.as_ref()?;
        Some(format!("Wait (ctrl+c stops it): {}", busy.label))
    }

    /// The permit of the change just started, to go with its job.
    pub fn take_permit(&mut self) -> Option<Permit> {
        self.busy.as_mut()?.permit.take()
    }

    /// Starts a change, unless something is running here or a change anywhere. True when it
    /// started.
    pub(super) fn start(&mut self, job: Job) -> bool {
        if let Some(note) = self.busy_note() {
            self.note = Some(note);
            return false;
        }
        let Some(permit) = self.changes.take() else {
            self.note = Some("A change is still running.".into());
            return false;
        };
        let words = words(&job, |tool, id| self.plugin_name(tool, id));
        let Words {
            label,
            done,
            change,
        } = words.unwrap_or_default();
        self.busy = Some(Busy {
            label,
            done,
            change: Some(change),
            permit: Some(permit),
            since: Instant::now(),
            seconds: 0,
        });
        self.note = None;
        self.jobs.push(job);
        true
    }

    pub(super) fn start_check(&mut self) {
        if let Some(note) = self.busy_note() {
            self.note = Some(note);
            return;
        }
        let picked = self.picked;
        let side = self.sides.iter_mut().find(|s| Some(s.tool) == picked);
        let Some(side) = side.filter(|s| !s.servers.rows().is_empty()) else {
            self.note = Some("There is no server to check.".into());
            return;
        };
        side.checks = Some(Load::Waiting);
        self.jobs.push(Job::Check(side.tool));
        self.busy = Some(Busy::looking("Checking the servers…", "Checked."));
    }

    pub(super) fn installed(&mut self, tool: Tool, result: Result<Listing, PluginError>) {
        let load = Load::of(result, |list| match list {
            Listing::Plugins(mut all) => {
                all.sort_by_key(|p| (p.name.to_lowercase(), p.id.clone()));
                // One row for a plugin that is installed for more than one place.
                all.dedup_by(|a, b| a.id == b.id);
                Load::Listed(all)
            }
            Listing::Unknown(raw) => Load::Unknown(raw),
        });
        if let Some(side) = self.side_mut(tool) {
            side.installed = load;
            side.reading = false;
        }
    }

    pub(super) fn catalog(&mut self, tool: Tool, result: Result<Catalog, PluginError>) {
        let load = Load::of(result, |list| match list {
            Catalog::Plugins(mut all) => {
                all.sort_by_key(|p| (p.name.to_lowercase(), p.id.clone()));
                Load::Listed(all)
            }
            Catalog::Unknown(raw) => Load::Unknown(raw),
        });
        if let Some(side) = self.side_mut(tool) {
            side.offers = load;
        }
    }

    pub(super) fn marketplaces(&mut self, tool: Tool, result: Result<Marketplaces, PluginError>) {
        let load = Load::of(result, |list| match list {
            Marketplaces::Listed(all) => Load::Listed(all),
            Marketplaces::Unknown(raw) => Load::Unknown(raw),
        });
        if let Some(side) = self.side_mut(tool) {
            side.sources = load;
        }
    }

    pub(super) fn servers(&mut self, tool: Tool, result: Result<McpListing, PluginError>) {
        let load = Load::of(result, |list| match list {
            McpListing::Servers(all) => Load::Listed(all),
            McpListing::Unknown => Load::Unknown(String::new()),
        });
        if let Some(side) = self.side_mut(tool) {
            side.servers = load;
        }
    }

    pub(super) fn checked(&mut self, tool: Tool, result: Result<McpChecks, PluginError>) {
        let load = Load::of(result, |list| match list {
            McpChecks::Results(all) => Load::Listed(all),
            McpChecks::Unknown => Load::Unknown(String::new()),
        });
        if let Some(side) = self.side_mut(tool) {
            side.checks = Some(load);
        }
        if let Some(busy) = self.busy.take_if(|busy| !busy.is_change()) {
            self.note = Some(busy.done);
        }
    }

    pub(super) fn done(&mut self, change: ChangeName, results: Vec<(Tool, Result<(), String>)>) {
        let Some(busy) = self.busy.take_if(|busy| busy.is_change()) else {
            return;
        };
        let all_done = results.iter().all(|(_, result)| result.is_ok());
        let tools: Vec<Tool> = results.iter().map(|&(tool, _)| tool).collect();
        let went_well = results.iter().filter(|(_, result)| result.is_ok());
        let added: Vec<Tool> = went_well.map(|&(tool, _)| tool).collect();
        let results = results.into_iter();
        let results = results.map(|(tool, result)| (tool_name(tool).to_owned(), result));
        self.tell(busy, results.collect());
        if change == ChangeName::Server && std::mem::take(&mut self.form.sent) {
            self.form.added.extend(added);
            if all_done && !self.form.next_pasted() {
                let own = self.form.own;
                self.restart_form(own);
                // Only from the form: wherever else the user went, they stay.
                if self.stack.is_empty() && self.on_form() {
                    self.switch_tab(Tab::Servers);
                }
            }
        }
        for tool in tools {
            // What the last check said may no longer hold.
            if change == ChangeName::Server
                && let Some(side) = self.side_mut(tool)
            {
                side.checks = None;
            }
            self.list(tool);
        }
    }

    /// Shows how a change went for each it was made for.
    pub(super) fn tell(&mut self, busy: Busy, results: Vec<(String, Result<(), String>)>) {
        // A note to wait for it has had its day.
        self.note = None;
        match results.as_slice() {
            [(_, Ok(()))] => self.note = Some(busy.done),
            [(_, Err(why))] if why == CANCELLED => self.note = Some(why.clone()),
            [(_, Err(why))] => self.push(Screen::Error(why.clone())),
            _ => self.push(Screen::Results {
                what: busy.change.unwrap_or_default(),
                results,
            }),
        }
    }

    /// Closes what is open about something that is gone from its list.
    pub(super) fn prune(&mut self) {
        // Only a list that was read can say that a thing is gone.
        fn gone<T>(load: &Load<T>, is: impl Fn(&T) -> bool) -> bool {
            matches!(load, Load::Listed(rows) if !rows.iter().any(is))
        }
        let stale = self.stack.iter().position(|(screen, _)| match screen {
            // What can still be added has its page too.
            Screen::Plugin(tool, id) => self.side(*tool).is_some_and(|side| {
                gone(&side.installed, |p| p.id == *id)
                    && !matches!(side.offers, Load::Waiting)
                    && !side.offers.rows().iter().any(|p| p.id == *id)
            }),
            Screen::Source(tool, name) => self
                .side(*tool)
                .is_some_and(|side| gone(&side.sources, |s| s.name == *name)),
            Screen::Server(tool, name, scope) => self
                .side(*tool)
                .is_some_and(|side| gone(&side.servers, |s| s.name == *name && s.scope == *scope)),
            Screen::Skill(place, name) => gone(&self.skills.list, |s| {
                s.name == *name && s.place.path == *place
            }),
            _ => false,
        });
        if let Some(stale) = stale {
            let mut at = 0;
            self.stack.retain(|(screen, _)| {
                at += 1;
                at <= stale || matches!(screen, Screen::Error(_) | Screen::Results { .. })
            });
            self.hits.clear();
        }
    }
}

/// How a server is reached, in one line.
pub(super) fn target_line(target: &McpTarget) -> String {
    match target {
        McpTarget::Command {
            program,
            argument_count: 0,
        } => program.clone(),
        McpTarget::Command {
            program,
            argument_count,
        } => format!("{program} (+{argument_count} arguments)"),
        McpTarget::Web { address } => address.clone(),
    }
}

/// How the server being added is shown before it is added: never an argument, and of an address
/// only the scheme and host, because a key can stand anywhere else (BR-mcp-06).
pub(super) fn new_target_line(target: &NewMcpTarget) -> String {
    match target {
        NewMcpTarget::Command { program, args, .. } => target_line(&McpTarget::Command {
            program: shown_program(program),
            argument_count: args.len(),
        }),
        NewMcpTarget::Web { address, .. } => shown_address(address),
    }
}
