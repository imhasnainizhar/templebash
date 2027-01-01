//! The plugin, MCP and skill screen drawn over one view (BH-plug-09 to BH-plug-14, rules/mcp.md): a
//! state machine that takes keys, paste, the mouse and what jobs answered, and draws cells. It
//! runs nothing itself: [`Library::take_jobs`] says what to run.

mod agents;
#[cfg(test)]
mod agents_tests;
mod command;
mod draw;
mod input;
mod jobs;
#[cfg(all(test, unix))]
mod jobs_tests;
mod json_step;
#[cfg(test)]
mod json_tests;
#[cfg(all(test, unix))]
mod lane_tests;
#[cfg(test)]
mod order_tests;
#[cfg(test)]
mod review_tests;
#[cfg(test)]
mod screen_tests;
mod skills;
#[cfg(test)]
mod skills_tests;
mod state;
mod targets;
#[cfg(test)]
mod tests;
mod view;
#[cfg(test)]
mod wait_tests;

use jobs::CANCELLED;
pub use jobs::{Changes, Runner, Tools};
use tb_core::geom::GridSize;
use tb_plugins::{
    Catalog, Listing, MarketplaceAction, Marketplaces, McpAction, McpChecks, McpListing,
    PluginAction, PluginError, Tool, agent, agents,
    skills::{Skill, SkillPlace, Staged},
};

use skills::Skills;
pub use skills::{Preview, SkillChange};
use state::{Busy, Cursor, Form, Hit, Input, Screen, Side, Tab};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Plugins,
    Mcp,
    Skills,
}

/// What a key or a click leaves to do with the screen itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Stay,
    /// Show the shell again.
    Close,
}

/// Work for the caller, started in the order given; only changes, and two of the same list, must
/// end in it. The comment names the answer to hand back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Job {
    /// `PluginAdapter::list` → [`Update::Installed`].
    ListPlugins(Tool),
    /// `PluginAdapter::available` → [`Update::Catalog`].
    ListCatalog(Tool),
    /// `PluginAdapter::marketplaces` → [`Update::Marketplaces`].
    ListMarketplaces(Tool),
    /// `McpAdapter::servers` → [`Update::Servers`].
    ListServers(Tool),
    /// `McpAdapter::check` → [`Update::Checks`].
    Check(Tool),
    /// The change, for one agent after the other → [`Update::Done`].
    Change { change: Change, tools: Vec<Tool> },
    /// The skills of this computer → [`Update::Skills`].
    ListSkills,
    /// Fetch the skills of a folder or a git address to be looked at → [`Update::Staged`].
    /// Nothing is changed yet.
    Stage(String),
    /// Install or remove a skill → [`Update::SkillDone`].
    Skill(SkillChange),
    /// Open this address in the browser.
    Open(&'static str),
    /// Run `claude auth login` in a new tab (BR-plug-05).
    SignIn,
    /// Run `mcp_login(tool, name)` in a new tab (BH-mcp-08).
    McpSignIn(Tool, String),
    /// Stop the change that is running. What was cancelled still answers.
    Cancel,
    /// Stop the check or the fetch that is running. What was cancelled still answers.
    CancelLook,
}

/// What is changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    /// `PluginAdapter::run`.
    Plugin(PluginAction),
    /// `PluginAdapter::add_from`: the user has seen this address or folder and said yes.
    PluginFrom(String),
    /// `PluginAdapter::run_marketplace`.
    Marketplace(MarketplaceAction),
    /// `McpAdapter::run`.
    Server(McpAction),
}

impl Change {
    fn name(&self) -> ChangeName {
        match self {
            Self::Plugin(_) | Self::PluginFrom(_) => ChangeName::Plugin,
            Self::Marketplace(_) => ChangeName::Marketplace,
            Self::Server(_) => ChangeName::Server,
        }
    }
}

/// The kind of a change, without what was typed for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangeName {
    Plugin,
    Marketplace,
    Server,
}

/// What a job answered.
#[derive(Debug)]
pub enum Update {
    Installed(Tool, Result<Listing, PluginError>),
    Catalog(Tool, Result<Catalog, PluginError>),
    Marketplaces(Tool, Result<Marketplaces, PluginError>),
    Servers(Tool, Result<McpListing, PluginError>),
    Checks(Tool, Result<McpChecks, PluginError>),
    /// How a change went for each agent (BR-plug-07, BR-plug-20, BR-mcp-10).
    Done {
        change: ChangeName,
        results: Vec<(Tool, Result<(), String>)>,
    },
    /// Every folder skills are read from, and what is in them.
    Skills(Vec<SkillPlace>, Vec<Skill>),
    Staged(Result<Staged, String>),
    /// How a skill's change went in each place (BR-skill-09).
    SkillDone(Vec<(SkillPlace, Result<(), String>)>),
}

