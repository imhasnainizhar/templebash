//! Plugins: what Claude and Codex have installed, what can be added, and the marketplaces
//! (BH-plug-01 to BH-plug-04). Every change is made by the tool itself.

use egui::{Align, Frame, Layout, Margin, RichText, Stroke, Ui, vec2};
use tb_core::settings::Settings;

use crate::kit;
use crate::plugins::{
    PluginCommand, PluginOffer, PluginPart, PluginRequest, PluginRow, PluginSource, PluginTool,
    Side, State,
};
use crate::{Request, SettingsUi};

/// The most offers of one tool that are drawn; the filter finds the rest.
const OFFERS_SHOWN: usize = 50;
/// The columns of a row's controls, the same in every list so that they line up.
const SWITCH_COLUMN: f32 = 68.0;
const UPDATE_COLUMN: f32 = 68.0;
const REMOVE_COLUMN: f32 = 72.0;
/// The room a name needs before the controls go under it.
const NAME_AT_LEAST: f32 = 140.0;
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
    ui.add(egui::Label::new(RichText::new(name).strong()).truncate());
    if !more.is_empty() {
        let more = RichText::new(more).small().color(kit::DIM);
        ui.add(egui::Label::new(more).truncate());
    }
}

/// One column of a row, with or without a control in it.
fn cell(ui: &mut Ui, width: f32, contents: impl FnOnce(&mut Ui)) {
    let layout = Layout::left_to_right(Align::Center);
    ui.allocate_ui_with_layout(vec2(width, 24.0), layout, |ui| {
        ui.set_min_width(width);
        contents(ui);
    });
}

/// A row: its name, and at the right the switch, update and remove columns. They go under the name
/// where there is no room for both.
fn line(ui: &mut Ui, name: &str, more: &str, controls: impl FnOnce(&mut Ui)) {
    let gap = ui.spacing().item_spacing.x;
    let columns = SWITCH_COLUMN + UPDATE_COLUMN + REMOVE_COLUMN + 2.0 * gap;
    let room = ui.available_width() - columns - gap;
    if room >= NAME_AT_LEAST {
        ui.horizontal(|ui| {
            cell(ui, room, |ui| title(ui, name, more));
            controls(ui);
        });
    } else {
        ui.horizontal_wrapped(|ui| title(ui, name, more));
        ui.horizontal(controls);
    }
}

/// A row's "Remove". It takes the keyboard when the row next to it has gone.
fn remove_button(ui: &mut Ui, state: &mut State, tool: PluginTool, command: &PluginCommand) {
    if asking(state, tool, command) {
        return;
    }
    let button = kit::button(ui, "Remove");
    let here = state.refocus.as_ref().is_some_and(|(t, rows)| {
        // Only once the list is here again.
        state.busy.is_none() && *t == tool && rows.first() == Some(command)
    });
    if here {
        state.refocus = None;
        button.request_focus();
    }
    if button.clicked() {
        ask(state, tool, command.clone());
    }
}

/// The rows that can take the keyboard after `row` is removed: itself in case that fails, then the
/// ones below it, then the ones above.
fn neighbours(rows: &[PluginCommand], row: &PluginCommand) -> Vec<PluginCommand> {
    let at = rows.iter().position(|r| r == row).unwrap_or(0);
    let (above, below) = rows.split_at(at);
    below.iter().chain(above.iter().rev()).cloned().collect()
}

