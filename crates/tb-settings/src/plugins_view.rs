//! Plugins: what Claude and Codex have installed, what can be added, and the marketplaces
//! (BH-plug-01 to BH-plug-04). Every change is made by the tool itself.

use egui::{Align, Frame, Margin, RichText, Stroke, Ui};
use tb_core::settings::Settings;

use crate::kit;
use crate::plugins::{
    PluginCommand, PluginOffer, PluginPart, PluginRequest, PluginRow, PluginSource, PluginTool,
    Side, State,
};
use crate::{Request, SettingsUi};

/// The most offers of one tool that are drawn; the filter finds the rest.
const OFFERS_SHOWN: usize = 50;
const SIGN_IN_NOTICE: &str = "This is Claude Code's own sign-in, so it also signs in Claude Code \
    on this computer. templebash never sees, stores or sends your password or token.";

type Out<'a> = &'a mut Vec<Request>;

fn busy_with(command: &PluginCommand) -> String {
    match command {
        PluginCommand::Add(id) => format!("Adding {id}…"),
        PluginCommand::Remove(id) => format!("Removing {id}…"),
        PluginCommand::Enable(id) => format!("Turning on {id}…"),
        PluginCommand::Disable(id) => format!("Turning off {id}…"),
        PluginCommand::Update(id) => format!("Updating {id}…"),
        PluginCommand::AddSource(from) => format!("Adding the marketplace {from}…"),
        PluginCommand::RemoveSource(name) => format!("Removing the marketplace {name}…"),
    }
}

/// Starts a change, unless something is running already.
fn run(state: &mut State, out: Out<'_>, tool: PluginTool, command: PluginCommand) {
    if state.busy.is_some() {
        state.outcome = Some(("Wait for this to finish, or cancel it.".into(), true));
        return;
    }
    state.busy = Some(busy_with(&command));
    state.outcome = None;
    out.push(Request::Plugins(PluginRequest::Run(tool, command)));
}

fn list(state: &mut State, out: Out<'_>) {
    state.asked = true;
    if state.busy.is_none() {
        state.busy = Some("Listing plugins…".into());
        out.push(Request::Plugins(PluginRequest::List));
    }
}

fn cancel_button(ui: &mut Ui, out: Out<'_>) {
    if kit::button(ui, "Cancel").clicked() {
        out.push(Request::Plugins(PluginRequest::Cancel));
    }
}

/// The section's part of the line at the bottom: what is running, with a way to stop it, or the
/// last result.
pub(crate) fn footer(ui: &mut Ui, ui_state: &State, out: Out<'_>) -> (String, bool) {
    if let Some(busy) = &ui_state.busy {
        cancel_button(ui, out);
        return (busy.clone(), false);
    }
    match &ui_state.outcome {
        Some((text, failed)) => (text.lines().next().unwrap_or_default().into(), *failed),
        None => (
            "Plugin changes are made at once by the tool. Esc closes.".into(),
            false,
        ),
    }
}

/// What is running, or the whole of the last result.
fn status(ui: &mut Ui, state: &mut State, out: Out<'_>) {
    if let Some(busy) = state.busy.clone() {
        ui.horizontal_wrapped(|ui| {
            ui.add(egui::Spinner::new().size(14.0));
            ui.label(busy);
            cancel_button(ui, out);
        });
    }
    if let Some((text, failed)) = &state.outcome {
        let (ink, edge) = if *failed {
            (kit::WARN, kit::WARN)
        } else {
            (kit::TEXT, kit::LINE)
        };
        let shown = Frame::new()
            .stroke(Stroke::new(1.0, edge))
            .inner_margin(Margin::symmetric(8, 6))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.add(egui::Label::new(RichText::new(text).color(ink)).wrap());
            });
        // Only once nothing more is coming: the busy line above would move it again.
        if state.busy.is_none() && std::mem::take(&mut state.reveal) {
            shown.response.scroll_to_me(Some(Align::Min));
        }
    }
}

fn matches(filter: &str, texts: &[&str]) -> bool {
    let filter = filter.trim().to_lowercase();
    filter.is_empty() || texts.iter().any(|t| t.to_lowercase().contains(&filter))
}

/// A list that is not there yet, or cannot be read. The rows when it can.
fn rows<'a, T>(ui: &mut Ui, part: &'a PluginPart<T>) -> Option<&'a [T]> {
    match part {
        PluginPart::Listed(rows) => Some(rows),
        PluginPart::Waiting => {
            kit::hint(ui, "Not listed yet.");
            None
        }
        PluginPart::Text(text) => {
            kit::warning(ui, text);
            None
        }
    }
}

fn title(ui: &mut Ui, name: &str, more: &str) {
    ui.label(RichText::new(name).strong());
    if !more.is_empty() {
        ui.label(RichText::new(more).small().color(kit::DIM));
    }
}

