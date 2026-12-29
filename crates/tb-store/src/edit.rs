//! What each `Change` does to the settings. Nothing here touches files.

use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;

use tb_core::art::{MAX_PICTURE_NAME, TextArt};
use tb_core::builtin;
use tb_core::change::{Change, ColorSlot, TemplateEdit, ThemeEdit};
use tb_core::id::{ArtId, TemplateId, ThemeId};
use tb_core::settings::{
    MAX_BLUR, MAX_CURSOR_SPEED, MAX_FONT_SIZE, MIN_CURSOR_SPEED, MIN_FONT_SIZE, Settings,
};
use tb_core::template::{
    ArtSource, MAX_BOX_LINES, MAX_LAYOUT_WIDTH_PX, MAX_PIECE_HEIGHT, MAX_PIECE_WIDTH, MAX_PIECE_X,
    MAX_PIECE_Y, MAX_PIECES, MIN_LAYOUT_WIDTH_PX, PieceKind, Template,
};
use tb_core::theme::Theme;

use crate::theme_file::{MAX_THEME_NAME, clean_name, follow};
use crate::{Applied, StoreError};

const MAX_TEMPLATE_NAME: usize = 28;
/// The built-ins that stand in for something that is gone.
const FALLBACK_THEME: &str = "midnight";
pub(crate) const FALLBACK_TEMPLATE: &str = "center-top";
const FALLBACK_ART: &str = "midnight-moon";
const OWN: &str = "your theme";

/// Everything that is saved and undone.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct State {
    pub settings: Arc<Settings>,
    /// Each own theme as it was added.
    pub originals: BTreeMap<ThemeId, Theme>,
}

impl State {
    /// From a file, with values that are out of range or point nowhere put right.
    pub(crate) fn loaded(mut settings: Settings, originals: Vec<Theme>) -> Self {
        repair(&mut settings);
        Self {
            originals: originals
                .into_iter()
                .filter(|t| settings.own_themes.iter().any(|own| own.id == t.id))
                .map(|t| (t.id.clone(), t))
                .collect(),
            settings: Arc::new(settings),
        }
    }

    /// These settings with what differs between `from` and `to` changed here too. The entries of
    /// a list are told apart by id, so that what only someone else touched stays.
    pub(crate) fn carry(&self, from: &Self, to: &Self) -> Self {
        if self == from {
            return to.clone();
        }
        let mut s = (*self.settings).clone();
        let was = &*from.settings;
        macro_rules! values {
            ($($field:ident),*) => {
                $(if was.$field != *$field {
                    s.$field = $field.clone();
                })*
            };
        }
        // Every field is named, so that a new one cannot be forgotten.
        let Settings {
            version,
            theme,
            template,
            font_size,
            cursor,
            start_screen,
            window,
            panes,
            shell,
            shortcuts,
            setup_done,
            own_themes,
            own_templates,
            own_art,
        } = &*to.settings;
        values!(version, theme, template, font_size, cursor, start_screen);
        values!(window, panes, shell, setup_done);
        carry_list(&mut s.shortcuts, &was.shortcuts, shortcuts, |k| k.action);
        carry_list(&mut s.own_themes, &was.own_themes, own_themes, |t| {
            t.id.clone()
        });
        carry_list(
            &mut s.own_templates,
            &was.own_templates,
            own_templates,
            |t| t.id.clone(),
        );
        carry_list(&mut s.own_art, &was.own_art, own_art, |a| a.id.clone());

        let all = |state: &Self| state.originals.values().cloned().collect::<Vec<_>>();
        let mut originals = all(self);
        carry_list(&mut originals, &all(from), &all(to), |t| t.id.clone());
        Self::loaded(s, originals)
    }
}

