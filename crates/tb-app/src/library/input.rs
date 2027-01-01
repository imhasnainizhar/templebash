//! Keys, paste and the mouse.

use tb_core::input::{Key, KeyEvent, Modifiers, MouseButton, MouseEvent, MouseKind};
use tb_plugins::{
    ACCOUNT_PLUGINS_URL, MCP_REGISTRY_URL, MarketplaceAction, McpAction, Origin, PluginAction,
    Tool, shown_source,
};

use super::state::{
    Act, Cursor, Input, Load, REMOVE_ANSWERS, RowId, Screen, Step, Tab, Target, tool_name,
};
use super::view::{REVIEW_ADD, REVIEW_SKIP, REVIEW_SSE, SCOPES};
use super::{Change, Job, Library, Outcome, SkillChange};

/// The text a key press types. Ctrl with Alt is AltGr, which types too.
fn typed(event: &KeyEvent) -> Option<&str> {
    let shortcut = event.mods.contains(Modifiers::SUPER)
        || event.mods.contains(Modifiers::CTRL) != event.mods.contains(Modifiers::ALT);
    let text = event.text.as_deref().filter(|_| !shortcut)?;
    (!text.chars().any(char::is_control)).then_some(text)
}

/// A change for one agent.
fn one(tool: Tool, change: Change) -> Job {
    Job::Change {
        change,
        tools: vec![tool],
    }
}

impl Library {
    /// Starts `change` for one agent. True when it started.
    fn change(&mut self, tool: Tool, change: Change) -> bool {
        self.start(one(tool, change))
    }

    pub fn key(&mut self, event: &KeyEvent) -> Outcome {
        (self.note, self.refusal) = (None, None);
        let base = self.stack.is_empty();
        match event.key {
            Key::Escape => return self.back(),
            Key::Char('c') if event.mods.contains(Modifiers::CTRL) && typed(event).is_none() => {
                if let Some(busy) = &self.busy {
                    let cancel = match busy.is_change() {
                        true => Job::Cancel,
                        false => Job::CancelLook,
                    };
                    self.jobs.push(cancel);
                }
            }
            // A held key must not walk through a question.
            Key::Enter if !event.repeat => self.enter(),
            Key::Tab if base => self.step_tab(if event.mods.contains(Modifiers::SHIFT) {
                -1
            } else {
                1
            }),
            Key::Left | Key::Right if base && (self.tab_is_search() || self.field().is_none()) => {
                self.step_tab(if event.key == Key::Left { -1 } else { 1 });
            }
            Key::Up => self.step(-1),
            Key::Down => self.step(1),
            Key::PageUp => self.step(-(self.page_rows as isize)),
            Key::PageDown => self.step(self.page_rows as isize),
            Key::Home => self.jump(0),
            Key::End => self.jump(usize::MAX),
            Key::F(5) => {
                self.refresh();
                self.note = Some("Listing again.".into());
            }
            Key::Char(' ') if self.on_ticks() => {
                self.tick_highlighted();
            }
            Key::Backspace => {
                if let Some(field) = self.field() {
                    field.0.pop();
                    self.typed_into_field();
                }
            }
            _ => {
                if let Some(text) = typed(event) {
                    self.type_text(text);
                }
            }
        }
        Outcome::Stay
    }

    /// Text from the clipboard goes into the field in front, as one line.
    pub fn paste(&mut self, text: &str) {
        (self.note, self.refusal) = (None, None);
        if self.on_json() {
            return self.paste_json(text);
        }
        let line: String = text.chars().filter(|c| !c.is_control()).collect();
        self.type_text(&line);
    }

