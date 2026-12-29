//! The parts of a settings file that only a newer templebash of the same settings version can
//! read: list entries and single values it added. They are left out of the settings here and
//! written back as they were. Anything else that cannot be read is damage.

use serde::de::DeserializeOwned;
use serde_json::Value;

use tb_core::action::Shortcut;
use tb_core::art::TextArt;
use tb_core::color::ColorRole;
use tb_core::settings::{Settings, ShellChoice};
use tb_core::template::{LineStyle, Template};
use tb_core::theme::{CursorShape, Theme};

use crate::edit::FALLBACK_TEMPLATE;
use crate::file::ORIGINALS;

#[derive(Default)]
pub(crate) struct Kept {
    /// Entries taken out of a list, by the list's key.
    entries: Vec<(&'static str, Value)>,
    /// Single values replaced by a default: where, what the file said, and the default.
    values: Vec<(&'static str, Value, Value)>,
    /// Own themes whose template is a skipped one: the theme's id and the template's. The settings
    /// give them the stand-in, as for any template that is not there.
    theme_templates: Vec<(Value, Value)>,
}

impl Kept {
    /// Takes out of `file` what this version cannot read.
    pub(crate) fn take(file: &mut Value) -> Self {
        let mut kept = Self::default();
        kept.list::<Shortcut>(file, "shortcuts");
        kept.list::<Theme>(file, "own_themes");
        kept.list::<Template>(file, "own_templates");
        kept.list::<TextArt>(file, "own_art");
        kept.list::<Theme>(file, ORIGINALS);
        // The original of a skipped theme goes with it, or it would be dropped as left over.
        let themes = kept.ids("own_themes");
        kept.remove_from(file, ORIGINALS, |entry| themes.contains(&entry["id"]));

        let templates = kept.ids("own_templates");
        for theme in file["own_themes"].as_array().into_iter().flatten() {
            if templates.contains(&theme["template"]) {
                let pair = (theme["id"].clone(), theme["template"].clone());
                kept.theme_templates.push(pair);
            }
        }

        kept.value::<CursorShape>(file, "/cursor/style/shape");
        kept.value::<LineStyle>(file, "/panes/line");
        kept.value::<ColorRole>(file, "/panes/color");
        kept.value::<ShellChoice>(file, "/shell");
        // What is in use may be one of the skipped entries.
        for (list, at) in [("own_themes", "/theme"), ("own_templates", "/template")] {
            let ids = kept.ids(list);
            if file.pointer(at).is_some_and(|id| ids.contains(id)) {
                kept.replace(file, at);
            }
        }
        kept
    }

    /// Puts everything back into a file that is about to be written. A value chosen here since
    /// then stays.
    pub(crate) fn put_back(&self, file: &mut Value) {
        for (at, theirs, default) in &self.values {
            if let Some(now) = file.pointer_mut(at)
                && now == default
            {
                *now = theirs.clone();
            }
        }
        let own = file.get_mut("own_themes").and_then(Value::as_array_mut);
        for theme in own.into_iter().flatten() {
            if theme["template"] == FALLBACK_TEMPLATE
                && let Some((_, theirs)) = self
                    .theme_templates
                    .iter()
                    .find(|(id, _)| *id == theme["id"])
            {
                theme["template"] = theirs.clone();
            }
        }
        for (key, entry) in &self.entries {
            if let Some(list) = file.get_mut(*key).and_then(Value::as_array_mut) {
                list.push(entry.clone());
            }
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.entries.is_empty() && self.values.is_empty()
    }

    fn list<T: DeserializeOwned>(&mut self, file: &mut Value, key: &'static str) {
        self.remove_from(file, key, |entry| is_newer::<T>(entry));
    }

    fn remove_from(&mut self, file: &mut Value, key: &'static str, out: impl Fn(&Value) -> bool) {
        let Some(list) = file.get_mut(key).and_then(Value::as_array_mut) else {
            return;
        };
        list.retain(|entry| {
            let skip = out(entry);
            if skip {
                self.entries.push((key, entry.clone()));
            }
            !skip
        });
    }

    fn value<T: DeserializeOwned>(&mut self, file: &mut Value, at: &'static str) {
        if file.pointer(at).is_some_and(is_newer::<T>) {
            self.replace(file, at);
        }
    }

    /// Puts the default at `at`, and remembers what was there.
    fn replace(&mut self, file: &mut Value, at: &'static str) {
        let defaults = serde_json::to_value(Settings::default()).ok();
        let default = defaults.as_ref().and_then(|d| d.pointer(at));
        if let (Some(now), Some(default)) = (file.pointer_mut(at), default) {
            let theirs = std::mem::replace(now, default.clone());
            self.values.push((at, theirs, default.clone()));
        }
    }

    fn ids(&self, key: &str) -> Vec<Value> {
        let of_list = self.entries.iter().filter(|(k, _)| *k == key);
        of_list.map(|(_, entry)| entry["id"].clone()).collect()
    }
}

/// True when `value` fails to read only because of a name this version does not know.
fn is_newer<T: DeserializeOwned>(value: &Value) -> bool {
    T::deserialize(value).is_err_and(|error| {
        let message = error.to_string();
        [
            "unknown variant",
            "unknown field",
            "unrecognized named flag",
        ]
        .iter()
        .any(|start| message.starts_with(start))
    })
}