/// Changes in `list` the entries that differ between `from` and `to`, found by `key`.
fn carry_list<T: Clone + PartialEq, K: PartialEq>(
    list: &mut Vec<T>,
    from: &[T],
    to: &[T],
    key: impl Fn(&T) -> K,
) {
    let mut keys: Vec<K> = Vec::new();
    for k in from.iter().chain(to).map(&key) {
        if !keys.contains(&k) {
            keys.push(k);
        }
    }
    for k in keys {
        let of = |items: &[T]| {
            let found = items.iter().filter(|i| key(i) == k);
            found.cloned().collect::<Vec<_>>()
        };
        let (was, now) = (of(from), of(to));
        if was == now {
            continue;
        }
        let at = match list.iter().position(|i| key(i) == k) {
            // Someone else took this key while it was free: theirs stays.
            Some(_) if was.is_empty() => continue,
            Some(at) => at,
            // Someone else removed what was only changed here.
            None if !was.is_empty() && !now.is_empty() => continue,
            None => {
                let at = to.iter().position(|i| key(i) == k);
                at.unwrap_or(list.len()).min(list.len())
            }
        };
        list.retain(|i| key(i) != k);
        list.splice(at..at, now);
    }
}

fn repair(s: &mut Settings) {
    let mut taken: HashSet<String> = builtin::templates()
        .iter()
        .map(|t| t.id.0.clone())
        .collect();
    for template in &mut s.own_templates {
        template.id.0 = free_id(&template.id.0, |id| taken.contains(id));
        taken.insert(template.id.0.clone());
        template.pieces.truncate(MAX_PIECES);
        for piece in &mut template.pieces {
            if let PieceKind::Text(text) = &mut piece.kind {
                text.lines.truncate(MAX_BOX_LINES);
            }
        }
        template.layout.max_width_px = template
            .layout
            .max_width_px
            .clamp(MIN_LAYOUT_WIDTH_PX, MAX_LAYOUT_WIDTH_PX);
    }
    let mut taken: HashSet<String> = builtin::themes().iter().map(|t| t.id.0.clone()).collect();
    for i in 0..s.own_themes.len() {
        let id = free_id(&s.own_themes[i].id.0, |id| taken.contains(id));
        taken.insert(id.clone());
        s.own_themes[i].id.0 = id;
        if s.find_template(&s.own_themes[i].template).is_none() {
            s.own_themes[i].template = TemplateId::new(FALLBACK_TEMPLATE);
        }
    }
    if s.find_theme(&s.theme).is_none() {
        s.theme = ThemeId::new(FALLBACK_THEME);
    }
    if s.find_template(&s.template).is_none() {
        s.template = TemplateId::new(FALLBACK_TEMPLATE);
    }
    clamp_values(s);
}

fn clamp_values(s: &mut Settings) {
    s.font_size = s.font_size.clamp(MIN_FONT_SIZE, MAX_FONT_SIZE);
    // NaN would be written as `null`, and the next start would call the file damaged.
    s.cursor.speed = if s.cursor.speed.is_finite() {
        s.cursor.speed.clamp(MIN_CURSOR_SPEED, MAX_CURSOR_SPEED)
    } else {
        1.0
    };
    s.window.transparency = s.window.transparency.min(100);
    s.window.blur = s.window.blur.min(MAX_BLUR);
    for piece in s.own_templates.iter_mut().flat_map(|t| &mut t.pieces) {
        piece.x = piece.x.min(MAX_PIECE_X);
        piece.y = piece.y.min(MAX_PIECE_Y);
        piece.width = piece.width.min(MAX_PIECE_WIDTH);
        piece.height = piece.height.min(MAX_PIECE_HEIGHT);
    }
}

fn free_id(wanted: &str, taken: impl Fn(&str) -> bool) -> String {
    let mut id = wanted.to_owned();
    let mut n = 2u32;
    while taken(&id) {
        id = format!("{wanted}-{n}");
        n += 1;
    }
    id
}

/// `wanted`, or with a number where the name is used already, ignoring case.
fn free_name<'a>(wanted: &str, used: impl Iterator<Item = &'a str>, max: usize) -> String {
    let used: HashSet<String> = used.map(str::to_lowercase).collect();
    let mut base = clean_name(wanted, max);
    if base.is_empty() {
        base = "Untitled".into();
    }
    let stem: String = base.chars().take(max - 3).collect();
    let mut name = base;
    let mut n = 2u32;
    while used.contains(&name.to_lowercase()) {
        name = format!("{stem} {n}");
        n += 1;
    }
    name
}

fn theme_name(s: &Settings, wanted: &str) -> String {
    let used = builtin::themes().iter().chain(&s.own_themes);
    free_name(wanted, used.map(|t| t.name.as_str()), MAX_THEME_NAME)
}