/// The question in place of a removal's button. Returns true for yes.
fn confirm(ui: &mut Ui, state: &mut State, question: &str) -> Option<bool> {
    kit::warning(ui, question);
    let mut answer = None;
    ui.horizontal(|ui| {
        if kit::button(ui, "Yes, remove").clicked() {
            answer = Some(true);
        }
        let keep = kit::button(ui, "Keep");
        // The safe answer has the keyboard.
        if std::mem::take(&mut state.focus_confirm) {
            keep.request_focus();
        }
        if keep.clicked() {
            answer = Some(false);
        }
    });
    if answer.is_some() {
        state.confirm = None;
    }
    answer
}

fn ask(state: &mut State, tool: PluginTool, command: PluginCommand) {
    state.confirm = Some((tool, command));
    state.focus_confirm = true;
}

fn asking(state: &State, tool: PluginTool, command: &PluginCommand) -> bool {
    state
        .confirm
        .as_ref()
        .is_some_and(|(t, c)| *t == tool && c == command)
}

fn installed_row(
    ui: &mut Ui,
    state: &mut State,
    out: Out<'_>,
    tool: PluginTool,
    plugin: &PluginRow,
) {
    let id = &plugin.id;
    let remove = PluginCommand::Remove(id.clone());
    ui.horizontal_wrapped(|ui| {
        title(ui, &plugin.name, plugin.version.as_deref().unwrap_or(""));
        if plugin.account {
            ui.label(RichText::new("Account").small().color(kit::WARN));
            if kit::button(ui, "Manage").clicked() {
                out.push(Request::Plugins(PluginRequest::Manage));
            }
            return;
        }
        let mut on = plugin.enabled;
        if kit::switch(ui, &mut on, if plugin.enabled { "On" } else { "Off" }) {
            let turn = if on {
                PluginCommand::Enable
            } else {
                PluginCommand::Disable
            };
            run(state, out, tool, turn(id.clone()));
        }
        // Part of the tool itself: it was never installed, so it cannot be updated or removed.
        if id.ends_with("@builtin") {
            ui.label(RichText::new("Built in").small().color(kit::DIM));
            return;
        }
        // Codex has no update.
        if tool == PluginTool::Claude && kit::button(ui, "Update").clicked() {
            run(state, out, tool, PluginCommand::Update(id.clone()));
        }
        if !asking(state, tool, &remove) && kit::button(ui, "Remove").clicked() {
            ask(state, tool, remove.clone());
        }
    });
    if asking(state, tool, &remove)
        && confirm(ui, state, &format!("Remove {}?", plugin.name)) == Some(true)
    {
        run(state, out, tool, remove);
    }
}

fn offer_row(ui: &mut Ui, state: &mut State, out: Out<'_>, tool: PluginTool, offer: &PluginOffer) {
    ui.horizontal_wrapped(|ui| {
        title(ui, &offer.name, &offer.marketplace);
        if kit::button(ui, "Add").clicked() {
            run(state, out, tool, PluginCommand::Add(offer.id.clone()));
        }
    });
    // One line, so that the list stays short; the rest shows on hover.
    if let Some(about) = &offer.about {
        let text = RichText::new(about).small().color(kit::DIM);
        ui.vertical(|ui| ui.add(egui::Label::new(text).truncate()))
            .inner
            .on_hover_text(about);
    }
}

/// What removing a marketplace takes with it, in words.
fn source_question(source: &str, installed: &PluginPart<PluginRow>) -> String {
    let ask = format!("Remove the marketplace {source}?");
    let PluginPart::Listed(plugins) = installed else {
        return format!("{ask} templebash could not read which plugins came from it.");
    };
    let of = format!("@{source}");
    let names: Vec<&str> = plugins
        .iter()
        .filter(|p| !p.account && p.id.ends_with(&of))
        .map(|p| p.name.as_str())
        .collect();
    if names.is_empty() {
        format!("{ask} No installed plugin comes from it.")
    } else {
        format!(
            "{ask} These installed plugins go with it: {}.",
            names.join(", ")
        )
    }
}

fn source_row(
    ui: &mut Ui,
    state: &mut State,
    out: Out<'_>,
    tool: PluginTool,
    source: &PluginSource,
    installed: &PluginPart<PluginRow>,
) {
    let remove = PluginCommand::RemoveSource(source.name.clone());
    ui.horizontal_wrapped(|ui| {
        title(ui, &source.name, source.from.as_deref().unwrap_or(""));
        if !asking(state, tool, &remove) && kit::button(ui, "Remove").clicked() {
            ask(state, tool, remove.clone());
        }
    });
    if asking(state, tool, &remove)
        && confirm(ui, state, &source_question(&source.name, installed)) == Some(true)
    {
        run(state, out, tool, remove);
    }
}