/// The screen of one view.
#[derive(Debug)]
pub struct Library {
    page: Page,
    /// Every agent the screen knows, shown or only offered as a target.
    sides: Vec<Side>,
    /// The agents installed on this computer.
    agents: Vec<Tool>,
    /// The one agent the screen was opened for.
    start: Option<Tool>,
    /// The agent whose MCP screen is on show.
    picked: Option<Tool>,
    tab: Tab,
    /// Where the list of each tab was left.
    tabs: [Cursor; 6],
    /// What is open over the list, the way back last.
    stack: Vec<(Screen, Cursor)>,
    query: Input,
    form: Form,
    skills: Skills,
    busy: Option<Busy>,
    /// Where leave for a change comes from.
    changes: Changes,
    /// One line about the last thing done, until the next key or click.
    note: Option<String>,
    /// Why what was typed into the form will not do, until the next key or click.
    refusal: Option<String>,
    jobs: Vec<Job>,
    /// What can be clicked, as last drawn.
    hits: Vec<Hit>,
    /// The size last drawn, and the lines of it the list had.
    size: GridSize,
    page_rows: usize,
    /// The highlighted row is scrolled out of sight.
    hidden: bool,
    /// The rows that the list had when last drawn, and its lines, when those are more.
    long: Option<(std::ops::Range<u16>, usize)>,
}

impl Library {
    /// `installed` are the agents of this computer. `start` is the one asked for by its word,
    /// which may be missing: then the screen says so.
    pub fn new(page: Page, start: Option<Tool>, installed: Vec<Tool>) -> Self {
        let wanted = agents().iter().filter(|a| {
            let there = installed.contains(&a.tool);
            start == Some(a.tool)
                || match page {
                    Page::Plugins => there && a.plugins.here().is_some(),
                    // The agent list names every one, also those that do it elsewhere.
                    Page::Mcp => there && start.is_none(),
                    Page::Skills => there && a.skills.here().is_some() && start.is_none(),
                }
        });
        let mut library = Self {
            page,
            sides: wanted.map(|a| Side::new(a.tool)).collect(),
            agents: installed,
            start,
            picked: start,
            tab: match page {
                Page::Plugins | Page::Skills => Tab::Installed,
                Page::Mcp if start.is_none() => Tab::Agents,
                Page::Mcp => Tab::Servers,
            },
            tabs: Default::default(),
            stack: Vec::new(),
            query: Input::default(),
            form: Form::default(),
            skills: Skills::default(),
            busy: None,
            changes: Changes::default(),
            note: None,
            refusal: None,
            jobs: Vec::new(),
            hits: Vec::new(),
            size: GridSize::default(),
            page_rows: 1,
            hidden: false,
            long: None,
        };
        library.restart_form(start);
        // Nothing asks about an agent this screen can do nothing for, so note here that it is
        // missing.
        let asked = |t: &Tool| page != Page::Skills && library.supports(*t);
        if let Some(tool) = start.filter(|t| !library.agents.contains(t) && !asked(t))
            && let Some(side) = library.sides.iter_mut().find(|s| s.tool == tool)
        {
            side.installed = state::Load::Missing;
        }
        library.refresh();
        library
    }

    /// For a scrollbar: the rows of the list as last drawn, its lines, and the first one shown.
    /// `None` when all of it is in sight.
    pub fn scrolled(&self) -> Option<(std::ops::Range<u16>, usize, usize)> {
        let (rows, lines) = self.long.clone()?;
        Some((rows, lines, self.cursor().scroll))
    }

    /// Shows the list from the line `first`, as the wheel does.
    pub fn scroll_to_line(&mut self, first: usize) {
        let cursor = self.cursor_mut();
        cursor.scroll = first;
        cursor.free = true;
    }

    /// Makes this screen take turns with all who hold `changes`.
    pub fn share_changes(&mut self, changes: Changes) {
        self.changes = changes;
    }

    /// What to run now, each only once.
    pub fn take_jobs(&mut self) -> Vec<Job> {
        std::mem::take(&mut self.jobs)
    }

    /// Something runs: a change, or a check.
    pub fn busy(&self) -> bool {
        self.busy.is_some()
    }

    /// The change that is running, in words: closing the window now would cut it off.
    pub fn running(&self) -> Option<String> {
        self.busy.as_ref()?.change()
    }

