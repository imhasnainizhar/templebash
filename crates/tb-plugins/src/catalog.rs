//! What can be added: the plugins the marketplaces offer.

use serde::Deserialize;

use crate::Tool;

/// A plugin a marketplace offers and that is not installed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AvailablePlugin {
    pub tool: Tool,
    /// What [`PluginAction::Add`](crate::PluginAction::Add) takes.
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub version: Option<String>,
    pub marketplace: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Catalog {
    Plugins(Vec<AvailablePlugin>),
    /// A format this version does not know. Show it and change nothing.
    Unknown(String),
}

/// One entry of the `available` list, in either tool's `plugin list --available --json`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Offer {
    plugin_id: String,
    name: String,
    marketplace_name: String,
    description: Option<String>,
    version: Option<String>,
    /// Codex only.
    install_policy: Option<String>,
}

pub(crate) fn parse_catalog(tool: Tool, text: String) -> Catalog {
    #[derive(Deserialize)]
    struct List {
        available: Vec<Offer>,
    }
    let Ok(list) = serde_json::from_str::<List>(&text) else {
        return Catalog::Unknown(text);
    };
    Catalog::Plugins(
        list.available
            .into_iter()
            .filter(|o| o.install_policy.as_deref() != Some("NOT_AVAILABLE"))
            .map(|o| AvailablePlugin {
                tool,
                id: o.plugin_id,
                name: o.name,
                description: o.description,
                version: o.version,
                marketplace: o.marketplace_name,
            })
            .collect(),
    )
}