fn template_name(s: &Settings, wanted: &str) -> String {
    let used = builtin::templates().iter().chain(&s.own_templates);
    free_name(wanted, used.map(|t| t.name.as_str()), MAX_TEMPLATE_NAME)
}

fn new_theme_id(s: &Settings, wanted: &str) -> ThemeId {
    ThemeId(free_id(wanted, |id| {
        s.find_theme(&ThemeId::new(id)).is_some()
    }))
}

fn new_template_id(s: &Settings, wanted: &str) -> TemplateId {
    TemplateId(free_id(wanted, |id| {
        s.find_template(&TemplateId::new(id)).is_some()
    }))
}

fn is_builtin_theme(id: &ThemeId) -> bool {
    builtin::themes().iter().any(|t| &t.id == id)
}

fn is_builtin_template(id: &TemplateId) -> bool {
    builtin::templates().iter().any(|t| &t.id == id)
}

fn theme<'a>(s: &'a Settings, id: &ThemeId) -> Result<&'a Theme, StoreError> {
    s.find_theme(id)
        .ok_or_else(|| StoreError::UnknownTheme(id.clone()))
}

fn template<'a>(s: &'a Settings, id: &TemplateId) -> Result<&'a Template, StoreError> {
    s.find_template(id)
        .ok_or_else(|| StoreError::UnknownTemplate(id.clone()))
}

/// Selects a theme with its template and cursor.
fn select_theme(s: &mut Settings, id: &ThemeId) -> Result<(), StoreError> {
    let chosen = theme(s, id)?;
    let (of_theme, cursor) = (chosen.template.clone(), chosen.cursor);
    if s.find_template(&of_theme).is_some() {
        s.template = of_theme;
    }
    s.theme = id.clone();
    s.cursor.style = cursor;
    Ok(())
}

/// Makes `change` in `state`. On an error `state` may be half changed; drop it.
pub(crate) fn apply(state: &mut State, change: &Change) -> Result<Applied, StoreError> {
    let s = Arc::make_mut(&mut state.settings);
    let originals = &mut state.originals;
    let mut applied = Applied::default();
    match change {
        Change::SelectTheme(id) => select_theme(s, id)?,
        Change::AddTheme(given) => {
            let mut new = given.clone();
            new.id = new_theme_id(s, &given.id.0);
            new.name = theme_name(s, &given.name);
            if s.find_template(&new.template).is_none() {
                new.template = TemplateId::new(FALLBACK_TEMPLATE);
            }
            applied.new_theme = Some(new.id.clone());
            originals.insert(new.id.clone(), new.clone());
            s.own_themes.push(new);
        }
        Change::EditTheme(id, edit) => applied.new_theme = edit_theme(s, originals, id, edit)?,
        Change::ResetTheme(id) => {
            theme(s, id)?;
            // A built-in has no original: it cannot have changed.
            if let Some(original) = originals.get(id)
                && let Some(own) = s.own_themes.iter_mut().find(|t| &t.id == id)
            {
                // The name stays: the first one may be in use again.
                let name = std::mem::take(&mut own.name);
                let before = std::mem::replace(own, original.clone());
                own.name = name;
                // The theme in use takes what it sets back with it.
                if &s.theme == id {
                    if before.cursor != original.cursor {
                        s.cursor.style = original.cursor;
                    }
                    if before.template != original.template
                        && s.find_template(&original.template).is_some()
                    {
                        s.template = original.template.clone();
                    }
                }
            }
        }
        Change::DeleteTheme(id) => {
            if is_builtin_theme(id) {
                return Err(StoreError::BuiltIn);
            }
            theme(s, id)?;
            s.own_themes.retain(|t| &t.id != id);
            originals.remove(id);
            if &s.theme == id {
                select_theme(s, &ThemeId::new(FALLBACK_THEME))?;
            }
        }
        Change::SelectTemplate(id) => {
            template(s, id)?;
            s.template = id.clone();
        }
        Change::DuplicateTemplate(id) => {
            let mut new = template(s, id)?.clone();
            new.id = new_template_id(s, &format!("{}-copy", id.as_str()));
            new.name = template_name(s, &format!("{} copy", new.name));
            applied.new_template = Some(new.id.clone());
            s.template = new.id.clone();
            s.own_templates.push(new);
        }
        Change::EditTemplate(id, edit) => applied.new_template = edit_template(s, id, edit)?,
        Change::DeleteTemplate(id) => delete_template(s, originals, id)?,
        Change::AddArt(art) => add_art(s, art)?,
        Change::RemoveArt(id) => remove_art(s, originals, id)?,
        Change::AddPicture(pieces) => {
            for piece in pieces {
                add_art(s, piece)?;
            }
        }
        Change::RemovePicture(id) => {
            for id in picture(s, id)? {
                remove_art(s, originals, &id)?;
            }
        }
        Change::RenamePicture(id, name) => {
            let name = clean_name(name, MAX_PICTURE_NAME);
            if name.is_empty() {
                return Err(StoreError::Invalid("a name cannot be empty"));
            }
            let ids = picture(s, id)?;
            for art in s.own_art.iter_mut().filter(|a| ids.contains(&a.id)) {
                art.name.clone_from(&name);
            }
        }
        Change::SetFontSize(size) => s.font_size = *size,
        Change::SetCursor(cursor) => s.cursor = *cursor,
        Change::SetStartScreen(on) => s.start_screen = *on,
        Change::SetWindow(window) => s.window = *window,
        Change::SetPaneStyle(style) => s.panes = *style,
        Change::SetShell(shell) => s.shell = shell.clone(),
        Change::SetShortcut(action, chord) => {
            let at = s.shortcuts.iter().position(|k| k.action == *action);
            s.shortcuts.retain(|k| k.action != *action);
            if let Some(chord) = *chord {
                let at = at.unwrap_or(s.shortcuts.len());
                s.shortcuts.insert(
                    at,
                    tb_core::action::Shortcut {
                        action: *action,
                        chord,
                    },
                );
            }
        }
        Change::SetSetupDone(done) => s.setup_done = *done,
    }
    clamp_values(s);
    Ok(applied)
}