    pub fn mouse(&mut self, event: &MouseEvent) -> Outcome {
        match event.kind {
            MouseKind::Scroll { lines } => {
                let cursor = self.cursor_mut();
                cursor.scroll = cursor.scroll.saturating_add_signed(-(lines as isize));
                cursor.free = true;
            }
            // The second click of a double click lands on whatever the first one opened.
            MouseKind::Press(MouseButton::Left) if event.clicks == 1 => {
                let at = event.pos;
                let hit = self
                    .hits
                    .iter()
                    .find(|h| h.row == at.row && h.cols.contains(&at.col));
                match hit.map(|h| &h.target) {
                    Some(Target::Tab(tab)) => {
                        let tab = *tab;
                        self.note = None;
                        self.switch_tab(tab);
                    }
                    Some(Target::Key(key, mods)) => {
                        let (key, mods) = (*key, *mods);
                        return self.key(&KeyEvent {
                            key,
                            mods,
                            text: None,
                            repeat: false,
                        });
                    }
                    Some(Target::Row(id)) => {
                        let id = id.clone();
                        self.note = None;
                        // The row may be gone since it was drawn.
                        if let Some(index) = self.content().ids().iter().position(|&i| *i == id) {
                            self.choose_row(id.clone(), index);
                            self.activate(id);
                        }
                    }
                    None => {}
                }
            }
            _ => {}
        }
        Outcome::Stay
    }

    pub(super) fn cursor(&self) -> &Cursor {
        self.stack
            .last()
            .map_or(&self.tabs[self.tab as usize], |(_, cursor)| cursor)
    }

    pub(super) fn cursor_mut(&mut self) -> &mut Cursor {
        match self.stack.last_mut() {
            Some((_, cursor)) => cursor,
            None => &mut self.tabs[self.tab as usize],
        }
    }

    pub(super) fn push(&mut self, screen: Screen) {
        self.stack.push((screen, Cursor::default()));
        self.fresh();
    }

    pub(super) fn pop(&mut self) {
        self.stack.pop();
        self.fresh();
    }

    /// Something else is on show now: what was drawn can no longer be clicked.
    pub(super) fn fresh(&mut self) {
        self.hits.clear();
        self.hidden = false;
        self.refusal = None;
    }

    pub(super) fn switch_tab(&mut self, tab: Tab) {
        self.stack.clear();
        self.fresh();
        self.tab = tab;
        self.tabs[tab as usize].free = false;
    }

    fn step_tab(&mut self, by: isize) {
        let tabs = self.tab_list();
        if tabs.is_empty() {
            return;
        }
        let at = tabs.iter().position(|&t| t == self.tab).unwrap_or(0);
        let to = at.saturating_add_signed(by + tabs.len() as isize) % tabs.len();
        self.switch_tab(tabs[to]);
    }

    fn tab_is_search(&self) -> bool {
        self.tab == Tab::Discover
    }

    /// The text field in front.
    fn field(&mut self) -> Option<&mut Input> {
        let (search, form) = (self.tab_is_search(), self.on_form());
        let skill = self.on_skill_source();
        match self.stack.last_mut() {
            Some((Screen::AddSource(_, typed) | Screen::AddFrom(_, typed), _)) => Some(typed),
            Some(_) => None,
            None if search => Some(&mut self.query),
            None if skill => Some(&mut self.skills.source),
            None if form && !self.sides.is_empty() => self.form.field(),
            None => None,
        }
    }

    fn type_text(&mut self, text: &str) {
        if self.stack.is_empty() && self.on_form() {
            self.refusal = self.form.type_text(text).map(Into::into);
        } else if let Some(field) = self.field() {
            field.0.push_str(text);
        } else {
            return;
        }
        self.typed_into_field();
    }

    /// A new search starts at its first result.
    fn typed_into_field(&mut self) {
        if self.stack.is_empty() && self.tab_is_search() {
            self.tabs[Tab::Discover as usize] = Cursor::default();
        }
    }

