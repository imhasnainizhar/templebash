//! The parts of a settings file that only a newer templebash of the same settings version can
//! read: list entries, single values and fields of the settings structs it added. They are left
//! out of the settings here and written back as they were. Anything else that cannot be read is
//! damage.

use serde::de::DeserializeOwned;
use serde_json::Value;

use tb_core::action::Shortcut;
use tb_core::art::TextArt;
use tb_core::builtin;
use tb_core::color::ColorRole;
use tb_core::settings::{CursorEffect, ListStyle, Settings, ShellChoice};
use tb_core::template::{LineStyle, Template};
use tb_core::theme::{CursorShape, Theme};

use crate::LoadProblem;
use crate::file::ORIGINALS;

#[derive(Default)]
pub(crate) struct Kept {
    /// Entries taken out of a list, by the list's key.
    entries: Vec<(&'static str, Value)>,
    /// Single values replaced by a default: where, what the file said, and the default.
    values: Vec<(&'static str, Value, Value)>,
    /// Fields of the settings structs this version does not know: where the object is, the
    /// field's name, and what the file said.
    fields: Vec<(&'static str, String, Value)>,
    /// Own themes whose template is a skipped one: the theme's id and the template's. The settings
    /// give them the stand-in, as for any template that is not there.
    theme_templates: Vec<(Value, Value)>,
    /// The theme or start screen in use, when it is one of the skipped entries.
    pub(crate) problem: Option<LoadProblem>,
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
        kept.value::<CursorEffect>(file, "/cursor/effect");
        kept.value::<LineStyle>(file, "/panes/line");
        kept.value::<ColorRole>(file, "/panes/color");
        kept.value::<ShellChoice>(file, "/shell");
        for at in [
            "/suggestions/list/wide",
            "/suggestions/list/medium",
            "/suggestions/list/small",
        ] {
            kept.value::<ListStyle>(file, at);
        }
        kept.keep_fields(file);
        // What is in use may be one of the skipped entries.
        for (list, at) in [("own_themes", "/theme"), ("own_templates", "/template")] {
            let used = file.pointer(at).and_then(|id| kept.entry(list, id));
            if let Some(entry) = used {
                let problem = not_used(list, entry);
                kept.problem = kept.problem.take().or(problem);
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
            if theme["template"] == builtin::DEFAULT_TEMPLATE
                && let Some((_, theirs)) = self
                    .theme_templates
                    .iter()
                    .find(|(id, _)| *id == theme["id"])
            {
                theme["template"] = theirs.clone();
            }
        }
        for (at, key, value) in &self.fields {
            let object = if at.is_empty() {
                file.as_object_mut()
            } else {
                file.pointer_mut(at).and_then(Value::as_object_mut)
            };
            if let Some(object) = object
                && !object.contains_key(key)
            {
                object.insert(key.clone(), value.clone());
            }
        }
        for (key, entry) in &self.entries {
            if let Some(list) = file.get_mut(*key).and_then(Value::as_array_mut) {
                list.push(entry.clone());
            }
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.entries.is_empty() && self.values.is_empty() && self.fields.is_empty()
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

    fn entry(&self, key: &str, id: &Value) -> Option<&Value> {
        let mut of_list = self.entries.iter().filter(|(k, _)| *k == key);
        of_list.find_map(|(_, entry)| (entry["id"] == *id).then_some(entry))
    }

    fn ids(&self, key: &str) -> Vec<Value> {
        let of_list = self.entries.iter().filter(|(k, _)| *k == key);
        of_list.map(|(_, entry)| entry["id"].clone()).collect()
    }

    /// Takes out of the settings structs the fields this version does not know. The fields of each
    /// struct come from the defaults, so a field added to a struct later is known without a
    /// second list here.
    fn keep_fields(&mut self, file: &mut Value) {
        const STRUCTS: [&str; 7] = [
            "",
            "/cursor",
            "/cursor/style",
            "/window",
            "/panes",
            "/suggestions",
            "/suggestions/list",
        ];
        let Ok(default) = serde_json::to_value(Settings::default()) else {
            return;
        };
        for at in STRUCTS {
            let known = if at.is_empty() {
                default.as_object()
            } else {
                default.pointer(at).and_then(Value::as_object)
            };
            let Some(known) = known else { continue };
            let object = if at.is_empty() {
                file.as_object_mut()
            } else {
                file.pointer_mut(at).and_then(Value::as_object_mut)
            };
            let Some(object) = object else { continue };
            let unknown: Vec<String> = object
                .keys()
                .filter(|key| {
                    !known.contains_key(key.as_str())
                        && !(at.is_empty() && key.as_str() == ORIGINALS)
                })
                .cloned()
                .collect();
            for key in unknown {
                if let Some(value) = object.remove(&key) {
                    self.fields.push((at, key, value));
                }
            }
        }
    }
}

/// Says which name keeps the entry in use out. It may be a newer version's, or a typing mistake.
fn not_used(list: &str, entry: &Value) -> Option<LoadProblem> {
    let (what, reason) = if list == "own_themes" {
        ("theme", unknown_name::<Theme>(entry)?)
    } else {
        ("start screen", unknown_name::<Template>(entry)?)
    };
    // The names it could have been are too long for a notice.
    let reason = reason.split(", ").next().unwrap_or_default();
    Some(LoadProblem::NotUsed {
        what,
        name: entry["name"].as_str().unwrap_or_default().to_owned(),
        reason: reason.chars().filter(|c| !c.is_control()).collect(),
    })
}

fn is_newer<T: DeserializeOwned>(value: &Value) -> bool {
    unknown_name::<T>(value).is_some()
}

/// The error, when `value` fails to read only because of a name this version does not know.
fn unknown_name<T: DeserializeOwned>(value: &Value) -> Option<String> {
    let message = T::deserialize(value).err()?.to_string();
    [
        "unknown variant",
        "unknown field",
        "unrecognized named flag",
    ]
    .iter()
    .any(|start| message.starts_with(start))
    .then_some(message)
}
