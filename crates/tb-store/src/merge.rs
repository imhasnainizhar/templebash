//! A change to one setting of a group carries the whole group. These keep the rest of the group
//! as it is now, so that what another process changed in it stays.

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use tb_core::change::{Change, SizeEdit, TemplateEdit};
use tb_core::id::TemplateId;
use tb_core::settings::Settings;
use tb_core::template::{Arrangement, SizeClass};

/// What differs between `from` and `to`, made to `now`: each part that is as in `from` is taken
/// from `now`.
pub(crate) fn merged<T>(from: &T, to: &T, now: &T) -> T
where
    T: Clone + PartialEq + Serialize + DeserializeOwned,
{
    if from == to {
        return now.clone();
    }
    if from == now {
        return to.clone();
    }
    let values = || {
        let from = serde_json::to_value(from).ok()?;
        let to = serde_json::to_value(to).ok()?;
        let now = serde_json::to_value(now).ok()?;
        serde_json::from_value(parts(&from, to, &now)).ok()
    };
    values().unwrap_or_else(|| to.clone())
}

fn parts(from: &Value, to: Value, now: &Value) -> Value {
    match (from, to, now) {
        (from, to, now) if *from == to => now.clone(),
        (Value::Object(from), Value::Object(mut to), Value::Object(now)) => {
            // A field that is left out of the file when it is unset is a part too.
            let keys: Vec<String> = from
                .keys()
                .chain(to.keys())
                .chain(now.keys())
                .cloned()
                .collect();
            let mut out = serde_json::Map::new();
            for key in keys {
                if out.contains_key(&key) {
                    continue;
                }
                let (was, mine, theirs) = (from.get(&key), to.remove(&key), now.get(&key));
                let value = if was == mine.as_ref() {
                    theirs.cloned()
                } else {
                    match (was, mine, theirs) {
                        (Some(was), Some(mine), Some(theirs)) => Some(parts(was, mine, theirs)),
                        (_, mine, _) => mine,
                    }
                };
                if let Some(value) = value {
                    out.insert(key, value);
                }
            }
            Value::Object(out)
        }
        (_, to, _) => to,
    }
}

/// `change` as it was meant: what in it is still as the caller saw it (`seen`) is as in `now`.
pub(crate) fn rebase(change: &Change, seen: &Settings, now: &Settings) -> Change {
    let mut change = change.clone();
    match &mut change {
        Change::SetCursor(to) => *to = merged(&seen.cursor, to, &now.cursor),
        Change::SetWindow(to) => *to = merged(&seen.window, to, &now.window),
        Change::SetPaneStyle(to) => *to = merged(&seen.panes, to, &now.panes),
        Change::SetSuggestions(to) => *to = merged(&seen.suggestions, to, &now.suggestions),
        Change::EditTemplate(id, TemplateEdit::At(size, edit)) => {
            if let (Some(seen), Some(now)) = (at_size(seen, id, *size), at_size(now, id, *size)) {
                match edit {
                    SizeEdit::Layout(to) => *to = merged(&seen.layout, to, &now.layout),
                    SizeEdit::UpdatePiece(to) => {
                        let was = seen.pieces.iter().find(|p| p.id == to.id);
                        let is = now.pieces.iter().find(|p| p.id == to.id);
                        if let (Some(was), Some(is)) = (was, is) {
                            *to = merged(was, to, is);
                        }
                    }
                    _ => {}
                }
            }
        }
        _ => {}
    }
    change
}

/// The layout and the pieces that an edit of one size of a template starts from.
fn at_size(s: &Settings, id: &TemplateId, size: SizeClass) -> Option<Arrangement> {
    let template = s.find_template(id)?;
    let own = match size {
        SizeClass::Wide => {
            return Some(Arrangement {
                layout: template.layout,
                pieces: template.pieces.clone(),
            });
        }
        SizeClass::Large => &template.large,
        SizeClass::Medium => &template.medium,
        SizeClass::Small => &template.small,
    };
    Some(own.clone().unwrap_or_else(|| s.settled(template, size)))
}