    /// Lists everything again.
    pub fn refresh(&mut self) {
        if self.page == Page::Skills {
            self.jobs.push(Job::ListSkills);
            return;
        }
        // Plugins of an agent not shown are listed again only if a pick list has asked for them;
        // the list of agents counts the servers of each.
        let asked = self.sides.iter().filter(|s| match self.page {
            Page::Plugins => self.shows(s.tool) || !matches!(s.offers, state::Load::Waiting),
            Page::Mcp | Page::Skills => self.start.is_none_or(|start| start == s.tool),
        });
        for tool in asked.map(|s| s.tool).collect::<Vec<_>>() {
            self.list(tool);
        }
    }

    /// Counts the seconds of what runs. True when the screen must be drawn again.
    pub fn count_seconds(&mut self, now: std::time::Instant) -> bool {
        self.busy.as_mut().is_some_and(|busy| busy.count(now))
    }

    /// One line about something done for the screen, until the next key or click.
    pub fn say(&mut self, line: String) {
        self.note = Some(line);
    }

    /// Takes what a job answered.
    pub fn update(&mut self, update: Update) {
        match update {
            Update::Installed(tool, result) => {
                self.installed(tool, result);
                // With the offers from before: they say what was just removed has gone.
                self.fill_targets();
                self.prune();
                if let Some(held) = self.side_mut(tool).and_then(|side| side.held.take()) {
                    self.catalog(tool, held);
                }
            }
            Update::Catalog(tool, result) => match self.side_mut(tool) {
                // Read again, the offers can answer first, and what was just added would then be
                // in neither list.
                Some(side) if side.reading && !matches!(side.installed, state::Load::Waiting) => {
                    side.held = Some(result);
                }
                _ => self.catalog(tool, result),
            },
            Update::Marketplaces(tool, result) => self.marketplaces(tool, result),
            Update::Servers(tool, result) => self.servers(tool, result),
            Update::Checks(tool, result) => self.checked(tool, result),
            Update::Done { change, results } => self.done(change, results),
            Update::Skills(places, skills) => self.skills.listed(places, skills),
            Update::Staged(result) => self.staged(result),
            Update::SkillDone(results) => self.skill_done(results),
        }
        self.fill_targets();
        self.prune();
    }

    /// The tab with the form that adds a server is chosen.
    fn on_form(&self) -> bool {
        self.page == Page::Mcp && self.tab == Tab::Add
    }

    /// The agent's own lists are on this screen.
    fn shows(&self, tool: Tool) -> bool {
        match self.page {
            Page::Plugins | Page::Skills => self.start.is_none_or(|start| start == tool),
            Page::Mcp => self.picked == Some(tool),
        }
    }

    /// Whether this screen can do anything for the agent here (BR-agent-03).
    fn supports(&self, tool: Tool) -> bool {
        match self.page {
            Page::Plugins => agent(tool).plugins.here().is_some(),
            Page::Mcp => agent(tool).mcp.here().is_some(),
            Page::Skills => agent(tool).skills.here().is_some(),
        }
    }

    /// The one agent on show, when it is all done somewhere else: where.
    fn elsewhere(&self) -> Option<String> {
        let tool = match self.page {
            Page::Plugins | Page::Skills => self.start?,
            Page::Mcp => self.picked?,
        };
        let a = agent(tool);
        let missing = self.side(tool).is_some_and(Side::missing);
        let (what, place) = match self.page {
            Page::Plugins => ("plugins", a.plugins.elsewhere()),
            Page::Mcp => ("MCP servers", a.mcp.elsewhere()),
            // Its folder is there also when the agent is not: only the agent's absence is told.
            Page::Skills if missing => return Some(a.missing.into()),
            Page::Skills => ("skills", a.skills.elsewhere()),
        };
        let place = place?;
        Some(if missing {
            a.missing.into()
        } else {
            format!("{}: {what} are managed {place}.", a.name)
        })
    }

    fn shown_sides(&self) -> impl Iterator<Item = &Side> {
        self.sides.iter().filter(|side| self.shows(side.tool))
    }

    fn shown_tools(&self) -> Vec<Tool> {
        self.shown_sides().map(|side| side.tool).collect()
    }

    fn list(&mut self, tool: Tool) {
        // A server can be added to an agent that is not on this screen.
        if !self.supports(tool) || self.side(tool).is_none() {
            return;
        }
        match self.page {
            Page::Plugins => {
                if let Some(side) = self.side_mut(tool) {
                    side.read_again();
                }
                self.jobs.extend([
                    Job::ListPlugins(tool),
                    Job::ListCatalog(tool),
                    Job::ListMarketplaces(tool),
                ]);
            }
            Page::Mcp => self.jobs.push(Job::ListServers(tool)),
            Page::Skills => {}
        }
    }
}