fn tool_boxes(
    ui: &mut Ui,
    ui_state: &mut SettingsUi,
    out: Out<'_>,
    tool: PluginTool,
    side: &mut Side,
) {
    let name = tool.name();
    let state = &mut ui_state.plugins;
    ui.push_id(tool, |ui| {
        kit::group(ui, &format!("{name} plugins"), |ui| {
            if side.missing {
                ui.label("Claude Code is not installed.");
                kit::hint(
                    ui,
                    "Install it, then press Refresh to manage its plugins here.",
                );
                return;
            }
            let Some(plugins) = rows(ui, &side.installed) else {
                return;
            };
            let mut shown = 0;
            for plugin in plugins {
                if matches(&state.filter, &[&plugin.name, &plugin.id]) {
                    shown += 1;
                    ui.push_id(&plugin.id, |ui| installed_row(ui, state, out, tool, plugin));
                }
            }
            if shown == 0 {
                let none = if plugins.is_empty() {
                    "No plugin is installed."
                } else {
                    "No installed plugin matches."
                };
                kit::hint(ui, none);
            }
        });
        if side.missing {
            return;
        }
        kit::group(ui, &format!("Add {name} plugins"), |ui| {
            let Some(offers) = rows(ui, &side.offers) else {
                return;
            };
            let found: Vec<&PluginOffer> = offers
                .iter()
                .filter(|o| {
                    let about = o.about.as_deref().unwrap_or("");
                    matches(&state.filter, &[&o.name, &o.id, about])
                })
                .collect();
            for offer in found.iter().take(OFFERS_SHOWN) {
                ui.push_id(&offer.id, |ui| offer_row(ui, state, out, tool, offer));
            }
            if found.len() > OFFERS_SHOWN {
                let more = found.len() - OFFERS_SHOWN;
                kit::hint(
                    ui,
                    &format!("{more} more. Type in Find to narrow the list."),
                );
            } else if found.is_empty() {
                kit::hint(ui, "Nothing to add. Add a marketplace, or change Find.");
            }
        });
        kit::group(ui, &format!("{name} marketplaces"), |ui| {
            if let Some(sources) = rows(ui, &side.sources) {
                for source in sources {
                    ui.push_id(&source.name, |ui| {
                        source_row(ui, state, out, tool, source, &side.installed);
                    });
                }
                if sources.is_empty() {
                    kit::hint(ui, "No marketplace is added.");
                }
            }
            kit::hint(
                ui,
                "Add one: owner/repo, a git or https address, or a folder.",
            );
            ui.horizontal_wrapped(|ui| {
                let field = format!("{name} marketplace to add");
                let width = (ui.available_width() - 60.0).clamp(120.0, 320.0);
                let typed = ui_state.typing.field(ui, &field, &side.new_source, width);
                if let Some(typed) = typed {
                    side.new_source = typed;
                }
                let from = side.new_source.trim().to_owned();
                if kit::button_if(ui, !from.is_empty(), "Add").clicked() {
                    run(state, out, tool, PluginCommand::AddSource(from));
                }
            });
        });
    });
}

fn account_box(ui: &mut Ui, state: &mut State, out: Out<'_>) {
    kit::group(ui, "Claude account", |ui| {
        kit::hint(
            ui,
            "Plugins of your Claude account are marked Account. They are changed only in the \
             browser: Manage opens Anthropic's page.",
        );
        if !state.sign_in {
            if kit::button(ui, "Sign in Claude Code…").clicked() {
                state.sign_in = true;
            }
            return;
        }
        kit::warning(ui, SIGN_IN_NOTICE);
        kit::hint(ui, "It runs `claude auth login` in a new tab.");
        ui.horizontal(|ui| {
            if kit::button(ui, "Start sign-in").clicked() {
                state.sign_in = false;
                out.push(Request::Plugins(PluginRequest::SignIn));
            }
            if kit::button(ui, "Not now").clicked() {
                state.sign_in = false;
            }
        });
    });
}

pub(crate) fn show(ui: &mut Ui, ui_state: &mut SettingsUi, _: &Settings, out: Out<'_>) {
    if !ui_state.plugins.asked {
        list(&mut ui_state.plugins, out);
    }
    status(ui, &mut ui_state.plugins, out);
    ui.horizontal_wrapped(|ui| {
        ui.label("Find");
        let filter = ui_state.plugins.filter.clone();
        if let Some(typed) = ui_state.typing.field(ui, "find a plugin", &filter, 180.0) {
            ui_state.plugins.filter = typed;
        }
        if kit::button(ui, "Refresh").clicked() {
            ui_state.plugins.outcome = None;
            list(&mut ui_state.plugins, out);
        }
    });
    let state = &mut ui_state.plugins;
    if state.sides.len() > 1 {
        ui.horizontal_wrapped(|ui| {
            for (only, label) in [
                (None, "Both"),
                (Some(PluginTool::Claude), "Claude"),
                (Some(PluginTool::Codex), "Codex"),
            ] {
                if kit::choice(ui, state.only == only, label).clicked() {
                    state.only = only;
                }
            }
        });
    }
    // Taken out so that the rows can change the rest of the state.
    let mut sides = std::mem::take(&mut state.sides);
    for (tool, side) in &mut sides {
        if ui_state.plugins.only.is_some_and(|only| only != *tool) {
            continue;
        }
        if *tool == PluginTool::Claude && !side.missing {
            account_box(ui, &mut ui_state.plugins, out);
        }
        tool_boxes(ui, ui_state, out, *tool, side);
    }
    ui_state.plugins.sides = sides;
}