    /// One step back: what is open, then the search or the form, then the screen itself.
    fn back(&mut self) -> Outcome {
        if !self.stack.is_empty() {
            self.pop();
        } else if self.tab_is_search() && !self.query.0.is_empty() {
            self.query.0.clear();
            self.typed_into_field();
        } else if self.on_form() {
            if self.form.back() {
                self.tabs[Tab::Add as usize] = Cursor::default();
                self.fresh();
            } else {
                self.switch_tab(Tab::Servers);
            }
        } else if self.on_skill_source() {
            self.switch_tab(Tab::Installed);
        } else if self.opened_from_list() {
            self.leave_agent();
        } else {
            return Outcome::Close;
        }
        Outcome::Stay
    }

    /// Moves the highlight, or scrolls the text where there is no further row.
    fn step(&mut self, by: isize) {
        let content = self.content();
        let ids = content.ids();
        let hidden = self.hidden;
        let cursor = self.cursor_mut();
        let next = cursor.among(&ids).filter(|_| !hidden).and_then(|at| {
            let to = at.saturating_add_signed(by).min(ids.len() - 1);
            (to != at).then_some(to)
        });
        match next {
            Some(at) => self.choose_row(ids[at].clone(), at),
            None => {
                cursor.scroll = cursor.scroll.saturating_add_signed(by);
                cursor.free = true;
            }
        }
    }

    /// The row the user picked: the highlight stays on it when its list changes.
    fn choose_row(&mut self, id: RowId, index: usize) {
        self.hidden = false;
        let cursor = self.cursor_mut();
        (cursor.id, cursor.index, cursor.free) = (Some(id), index, false);
    }

    fn jump(&mut self, to: usize) {
        let content = self.content();
        let ids = content.ids();
        if let Some(last) = ids.len().checked_sub(1) {
            let at = to.min(last);
            self.choose_row(ids[at].clone(), at);
        }
    }

    fn enter(&mut self) {
        // Nothing is done to a row that is out of sight: the first press brings it back.
        if self.hidden {
            (self.hidden, self.cursor_mut().free) = (false, false);
            return;
        }
        match self.stack.last() {
            Some((Screen::Targets(..), _)) => return self.add_to_targets(),
            Some((Screen::SkillTargets(..), _)) => return self.install_skill(),
            Some((Screen::AddFrom(tool, typed), _)) => {
                let (tool, from) = (*tool, typed.0.trim().to_owned());
                if !from.is_empty() {
                    self.ask_add_from(tool, from);
                }
                return;
            }
            None if self.on_skill_source() => return self.stage(),
            Some((Screen::AddSource(tool, typed), _)) => {
                let (tool, from) = (*tool, typed.0.trim().to_owned());
                if !from.is_empty()
                    && self.change(tool, Change::Marketplace(MarketplaceAction::Add(from)))
                {
                    self.pop();
                }
                return;
            }
            None if self.on_form() && self.form.step == Step::Agents => {
                if self.form.targets.picked().is_none() {
                    self.note = Some("Tick an agent first, with space.".into());
                    return;
                }
                self.form.step = self.form.after_agents();
                self.tabs[Tab::Add as usize] = Cursor::default();
                self.fresh();
                return;
            }
            None if self.on_form() && self.form.field().is_some() => {
                if self.on_json() {
                    return self.paste_json("");
                }
                self.refusal = self.form.next().map(Into::into);
                self.tabs[Tab::Add as usize] = Cursor::default();
                return;
            }
            _ => {}
        }
        let content = self.content();
        let ids = content.ids();
        if let Some(at) = self.cursor().among(&ids) {
            let id = ids[at].clone();
            self.choose_row(id.clone(), at);
            self.activate(id);
        }
    }