/// Returns the id of the copy, when the theme was a built-in.
fn edit_theme(
    s: &mut Settings,
    originals: &mut BTreeMap<ThemeId, Theme>,
    id: &ThemeId,
    edit: &ThemeEdit,
) -> Result<Option<ThemeId>, StoreError> {
    let before = theme(s, id)?.clone();
    let mut after = before.clone();
    match edit {
        ThemeEdit::Name(name) => {
            after.name = clean_name(name, MAX_THEME_NAME);
            if after.name.is_empty() {
                return Err(StoreError::Invalid("a name cannot be empty"));
            }
        }
        ThemeEdit::Color(slot, rgb) => {
            let c = &mut after.colors;
            let target = match *slot {
                ColorSlot::Background => &mut c.background,
                ColorSlot::Text => &mut c.text,
                ColorSlot::Dim => &mut c.dim,
                ColorSlot::Faint => &mut c.faint,
                ColorSlot::Accent => &mut c.accent,
                ColorSlot::Cursor => &mut c.cursor,
                ColorSlot::Selection => &mut c.selection,
                ColorSlot::Ansi(i) => c
                    .ansi
                    .get_mut(usize::from(i))
                    .ok_or(StoreError::Invalid("ANSI colours are 0 to 15"))?,
            };
            if *target != *rgb {
                *target = *rgb;
                follow(c, *slot);
            }
        }
        ThemeEdit::Template(new) => {
            template(s, new)?;
            after.template = new.clone();
        }
        ThemeEdit::Art(art) => after.art = art.clone(),
        ThemeEdit::Cursor(cursor) => after.cursor = *cursor,
    }
    if after == before {
        return Ok(None);
    }

    let was_selected = &s.theme == id;
    let copy = is_builtin_theme(id);
    if copy {
        let mut original = before.clone();
        original.id = new_theme_id(s, &format!("{}-copy", id.as_str()));
        original.name = theme_name(s, &format!("{} copy", before.name));
        original.description = OWN.into();
        after.id = original.id.clone();
        after.name = match edit {
            ThemeEdit::Name(_) => theme_name(s, &after.name),
            _ => original.name.clone(),
        };
        after.description = OWN.into();
        originals.insert(original.id.clone(), original);
        s.own_themes.push(after.clone());
        s.theme = after.id.clone();
    } else if let Some(own) = s.own_themes.iter_mut().find(|t| &t.id == id) {
        *own = after.clone();
    }

    if copy && !was_selected {
        select_theme(s, &after.id)?;
    } else if s.theme == after.id {
        match edit {
            ThemeEdit::Template(_) => s.template = after.template.clone(),
            ThemeEdit::Cursor(_) => s.cursor.style = after.cursor,
            _ => {}
        }
    }
    Ok(copy.then_some(after.id))
}

