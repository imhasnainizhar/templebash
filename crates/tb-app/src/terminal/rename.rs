//! A tab's name, typed in its place in the top bar. Enter keeps it, Esc leaves the old one, and
//! an empty one gives the automatic name back.

use tb_core::input::{Key, KeyEvent, Modifiers};
use tb_panes::TabId;

use super::{Effect, Terminal};
use crate::chrome::NameField;
use crate::keys::{self, Command};

/// The longest name, in characters, as in the approved look.
const LONGEST: usize = 24;

/// The field while it is open. No key reaches the shell then.
pub(super) struct Rename {
    pub(super) tab: TabId,
    text: String,
    /// Nothing is typed yet: the text is the name the tab has, selected.
    untouched: bool,
}

impl Terminal {
    pub(super) fn start_rename(&mut self, tab: TabId) {
        // The field is in the top bar.
        if self.top() == 0 {
            return;
        }
        let name = self.tab_title(tab);
        self.renaming = Some(Rename {
            tab,
            text: name.chars().take(LONGEST).collect(),
            untouched: true,
        });
        self.dirty = true;
    }

    /// What the top bar shows in the place of the tab being renamed.
    pub(super) fn name_field(&self, tab: TabId) -> Option<NameField> {
        let rename = self.renaming.as_ref().filter(|r| r.tab == tab)?;
        // The input method composes into the field.
        let text = if rename.untouched && self.preedit.is_empty() {
            rename.text.clone()
        } else if rename.untouched {
            self.preedit.clone()
        } else {
            format!("{}{}", rename.text, self.preedit)
        };
        Some(NameField {
            text,
            selected: rename.untouched && self.preedit.is_empty(),
        })
    }

    pub(super) fn type_name(&mut self, typed: &str) {
        let Some(rename) = &mut self.renaming else {
            return;
        };
        if std::mem::take(&mut rename.untouched) {
            rename.text.clear();
        }
        let room = LONGEST.saturating_sub(rename.text.chars().count());
        let printable = typed.chars().filter(|c| !c.is_control()).take(room);
        rename.text.extend(printable);
        self.dirty = true;
    }

    pub(super) fn rename_key(&mut self, event: &KeyEvent) -> Vec<Effect> {
        match keys::command(event, &self.shortcuts, false) {
            // Its text comes back through `paste`.
            Some(Command::Paste) => return vec![Effect::Paste],
            // Any other shortcut leaves the field and does its own work.
            Some(_) => {
                self.renaming = None;
                self.dirty = true;
                return self.key(event);
            }
            None => {}
        }
        self.dirty = true;
        match event.key {
            // A held Enter picked the menu's line: it must not end the field at once.
            Key::Enter if !event.repeat => self.keep_name(),
            Key::Escape => self.renaming = None,
            Key::Backspace => {
                if let Some(rename) = &mut self.renaming {
                    if std::mem::take(&mut rename.untouched) {
                        rename.text.clear();
                    } else {
                        rename.text.pop();
                    }
                }
            }
            _ => {
                // AltGr counts as Ctrl with Alt on Windows; either one alone types nothing.
                let ctrl = event.mods.contains(Modifiers::CTRL);
                let alt = event.mods.contains(Modifiers::ALT);
                let chord = ctrl != alt || event.mods.contains(Modifiers::SUPER);
                if let Some(text) = event.text.as_deref().filter(|_| !chord) {
                    self.type_name(text);
                }
            }
        }
        Vec::new()
    }

    fn keep_name(&mut self) {
        let Some(rename) = self.renaming.take() else {
            return;
        };
        // Enter on the untouched name must not stop it from following the shell.
        if rename.untouched {
            return;
        }
        match rename.text.trim() {
            "" => self.tabs.names.remove(&rename.tab),
            name => self.tabs.names.insert(rename.tab, name.to_owned()),
        };
    }
}