    fn activate(&mut self, id: RowId) {
        match id {
            RowId::Plugin(tool, id) | RowId::Offer(tool, id) => {
                self.push(Screen::Plugin(tool, id));
            }
            RowId::Source(tool, name) => self.push(Screen::Source(tool, name)),
            RowId::Server(tool, name, scope) => self.push(Screen::Server(tool, name, scope)),
            RowId::AddFrom(tool) => self.push(Screen::AddFrom(tool, Input::default())),
            RowId::Everyone => self.tick_everyone(),
            RowId::Skill(place, name) => self.push(Screen::Skill(place, name)),
            RowId::AddSource(tool) => self.push(Screen::AddSource(tool, Input::default())),
            RowId::ClaudeAccount => self.push(Screen::SignIn),
            RowId::AddServer => self.switch_tab(Tab::Add),
            RowId::PasteJson => {
                self.restart_form(self.form.own);
                self.form.ask_json();
                self.switch_tab(Tab::Add);
            }
            RowId::Agent(tool) => self.open_agent(tool),
            RowId::Target(tool) => self.tick(tool),
            RowId::Check => self.push(Screen::StartCheck),
            RowId::Find => {
                self.jobs.push(Job::Open(MCP_REGISTRY_URL));
                self.note = Some("Opening the registry in the browser.".into());
            }
            RowId::Choice(choice) => self.choose(choice),
            RowId::Do(act) => self.act(act),
        }
    }

    /// Asks before a plugin is added by address: the agent itself may not ask (BR-plug-08).
    fn ask_add_from(&mut self, tool: Tool, from: String) {
        let name = tool_name(tool);
        self.push(Screen::Confirm {
            question: format!(
                "Add the plugin from {} to {name}? A plugin can run programs on this computer, \
                 and {name} may not ask again.",
                shown_source(&from)
            ),
            job: one(tool, Change::PluginFrom(from)),
            answers: ["Not now", "Yes, add it"],
        });
    }

    fn choose(&mut self, choice: usize) {
        if let Some((Screen::SkillPick(staged), _)) = self.stack.last() {
            let staged = staged.clone();
            if let Some(skill) = staged.0.skills.get(choice) {
                let name = skill.name.clone();
                self.push(Screen::SkillPreview(staged, name));
            }
            return;
        }
        match self.form.step {
            Step::Kind if choice == 2 => self.form.ask_json(),
            Step::Kind => {
                self.form.web = choice == 1;
                self.form.step = Step::Target;
            }
            Step::Scope => {
                self.form.scope = SCOPES.get(choice).copied();
                self.form.step = Step::Review;
            }
            Step::Review => {
                match choice {
                    REVIEW_ADD => self.add_server(),
                    REVIEW_SSE => self.form.sse = !self.form.sse,
                    REVIEW_SKIP => {
                        self.form.next_pasted();
                        self.tabs[Tab::Add as usize] = Cursor::default();
                        self.fresh();
                    }
                    _ => {}
                }
                return;
            }
            Step::Agents | Step::Json | Step::Name | Step::Target | Step::Key | Step::Value => {
                return;
            }
        }
        self.tabs[Tab::Add as usize] = Cursor::default();
        self.fresh();
    }