fn check_boxes(kind: &PieceKind) -> Result<(), StoreError> {
    match kind {
        PieceKind::Text(text) if text.lines.len() > MAX_BOX_LINES => {
            Err(StoreError::Invalid("the text box has too many lines"))
        }
        _ => Ok(()),
    }
}

/// Returns the id of the copy, when the template was a built-in.
fn edit_template(
    s: &mut Settings,
    id: &TemplateId,
    edit: &TemplateEdit,
) -> Result<Option<TemplateId>, StoreError> {
    let before = template(s, id)?;
    let mut after = before.clone();
    let place = |id| {
        before
            .pieces
            .iter()
            .position(|p| &p.id == id)
            .ok_or(StoreError::Invalid("there is no such piece"))
    };
    match edit {
        TemplateEdit::Name(name) => {
            after.name = clean_name(name, MAX_TEMPLATE_NAME);
            if after.name.is_empty() {
                return Err(StoreError::Invalid("a name cannot be empty"));
            }
        }
        TemplateEdit::Layout(layout) => {
            after.layout = *layout;
            after.layout.max_width_px = layout
                .max_width_px
                .clamp(MIN_LAYOUT_WIDTH_PX, MAX_LAYOUT_WIDTH_PX);
        }
        TemplateEdit::AddPiece(piece) => {
            if before.pieces.len() >= MAX_PIECES {
                return Err(StoreError::Invalid("the template has too many pieces"));
            }
            if place(&piece.id).is_ok() {
                return Err(StoreError::Invalid("there is a piece with that id already"));
            }
            check_boxes(&piece.kind)?;
            after.pieces.push(piece.clone());
        }
        TemplateEdit::UpdatePiece(piece) => {
            check_boxes(&piece.kind)?;
            after.pieces[place(&piece.id)?] = piece.clone();
        }
        TemplateEdit::RemovePiece(piece) => {
            after.pieces.remove(place(piece)?);
        }
        TemplateEdit::ReorderPiece(piece, to) => {
            let moved = after.pieces.remove(place(piece)?);
            after.pieces.insert((*to).min(after.pieces.len()), moved);
        }
    }
    if &after == before {
        return Ok(None);
    }

    if is_builtin_template(id) {
        after.id = new_template_id(s, &format!("{}-copy", id.as_str()));
        let wanted = match edit {
            TemplateEdit::Name(_) => after.name.clone(),
            _ => format!("{} copy", after.name),
        };
        after.name = template_name(s, &wanted);
        let new = after.id.clone();
        s.template = new.clone();
        s.own_templates.push(after);
        Ok(Some(new))
    } else {
        if let Some(own) = s.own_templates.iter_mut().find(|t| &t.id == id) {
            *own = after;
        }
        Ok(None)
    }
}

fn delete_template(
    s: &mut Settings,
    originals: &mut BTreeMap<ThemeId, Theme>,
    id: &TemplateId,
) -> Result<(), StoreError> {
    if is_builtin_template(id) {
        return Err(StoreError::BuiltIn);
    }
    template(s, id)?;
    if &s.template == id {
        let of_theme = s.find_theme(&s.theme).map(|t| &t.template);
        s.template = of_theme
            .filter(|t| is_builtin_template(t))
            .cloned()
            .unwrap_or_else(|| TemplateId::new(FALLBACK_TEMPLATE));
    }
    s.own_templates.retain(|t| &t.id != id);
    for theme in s.own_themes.iter_mut().chain(originals.values_mut()) {
        if &theme.template == id {
            theme.template = TemplateId::new(FALLBACK_TEMPLATE);
        }
    }
    Ok(())
}

