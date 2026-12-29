//! What the Plugins section knows and asks for. `tb-app` runs the tools and hands back what they
//! say; `plugins_view` draws it.

/// The tool a plugin belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PluginTool {
    Claude,
    Codex,
}

impl PluginTool {
    pub fn name(self) -> &'static str {
        match self {
            Self::Claude => "Claude",
            Self::Codex => "Codex",
        }
    }
}

/// An installed plugin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginRow {
    pub id: String,
    pub name: String,
    pub version: Option<String>,
    pub enabled: bool,
    /// It belongs to the Claude account and is changed only in the browser (BH-plug-04).
    pub account: bool,
}

/// A plugin that can be added.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginOffer {
    pub id: String,
    pub name: String,
    pub about: Option<String>,
    pub marketplace: String,
}

/// A marketplace plugins come from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginSource {
    pub name: String,
    pub from: Option<String>,
}

/// One list of a tool, as far as it is known.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum PluginPart<T> {
    #[default]
    Waiting,
    Listed(Vec<T>),
    /// The tool's error, or output in a format this version does not know. Shown as it is.
    Text(String),
}

/// A change to make with a tool.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PluginCommand {
    Add(String),
    Remove(String),
    Enable(String),
    Disable(String),
    Update(String),
    AddSource(String),
    RemoveSource(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PluginRequest {
    /// List everything again.
    List,
    Run(PluginTool, PluginCommand),
    /// Stop what is running.
    Cancel,
    /// Open the page for account plugins.
    Manage,
    /// Start Claude Code's own sign-in (BR-plug-05).
    SignIn,
}

/// What `tb-app` has to say.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PluginUpdate {
    /// The tools on this computer. Codex is there only when installed (BR-plug-02).
    Tools(Vec<PluginTool>),
    /// The tool is not installed.
    Missing(PluginTool),
    Installed(PluginTool, PluginPart<PluginRow>),
    Offers(PluginTool, PluginPart<PluginOffer>),
    Sources(PluginTool, PluginPart<PluginSource>),
    /// How a change or an action went: done, or what went wrong (BR-plug-07).
    Result(Result<String, String>),
    /// Nothing is running any more.
    Idle,
}

#[derive(Debug, Default)]
pub(crate) struct Side {
    pub missing: bool,
    pub installed: PluginPart<PluginRow>,
    pub offers: PluginPart<PluginOffer>,
    pub sources: PluginPart<PluginSource>,
    /// The marketplace being typed.
    pub new_source: String,
}

#[derive(Debug, Default)]
pub(crate) struct State {
    /// The one tool `/plugins claude` or `/plugins codex` asked for.
    pub only: Option<PluginTool>,
    pub sides: Vec<(PluginTool, Side)>,
    /// A list was asked for since the section was opened.
    pub asked: bool,
    /// What is running.
    pub busy: Option<String>,
    /// The last result, and whether it is a failure.
    pub outcome: Option<(String, bool)>,
    /// Scroll to the result in the next frame.
    pub reveal: bool,
    pub filter: String,
    /// The removal waiting for a yes (BR-plug-08).
    pub confirm: Option<(PluginTool, PluginCommand)>,
    /// The question has not had the focus yet.
    pub focus_confirm: bool,
    /// After a removal: the rows that can take the keyboard, the nearest first.
    pub refocus: Option<(PluginTool, Vec<PluginCommand>)>,
    /// The sign-in notice is showing (BR-plug-06).
    pub sign_in: bool,
}

impl State {
    /// Settings was opened: the tools may have changed since.
    pub fn reopen(&mut self) {
        self.only = None;
        self.confirm = None;
        self.sign_in = false;
        self.refocus = None;
        if self.busy.is_none() {
            self.asked = false;
            self.outcome = None;
        }
    }

    /// Closes an open question. False when there was none.
    pub fn dismiss(&mut self) -> bool {
        let confirm = self.confirm.take().is_some();
        let sign_in = std::mem::take(&mut self.sign_in);
        confirm || sign_in
    }

    fn side(&mut self, tool: PluginTool) -> Option<&mut Side> {
        let found = self.sides.iter_mut().find(|(t, _)| *t == tool);
        found.map(|(_, side)| side)
    }

    pub fn update(&mut self, update: PluginUpdate) {
        match update {
            PluginUpdate::Tools(tools) => {
                // What was listed stays until the new list is here.
                let mut old = std::mem::take(&mut self.sides);
                self.sides = tools
                    .into_iter()
                    .map(|tool| {
                        let at = old.iter().position(|(t, _)| *t == tool);
                        let side = at.map_or_else(Side::default, |i| old.swap_remove(i).1);
                        (tool, side)
                    })
                    .collect();
                if let Some(only) = self.only
                    && self.sides.iter().all(|(t, _)| *t != only)
                {
                    self.only = None;
                    self.outcome = Some((format!("{} is not installed.", only.name()), true));
                }
            }
            PluginUpdate::Missing(tool) => {
                if let Some(side) = self.side(tool) {
                    *side = Side {
                        missing: true,
                        ..Side::default()
                    };
                }
            }
            PluginUpdate::Installed(tool, part) => {
                if let Some(side) = self.side(tool) {
                    side.missing = false;
                    side.installed = part;
                }
            }
            PluginUpdate::Offers(tool, part) => {
                if let Some(side) = self.side(tool) {
                    side.offers = part;
                }
            }
            PluginUpdate::Sources(tool, part) => {
                if let Some(side) = self.side(tool) {
                    side.sources = part;
                }
            }
            PluginUpdate::Result(result) => {
                self.reveal = result.is_err();
                self.outcome = Some(match result {
                    Ok(text) => (text, false),
                    Err(text) => (text, true),
                });
            }
            PluginUpdate::Idle => self.busy = None,
        }
    }
}
