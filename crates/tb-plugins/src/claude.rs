//! `claude plugin`.

use std::path::PathBuf;

use serde::Deserialize;

use crate::catalog::parse_catalog;
use crate::{
    Catalog, Limits, Listing, Origin, Plugin, PluginAction, PluginAdapter, PluginError, Tool,
    change, process,
};

pub struct Claude {
    /// An empty path, or one with no file, lists as [`PluginError::NotInstalled`].
    pub program: PathBuf,
    pub limits: Limits,
}

/// One entry of `claude plugin list --json`. Fields this version does not know are ignored.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    id: String,
    enabled: bool,
    version: Option<String>,
    scope: Option<String>,
    display_name: Option<String>,
}

fn parse(text: String) -> Listing {
    let Ok(entries) = serde_json::from_str::<Vec<Entry>>(&text) else {
        return Listing::Unknown(text);
    };
    Listing::Plugins(
        entries
            .into_iter()
            .map(|e| Plugin {
                tool: Tool::Claude,
                name: e.display_name.unwrap_or_else(|| crate::short_name(&e.id)),
                version: e.version.filter(|v| v != "unknown"),
                enabled: e.enabled,
                origin: match e.scope.as_deref() {
                    Some("synced") => Origin::Account,
                    _ => Origin::Local,
                },
                id: e.id,
            })
            .collect(),
    )
}

impl Claude {
    fn command(&self, args: &[&str]) -> Result<String, PluginError> {
        process::run(Tool::Claude, &self.program, args, &self.limits)
    }
}

impl PluginAdapter for Claude {
    fn tool(&self) -> Tool {
        Tool::Claude
    }

    fn canceller(&self) -> crate::Cancel {
        self.limits.cancel.clone()
    }

    fn list(&self) -> Result<Listing, PluginError> {
        self.command(&["plugin", "list", "--json"]).map(parse)
    }

    fn run(&self, action: &PluginAction) -> Result<(), PluginError> {
        let verb = match action {
            PluginAction::Add(_) => "install",
            PluginAction::Remove(_) => "uninstall",
            PluginAction::Enable(_) => "enable",
            PluginAction::Disable(_) => "disable",
            PluginAction::Update(_) => "update",
        };
        // No `--yes`: a tool that asks to be confirmed fails with what it asks.
        change(self, action, |id| {
            self.command(&["plugin", verb, id]).map(drop)
        })
    }

    fn available(&self) -> Result<Catalog, PluginError> {
        self.command(&["plugin", "list", "--available", "--json"])
            .map(|text| parse_catalog(Tool::Claude, text))
    }
}