fn add_art(s: &mut Settings, art: &TextArt) -> Result<(), StoreError> {
    if s.own_art.iter().any(|a| a.id == art.id) {
        return Err(StoreError::Invalid("there is art with that id already"));
    }
    s.own_art.push(art.clone());
    Ok(())
}

/// The id of the user's piece `id` and of its smaller versions.
fn picture(s: &Settings, id: &ArtId) -> Result<Vec<ArtId>, StoreError> {
    let mut ids: Vec<ArtId> = Vec::new();
    let mut next = Some(id);
    // Stops at a repeat, so that two pieces that name each other cannot loop.
    while let Some(art) = next
        .filter(|id| !ids.contains(id))
        .and_then(|id| s.own_art.iter().find(|a| &a.id == id))
    {
        ids.push(art.id.clone());
        next = art.fallback.as_ref();
    }
    if ids.is_empty() {
        return Err(StoreError::Invalid("there is no such art of yours"));
    }
    Ok(ids)
}

fn remove_art(
    s: &mut Settings,
    originals: &mut BTreeMap<ThemeId, Theme>,
    id: &ArtId,
) -> Result<(), StoreError> {
    let count = s.own_art.len();
    s.own_art.retain(|a| &a.id != id);
    if s.own_art.len() == count {
        return Err(StoreError::Invalid("there is no such art of yours"));
    }
    for theme in s.own_themes.iter_mut().chain(originals.values_mut()) {
        if &theme.art == id {
            theme.art = ArtId::new(FALLBACK_ART);
        }
    }
    for piece in s.own_templates.iter_mut().flat_map(|t| &mut t.pieces) {
        if let PieceKind::Art { source, .. } = &mut piece.kind
            && matches!(source, ArtSource::Piece(art) if art == id)
        {
            *source = ArtSource::Theme;
        }
    }
    Ok(())
}

/// Changes with the same key, close in time, are one undo step. `None` for a
/// change that is always a step of its own.
pub(crate) fn merge_key(change: &Change, applied: &Applied) -> Option<String> {
    Some(match change {
        Change::EditTheme(id, edit) => {
            let id = applied.new_theme.as_ref().unwrap_or(id);
            match edit {
                ThemeEdit::Color(slot, _) => format!("theme {id:?} {slot:?}"),
                ThemeEdit::Name(_) => format!("theme {id:?} name"),
                ThemeEdit::Template(_) => format!("theme {id:?} template"),
                ThemeEdit::Art(_) => format!("theme {id:?} art"),
                ThemeEdit::Cursor(_) => format!("theme {id:?} cursor"),
            }
        }
        Change::EditTemplate(id, edit) => {
            let id = applied.new_template.as_ref().unwrap_or(id);
            match edit {
                TemplateEdit::Name(_) => format!("template {id:?} name"),
                TemplateEdit::Layout(_) => format!("template {id:?} layout"),
                TemplateEdit::UpdatePiece(p) => format!("template {id:?} piece {:?}", p.id),
                TemplateEdit::ReorderPiece(p, _) => format!("template {id:?} order {p:?}"),
                TemplateEdit::AddPiece(_) | TemplateEdit::RemovePiece(_) => return None,
            }
        }
        Change::SelectTheme(_) => "select theme".into(),
        Change::SelectTemplate(_) => "select template".into(),
        Change::RenamePicture(id, _) => format!("picture {id:?} name"),
        Change::SetFontSize(_) => "font size".into(),
        Change::SetCursor(_) => "cursor".into(),
        Change::SetStartScreen(_) => "start screen".into(),
        Change::SetWindow(_) => "window".into(),
        Change::SetPaneStyle(_) => "panes".into(),
        Change::SetShell(_) => "shell".into(),
        Change::SetShortcut(action, _) => format!("shortcut {action:?}"),
        Change::AddTheme(_)
        | Change::ResetTheme(_)
        | Change::DeleteTheme(_)
        | Change::DuplicateTemplate(_)
        | Change::DeleteTemplate(_)
        | Change::AddArt(_)
        | Change::RemoveArt(_)
        | Change::AddPicture(_)
        | Change::RemovePicture(_)
        | Change::SetSetupDone(_) => return None,
    })
}