/// Drops the rows to focus that are gone from the plugins (`sources` false) or the marketplaces.
fn still_listed(state: &mut State, tool: PluginTool, sources: bool, rows: &[PluginCommand]) {
    if state.busy.is_none()
        && let Some((of, wanted)) = &mut state.refocus
        && *of == tool
    {
        wanted
            .retain(|w| matches!(w, PluginCommand::RemoveSource(_)) != sources || rows.contains(w));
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

/// Part of the tool itself: it was never installed, so it cannot be turned off or removed.
fn built_in(plugin: &PluginRow) -> bool {
    plugin.id.ends_with("@builtin")
}

/// True when the user has said yes to removing it.
fn installed_row(
    ui: &mut Ui,
    state: &mut State,
    out: Out<'_>,
    tool: PluginTool,
    plugin: &PluginRow,
) -> bool {
    let id = &plugin.id;
    let remove = PluginCommand::Remove(id.clone());
    let version = plugin.version.as_deref().unwrap_or("");
    line(ui, &plugin.name, version, |ui| {
        if plugin.account {
            cell(ui, SWITCH_COLUMN, |ui| {
                ui.label(RichText::new("Account").small().color(kit::WARN));
            });
            cell(ui, UPDATE_COLUMN, |_| {});
            cell(ui, REMOVE_COLUMN, |ui| {
                if kit::button(ui, "Manage").clicked() {
                    out.push(Request::Plugins(PluginRequest::Manage));
                }
            });
            return;
        }
        if built_in(plugin) {
            cell(ui, SWITCH_COLUMN, |ui| {
                ui.label(RichText::new("Built in").small().color(kit::DIM));
            });
            return;
        }
        cell(ui, SWITCH_COLUMN, |ui| {
            let mut on = plugin.enabled;
            if kit::switch(ui, &mut on, if plugin.enabled { "On" } else { "Off" }) {
                let turn = if on {
                    PluginCommand::Enable
                } else {
                    PluginCommand::Disable
                };
                run(state, out, tool, turn(id.clone()));
            }
        });
        cell(ui, UPDATE_COLUMN, |ui| {
            // Codex has no update.
            if tool == PluginTool::Claude && kit::button(ui, "Update").clicked() {
                run(state, out, tool, PluginCommand::Update(id.clone()));
            }
        });
        cell(ui, REMOVE_COLUMN, |ui| {
            remove_button(ui, state, tool, &remove)
        });
    });
    let yes = asking(state, tool, &remove)
        && confirm(ui, state, &format!("Remove {}?", plugin.name)) == Some(true);
    if yes {
        run(state, out, tool, remove);
    }
    yes
}

fn offer_row(ui: &mut Ui, state: &mut State, out: Out<'_>, tool: PluginTool, offer: &PluginOffer) {
    line(ui, &offer.name, &offer.marketplace, |ui| {
        cell(ui, SWITCH_COLUMN, |_| {});
        cell(ui, UPDATE_COLUMN, |_| {});
        cell(ui, REMOVE_COLUMN, |ui| {
            if kit::button(ui, "Add").clicked() {
                run(state, out, tool, PluginCommand::Add(offer.id.clone()));
            }
        });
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

/// True when the user has said yes to removing it.
fn source_row(
    ui: &mut Ui,
    state: &mut State,
    out: Out<'_>,
    tool: PluginTool,
    source: &PluginSource,
    installed: &PluginPart<PluginRow>,
) -> bool {
    let remove = PluginCommand::RemoveSource(source.name.clone());
    line(
        ui,
        &source.name,
        source.from.as_deref().unwrap_or(""),
        |ui| {
            cell(ui, SWITCH_COLUMN, |_| {});
            cell(ui, UPDATE_COLUMN, |_| {});
            cell(ui, REMOVE_COLUMN, |ui| {
                remove_button(ui, state, tool, &remove)
            });
        },
    );
    let yes = asking(state, tool, &remove)
        && confirm(ui, state, &source_question(&source.name, installed)) == Some(true);
    if yes {
        run(state, out, tool, remove);
    }
    yes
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
            let found: Vec<&PluginRow> = plugins
                .iter()
                .filter(|p| matches(&state.filter, &[&p.name, &p.id]))
                .collect();
            let removable: Vec<PluginCommand> = found
                .iter()
                .filter(|p| !p.account && !built_in(p))
                .map(|p| PluginCommand::Remove(p.id.clone()))
                .collect();
            still_listed(state, tool, false, &removable);
            for plugin in &found {
                let row = ui.push_id(&plugin.id, |ui| installed_row(ui, state, out, tool, plugin));
                if row.inner {
                    let gone = PluginCommand::Remove(plugin.id.clone());
                    state.refocus = Some((tool, neighbours(&removable, &gone)));
                }
            }
            if found.is_empty() {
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
                let removable: Vec<PluginCommand> = sources
                    .iter()
                    .map(|s| PluginCommand::RemoveSource(s.name.clone()))
                    .collect();
                still_listed(state, tool, true, &removable);
                for source in sources {
                    let row = ui.push_id(&source.name, |ui| {
                        source_row(ui, state, out, tool, source, &side.installed)
                    });
                    if row.inner {
                        let gone = PluginCommand::RemoveSource(source.name.clone());
                        state.refocus = Some((tool, neighbours(&removable, &gone)));
                    }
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
