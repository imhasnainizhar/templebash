//! `codex plugin`, and the `config.toml` entry that turns a plugin on or off.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use serde::Deserialize;
use toml_edit::{DocumentMut, Item, Table, value};

use crate::catalog::{added, change_marketplace, parse_catalog};
use crate::{
    Catalog, Limits, Listing, Marketplace, MarketplaceAction, Marketplaces, Origin, Plugin,
    PluginAction, PluginAdapter, PluginError, Tool, change, process,
};

pub struct Codex {
    pub program: PathBuf,
    /// `~/.codex/config.toml`, where plugins are turned on and off.
    pub config: PathBuf,
    pub limits: Limits,
}

/// What `codex plugin list --json` prints. Fields this version does not know are ignored.
#[derive(Deserialize)]
struct List {
    installed: Vec<Entry>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    plugin_id: String,
    name: Option<String>,
    version: Option<String>,
    enabled: bool,
}

fn parse(text: String) -> Listing {
    let Ok(list) = serde_json::from_str::<List>(&text) else {
        return Listing::Unknown(text);
    };
    Listing::Plugins(
        list.installed
            .into_iter()
            .map(|e| Plugin {
                tool: Tool::Codex,
                name: e.name.unwrap_or_else(|| crate::short_name(&e.plugin_id)),
                version: e.version,
                enabled: e.enabled,
                origin: Origin::Local,
                id: e.plugin_id,
            })
            .collect(),
    )
}

/// What `codex plugin marketplace list --json` prints.
#[derive(Deserialize)]
struct Sources {
    marketplaces: Vec<Source>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Source {
    name: String,
    marketplace_source: Option<From>,
}

#[derive(Deserialize)]
struct From {
    source: String,
}

fn parse_marketplaces(text: String) -> Marketplaces {
    let Ok(list) = serde_json::from_str::<Sources>(&text) else {
        return Marketplaces::Unknown(text);
    };
    Marketplaces::Listed(
        list.marketplaces
            .into_iter()
            .map(|s| Marketplace {
                tool: Tool::Codex,
                name: s.name,
                source: s.marketplace_source.map(|from| from.source),
            })
            .collect(),
    )
}

/// What `codex plugin marketplace add --json` prints.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Added {
    marketplace_name: String,
}

impl Codex {
    fn command(&self, args: &[&str]) -> Result<String, PluginError> {
        process::run(Tool::Codex, &self.program, args, &self.limits)
    }
}

impl PluginAdapter for Codex {
    fn tool(&self) -> Tool {
        Tool::Codex
    }

    fn canceller(&self) -> crate::Cancel {
        self.limits.cancel.clone()
    }

    fn list(&self) -> Result<Listing, PluginError> {
        self.command(&["plugin", "list", "--json"]).map(parse)
    }

    fn run(&self, action: &PluginAction) -> Result<(), PluginError> {
        let command = |verb: &str, id: &str| self.command(&["plugin", verb, id]).map(drop);
        match action {
            PluginAction::Add(_) => change(self, action, |id| command("add", id)),
            PluginAction::Remove(_) => change(self, action, |id| command("remove", id)),
            PluginAction::Enable(_) => {
                change(self, action, |id| set_enabled(&self.config, id, true))
            }
            PluginAction::Disable(_) => {
                change(self, action, |id| set_enabled(&self.config, id, false))
            }
            // Codex refreshes whole marketplaces, not single plugins.
            PluginAction::Update(_) => Err(PluginError::Unsupported(Tool::Codex)),
        }
    }

    fn available(&self) -> Result<Catalog, PluginError> {
        self.command(&["plugin", "list", "--available", "--json"])
            .map(|text| parse_catalog(Tool::Codex, text))
    }

    fn marketplaces(&self) -> Result<Marketplaces, PluginError> {
        self.command(&["plugin", "marketplace", "list", "--json"])
            .map(parse_marketplaces)
    }

    fn run_marketplace(&self, action: &MarketplaceAction) -> Result<(), PluginError> {
        change_marketplace(self, action, || match action {
            MarketplaceAction::Add(source) => {
                let out = self.command(&["plugin", "marketplace", "add", "--json", source])?;
                added(&out, |a: Added| a.marketplace_name)
            }
            MarketplaceAction::Remove(name) => {
                self.command(&["plugin", "marketplace", "remove", name])?;
                Ok(name.clone())
            }
        })
    }
}

/// Writes `enabled` under `[plugins."<id>"]` and leaves everything else as it was.
fn set_enabled(config: &Path, id: &str, enabled: bool) -> Result<(), PluginError> {
    // A link, as dotfile managers make, stays a link.
    let config = fs::canonicalize(config).unwrap_or_else(|_| config.to_owned());
    let text = match fs::read_to_string(&config) {
        Ok(text) => text,
        Err(e) if e.kind() == io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e.into()),
    };
    let mut document: DocumentMut = text
        .parse()
        // Only the line number: the line itself can hold a token.
        .map_err(|e: toml_edit::TomlError| {
            let start = e.span().map_or(0, |span| span.start);
            let line = text.bytes().take(start).filter(|b| *b == b'\n').count() + 1;
            refused(&config, &format!("line {line}: {}", e.message()))
        })?;

    let plugins = document.entry("plugins").or_insert_with(|| {
        let mut table = Table::new();
        table.set_implicit(true);
        Item::Table(table)
    });
    let entry = plugins
        .as_table_like_mut()
        .ok_or_else(|| refused(&config, "`plugins` is not a table"))?
        .entry(id)
        .or_insert_with(toml_edit::table)
        .as_table_like_mut()
        .ok_or_else(|| refused(&config, "the plugin's entry is not a table"))?;
    match entry.get_mut("enabled").and_then(Item::as_value_mut) {
        Some(old) => {
            // Keeps a comment on the same line.
            let decor = old.decor().clone();
            *old = enabled.into();
            *old.decor_mut() = decor;
        }
        None => {
            entry.insert("enabled", value(enabled));
        }
    }

    replace(&config, document.to_string().as_bytes())?;
    Ok(())
}

fn refused(config: &Path, why: &str) -> PluginError {
    PluginError::Failed(format!("{} was not changed: {why}", config.display()))
}

/// Writes the whole new file beside the old one, then swaps them.
fn replace(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let folder = path.parent().ok_or(io::ErrorKind::InvalidInput)?;
    let mut new = tempfile::NamedTempFile::new_in(folder)?;
    new.write_all(bytes)?;
    if let Ok(old) = fs::metadata(path) {
        new.as_file().set_permissions(old.permissions())?;
    }
    new.as_file().sync_all()?;
    new.persist(path)?;
    Ok(())
}