    fn act(&mut self, act: Act) {
        let Some((screen, _)) = self.stack.last() else {
            return;
        };
        match screen {
            Screen::Plugin(tool, id) => {
                let (tool, id) = (*tool, id.clone());
                let action = match act {
                    Act::Add => return self.open_targets(id),
                    Act::TurnOn => PluginAction::Enable(id),
                    Act::TurnOff => PluginAction::Disable(id),
                    Act::Update => PluginAction::Update(id),
                    Act::Remove => {
                        let name = self.plugin(tool, &id).map_or(&id, |p| &p.name);
                        self.push(Screen::Confirm {
                            question: format!("Remove {name}?"),
                            job: one(tool, Change::Plugin(PluginAction::Remove(id))),
                            answers: REMOVE_ANSWERS,
                        });
                        return;
                    }
                    Act::Manage => {
                        self.jobs.push(Job::Open(ACCOUNT_PLUGINS_URL));
                        self.note = Some("Opening the page in the browser.".into());
                        return;
                    }
                    _ => return,
                };
                self.change(tool, Change::Plugin(action));
            }
            Screen::Source(tool, name) => {
                let (tool, name) = (*tool, name.clone());
                if act == Act::Update {
                    self.change(tool, Change::Marketplace(MarketplaceAction::Update(name)));
                } else if act == Act::Remove {
                    self.push(Screen::Confirm {
                        question: self.source_question(tool, &name),
                        job: one(tool, Change::Marketplace(MarketplaceAction::Remove(name))),
                        answers: REMOVE_ANSWERS,
                    });
                }
            }
            Screen::Server(tool, name, scope) => {
                let (tool, name, scope) = (*tool, name.clone(), *scope);
                match act {
                    Act::TurnOn => {
                        self.change(tool, Change::Server(McpAction::Enable { name, scope }));
                    }
                    Act::TurnOff => {
                        self.change(tool, Change::Server(McpAction::Disable { name, scope }));
                    }
                    Act::SignIn => {
                        self.jobs.push(Job::McpSignIn(tool, name));
                        self.note = Some("The sign-in opens in a new tab.".into());
                    }
                    Act::Remove => self.push(Screen::Confirm {
                        question: format!("Remove the server {name}?"),
                        job: one(tool, Change::Server(McpAction::Remove { name, scope })),
                        answers: REMOVE_ANSWERS,
                    }),
                    _ => {}
                }
            }
            Screen::Confirm { job, .. } => {
                let job = job.clone();
                self.pop();
                if act == Act::Yes {
                    let adds = matches!(
                        &job,
                        Job::Skill(SkillChange::Install { .. })
                            | Job::Change {
                                change: Change::PluginFrom(_),
                                ..
                            }
                    );
                    if self.start(job) && adds {
                        self.leave_added();
                    }
                }
            }
            Screen::SignIn => {
                self.pop();
                if act == Act::Yes {
                    self.jobs.push(Job::SignIn);
                    self.note = Some("Sign in in the new tab, then press f5 here.".into());
                }
            }
            Screen::StartCheck => {
                self.pop();
                if act == Act::Yes {
                    self.start_check();
                }
            }
            Screen::Skill(place, name) => {
                let (place, name) = (place.clone(), name.clone());
                if act == Act::Remove {
                    self.ask_remove_skill(&place, name);
                }
            }
            Screen::SkillPreview(staged, name) => {
                let (staged, name) = (staged.clone(), name.clone());
                if act == Act::Add {
                    self.pick_skill_agents(staged, name);
                }
            }
            Screen::AddSource(..)
            | Screen::AddFrom(..)
            | Screen::SkillPick(_)
            | Screen::SkillTargets(_)
            | Screen::Targets(..)
            | Screen::Error(_)
            | Screen::Results { .. } => {}
        }
    }

    /// A pick list of agents is in front.
    pub(super) fn on_ticks(&self) -> bool {
        match self.stack.last() {
            Some((screen, _)) => matches!(screen, Screen::Targets(..) | Screen::SkillTargets(_)),
            None => self.on_form() && self.form.step == Step::Agents,
        }
    }

    /// Ticks or unticks the highlighted agent of the pick list.
    fn tick_highlighted(&mut self) {
        // Nothing is done to a row that is out of sight.
        if self.hidden {
            (self.hidden, self.cursor_mut().free) = (false, false);
            return;
        }
        let content = self.content();
        let ids = content.ids();
        if let Some(at) = self.cursor().among(&ids) {
            let id = ids[at].clone();
            self.choose_row(id.clone(), at);
            self.activate(id);
        }
    }

    /// What removing a marketplace takes with it, in words.
    fn source_question(&self, tool: Tool, source: &str) -> String {
        let ask = format!("Remove the marketplace {source}?");
        let installed = self.side(tool).map(|side| &side.installed);
        let Some(Load::Listed(plugins)) = installed else {
            return format!("{ask} templebash could not read which plugins came from it.");
        };
        let of = format!("@{source}");
        let names: Vec<&str> = plugins
            .iter()
            .filter(|p| p.origin == Origin::Local && p.id.ends_with(&of))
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
}
