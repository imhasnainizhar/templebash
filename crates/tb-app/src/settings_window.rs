//! Settings over the terminal: the shortcut for it opens it, egui draws it on the window's surface,
//! and while it is open nothing typed or clicked reaches the shell.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use tb_core::action::{Action, KeyChord};
use tb_core::change::Change;
use tb_core::id::ThemeId;
use tb_core::input::{KeyEvent, Modifiers};
use tb_core::settings::{Settings, ShellChoice};
use tb_render::Overlay;
use tb_settings::{Environment, History, Request, Section, SettingsUi, egui};
use tb_store::{Store, StoreError};
use winit::event::{ElementState, WindowEvent};
use winit::window::{CursorIcon, Window};

use crate::egui_layer::EguiLayer;
use crate::keys;
use crate::setup;

mod art_import;
mod art_source;
mod system;

/// The largest theme file that is read; the store refuses anything over 64 KiB.
const READ_AT_MOST: u64 = 64 * 1024 + 1;

/// The fixed keys, for Settings to refuse.
fn reserved() -> Vec<(KeyChord, &'static str)> {
    keys::fixed()
        .into_iter()
        .map(|(chord, _, name)| (chord, name))
        .collect()
}

/// Where a key press goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Goes {
    ToTerminal,
    /// Settings acted on it.
    Nowhere,
    /// To the control of Settings that has the focus.
    ToSettings,
}

/// What egui needs while Settings is open. All of it goes when Settings closes.
struct Gui {
    state: egui_winit::State,
    layer: EguiLayer,
}

pub struct SettingsWindow {
    pub ui: SettingsUi,
    settings: Arc<Settings>,
    history: History,
    gui: Option<Gui>,
    requests: Vec<Request>,
    art: art_import::Importer,
    environment: Environment,
    /// A look at the system that has not answered yet.
    looking: Option<system::Look>,
    /// Whether settings have been taken on since the window was made.
    shown: bool,
}

impl SettingsWindow {
    pub fn new(settings: Arc<Settings>, blur: bool, reduced_motion: bool) -> Self {
        let mut ui = SettingsUi::default();
        let environment = Environment {
            file_picker: art_import::picker_available(),
            blur,
            reduced_motion,
            reserved: reserved(),
            transparency_limit: Some(tb_render::transparency_limit),
            as_in_view: Some(crate::terminal::as_in_view),
            ..Environment::default()
        };
        ui.set_environment(environment.clone());
        Self {
            ui,
            settings,
            history: History::default(),
            gui: None,
            requests: Vec::new(),
            art: art_import::Importer::default(),
            environment,
            looking: None,
            shown: false,
        }
    }

    /// Takes on settings that changed here, in another window or by zooming.
    pub fn sync(&mut self, settings: Arc<Settings>, history: History) {
        // The app calls this before the first start screen of a window.
        if let Err(message) = self.art.follow(&settings, !self.shown) {
            self.ui.say(message, true);
        }
        self.shown = true;
        self.settings = settings;
        self.history = history;
    }

    pub fn is_open(&self) -> bool {
        self.ui.is_open()
    }

    /// How fast the wheel and the touchpad scroll, times the normal speed.
    pub fn scroll_speed(&self) -> f32 {
        self.settings.scroll_speed
    }

    /// Forgets what egui made, for a graphics device that is gone. What Settings shows and what
    /// was typed into it stay, and the next frame draws it anew.
    pub fn drop_gui(&mut self) {
        self.gui = None;
    }

    /// What Settings asked for since the last call.
    pub fn take_requests(&mut self) -> Vec<Request> {
        std::mem::take(&mut self.requests)
    }

    /// Whether `event` is a chord that opens or closes Settings.
    fn toggles(&self, event: &KeyEvent) -> bool {
        let chord = KeyChord {
            key: event.key,
            mods: event.mods,
        };
        self.settings
            .shortcuts
            .iter()
            .any(|s| s.action == Action::OpenSettings && s.chord == chord)
    }

    /// Decides where a key press goes, and acts on the ones that are for Settings.
    pub fn key(&mut self, event: &KeyEvent) -> Goes {
        if !self.ui.is_open() {
            if self.toggles(event) && !event.repeat {
                self.ui.open(Section::Layout);
                return Goes::Nowhere;
            }
            return Goes::ToTerminal;
        }
        // Quit is the window's, open Settings or not.
        if keys::command(event, &[], false) == Some(keys::Command::Quit) {
            return Goes::ToTerminal;
        }
        if let Some(requests) = self.ui.key(event, &self.settings) {
            self.requests.extend(requests);
            return Goes::Nowhere;
        }
        if self.toggles(event) {
            if !event.repeat {
                self.ui.close();
            }
            return Goes::Nowhere;
        }
        Goes::ToSettings
    }

    fn forward(&mut self, window: &Window, event: &WindowEvent) -> bool {
        self.gui
            .as_mut()
            .is_some_and(|gui| gui.state.on_window_event(window, event).repaint)
    }

    /// Sees a window event before the terminal does. True when the terminal must not get it.
    /// `held` is a mouse button that went down in the terminal and is still down.
    pub fn takes(
        &mut self,
        window: &Window,
        event: &WindowEvent,
        mods: Modifiers,
        held: bool,
    ) -> bool {
        let was_open = self.ui.is_open();
        let taken = match event {
            WindowEvent::KeyboardInput {
                event: key,
                is_synthetic: false,
                ..
            } if key.state == ElementState::Pressed => {
                match keys::key_event(key, mods).map(|key| self.key(&key)) {
                    Some(Goes::ToTerminal) => false,
                    Some(Goes::Nowhere) => true,
                    Some(Goes::ToSettings) | None => {
                        if was_open {
                            self.forward(window, event);
                        }
                        was_open
                    }
                }
            }
            // The window closes, and a question about a running program must be seen.
            WindowEvent::CloseRequested => {
                self.ui.close();
                false
            }
            WindowEvent::RedrawRequested => false,
            WindowEvent::DroppedFile(path) => {
                if was_open {
                    self.ui.add_images(vec![path.clone()]);
                }
                was_open
            }
            _ => {
                if self.forward(window, event) {
                    window.request_redraw();
                }
                was_open
                    && match event {
                        // The shell gets the end of a drag that began in it.
                        WindowEvent::MouseInput { state, .. } => {
                            !(held && *state == ElementState::Released)
                        }
                        WindowEvent::KeyboardInput { .. }
                        | WindowEvent::Ime(_)
                        | WindowEvent::MouseWheel { .. } => true,
                        _ => false,
                    }
            }
        };
        if taken {
            window.request_redraw();
        }
        taken
    }

    /// Runs egui for a frame. True when there is something to paint; `again` is when egui wants
    /// the next frame.
    pub fn frame(&mut self, window: &Window, again: &mut Option<Instant>) -> bool {
        if !self.ui.is_open() {
            if self.gui.take().is_some() {
                window.set_cursor(CursorIcon::Text);
                window.set_ime_allowed(true);
            }
            return false;
        }
        // Anew at each opening: programs come and go.
        if self.gui.is_none() {
            self.looking = Some(system::look());
        }
        if let Some(seen) = self.looking.as_ref().and_then(|l| l.try_recv().ok()) {
            self.looking = None;
            self.environment.offer_wsl = seen.offer_wsl;
            self.environment.shells = seen.shells;
            self.ui.set_environment(self.environment.clone());
        }
        if self.ui.installing() {
            self.ui.set_installs(setup::rows());
        }
        let gui = self.gui.get_or_insert_with(|| {
            let context = egui::Context::default();
            let mut state = egui_winit::State::new(
                context.clone(),
                egui::ViewportId::ROOT,
                window,
                Some(window.scale_factor() as f32),
                None,
                None,
            );
            // It learns of focus from events, and the window was focused before it existed.
            state.egui_input_mut().focused = window.has_focus();
            window.set_cursor(CursorIcon::Default);
            Gui {
                state,
                layer: EguiLayer::new(context, 1.0),
            }
        });
        let input = gui.state.take_egui_input(window);
        let (ui, settings, history) = (&mut self.ui, &self.settings, self.history);
        let requests = &mut self.requests;
        let output = gui.layer.context.run_ui(input, |root| {
            requests.extend(ui.show(root, settings, history));
        });
        gui.state
            .handle_platform_output(window, output.platform_output);
        gui.layer.keep(
            output.shapes,
            output.textures_delta,
            output.pixels_per_point,
        );
        // Done here: the dialog belongs to this window.
        let asked = requests.len();
        requests.retain(|r| !matches!(r, Request::ChooseImages));
        if requests.len() != asked {
            self.art.choose(window);
        }
        // Closed with its own button: draw once more without it.
        let wait = if ui.is_open() {
            let viewport = output.viewport_output.get(&egui::ViewportId::ROOT);
            viewport.map(|v| v.repaint_delay)
        } else {
            Some(Duration::ZERO)
        };
        if let Some(at) = wait.and_then(|w| Instant::now().checked_add(w)) {
            *again = Some(again.map_or(at, |a| a.min(at)));
        }
        // Threads do the work; this is when to look again.
        if self.looking.is_some() || self.ui.installing() {
            let at = Instant::now() + Duration::from_millis(200);
            *again = Some(again.map_or(at, |a| a.min(at)));
        }
        self.art.poll(&mut self.ui, &self.settings, again);
        true
    }

    /// Draws the last [`SettingsWindow::frame`] over what is on the surface.
    pub fn paint(&mut self, over: Overlay<'_>) {
        if let Some(gui) = &mut self.gui {
            gui.layer.paint(over, "settings");
        }
    }
}

fn expand(typed: &str, home: Option<&Path>) -> PathBuf {
    let typed = typed.trim();
    let rest = typed
        .strip_prefix('~')
        .and_then(|r| r.strip_prefix(['/', '\\']));
    match (rest, home) {
        (Some(rest), Some(home)) => home.join(rest),
        _ => PathBuf::from(typed),
    }
}

/// Reads a theme file, adds it and picks it. On an error nothing changed (BH-set-07).
fn import(store: &mut Store, typed: &str, home: Option<&Path>) -> Result<String, String> {
    if typed.trim().is_empty() {
        return Err("Type the path of a theme file first.".into());
    }
    let path = expand(typed, home);
    let read = |path: &Path| -> io::Result<String> {
        // A pipe or a device would never end.
        if !fs::metadata(path)?.is_file() {
            return Err(io::Error::other("it is not a file"));
        }
        let mut text = String::new();
        File::open(path)?
            .take(READ_AT_MOST)
            .read_to_string(&mut text)?;
        Ok(text)
    };
    let text = read(&path).map_err(|e| format!("Cannot read {}: {e}.", path.display()))?;
    let theme = tb_store::import_theme(&text)
        .map_err(|e| format!("Not imported: {e}. Nothing changed."))?;
    let added = store.apply(Change::AddTheme(theme)).map_err(say)?;
    let Some(id) = added.new_theme else {
        return Err("The theme was not added.".into());
    };
    store.apply(Change::SelectTheme(id)).map_err(say)?;
    let name = current_name(store);
    Ok(format!("Imported {name}."))
}

/// Writes the theme to a new file. A file that is there is never overwritten.
fn export(store: &Store, id: &ThemeId, typed: &str, home: Option<&Path>) -> Result<String, String> {
    let settings = store.snapshot();
    let Some(theme) = settings.find_theme(id) else {
        return Err("That theme is gone.".into());
    };
    let path = if typed.trim().is_empty() {
        let name = format!("{}.templebash-theme.json", theme.id.as_str());
        home.map_or_else(|| PathBuf::from(&name), |home| home.join(&name))
    } else {
        expand(typed, home)
    };
    let shown = path.display();
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .map_err(|e| match e.kind() {
            io::ErrorKind::AlreadyExists => {
                format!("{shown} is there already. Choose another name.")
            }
            _ => format!("Cannot write {shown}: {e}."),
        })?;
    file.write_all(tb_store::export_theme(theme).as_bytes())
        .map_err(|e| format!("Cannot write {shown}: {e}."))?;
    Ok(format!("Exported to {shown}."))
}

fn current_name(store: &Store) -> String {
    let settings = store.snapshot();
    let theme = settings.find_theme(&settings.theme);
    theme.map_or_else(String::new, |t| t.name.clone())
}

fn say(error: StoreError) -> String {
    match std::error::Error::source(&error) {
        Some(why) => format!("{error}: {why}."),
        None => format!("{error}."),
    }
}

/// Does what Settings asked. What cannot be done is said in the window.
pub fn carry_out(
    store: &mut Store,
    ui: &mut SettingsUi,
    requests: Vec<Request>,
    home: Option<&Path>,
) {
    for request in requests {
        let done = match request {
            Request::Apply(Change::SetShell(ShellChoice::Program(path)))
                if !(path.is_absolute() && path.is_file()) =>
            {
                Err(format!(
                    "{} is not a program here. Type its full path.",
                    path.display()
                ))
            }
            Request::Apply(change) => {
                let copy = matches!(change, Change::AddTheme(_));
                store.apply(change).map_err(say).and_then(|applied| {
                    // A duplicate is what the user now works on.
                    if let Some(id) = applied.new_theme.filter(|_| copy) {
                        store.apply(Change::SelectTheme(id)).map_err(say)?;
                    }
                    Ok(None)
                })
            }
            Request::Undo => store.undo().map(|_| Some("Undone.".into())).map_err(say),
            Request::Redo => store.redo().map(|_| Some("Redone.".into())).map_err(say),
            Request::ImportTheme => import(store, ui.theme_path(), home).map(Some),
            Request::ExportTheme(id) => export(store, &id, ui.theme_path(), home).map(Some),
            Request::ImportImage => art_import::add(ui, home).map(|()| None),
            // Setup's own, done before this.
            Request::RunSetup
            | Request::Install(_)
            | Request::OpenInstallPage
            | Request::OpenPolicies => Ok(None),
            // Done by the window, which has the dialog's parent.
            Request::ChooseImages => Ok(None),
            Request::ReadAllowedCommands => {
                ui.set_allowed_commands(tb_store::allowed_commands(store.path()));
                Ok(None)
            }
            Request::AllowCommand(command) => tb_store::allow_command(store.path(), &command)
                .map(|()| {
                    ui.set_allowed_commands(tb_store::allowed_commands(store.path()));
                    Some("Allowed.".into())
                })
                .map_err(|e| format!("The command was not allowed: {e}.")),
            Request::TakeBackCommand(command) => {
                tb_store::take_back_command(store.path(), &command)
                    .map(|()| {
                        ui.set_allowed_commands(tb_store::allowed_commands(store.path()));
                        Some("Taken back.".into())
                    })
                    .map_err(|e| format!("The command is still allowed: {e}."))
            }
        };
        match done {
            Ok(Some(message)) => ui.say(message, false),
            Ok(None) => {}
            Err(message) => ui.say(message, true),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::process;

    use tb_core::change::{ColorSlot, ThemeEdit};
    use tb_core::clock::SystemClock;
    use tb_core::color::Rgb;
    use tb_core::input::Key;

    use super::*;
    use crate::keys::COMMAND;

    fn press(key: Key, mods: Modifiers) -> KeyEvent {
        KeyEvent {
            key,
            mods,
            text: None,
            repeat: false,
        }
    }

    /// The keys the default settings give `action` on this system.
    fn keys_for(action: Action) -> KeyEvent {
        let settings = Settings::default();
        let shortcut = settings.shortcuts.iter().find(|s| s.action == action);
        let chord = shortcut.expect("a default shortcut").chord;
        press(chord.key, chord.mods)
    }

    fn window() -> SettingsWindow {
        SettingsWindow::new(Arc::new(Settings::default()), false, false)
    }

    /// An empty folder of this test's own.
    fn folder(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!("tb-app-{}-{name}", process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        path
    }

    #[test]
    fn nothing_typed_in_settings_reaches_the_shell() {
        let mut settings = window();
        assert_eq!(settings.key(&keys_for(Action::OpenSettings)), Goes::Nowhere);

        let typed = [
            press(Key::Char('a'), Modifiers::empty()),
            press(Key::Enter, Modifiers::empty()),
            press(Key::Char('c'), Modifiers::CTRL),
            keys_for(Action::NewTab),
            press(Key::Escape, Modifiers::empty()),
        ];
        for key in typed {
            assert_ne!(settings.key(&key), Goes::ToTerminal, "{key:?}");
        }

        // Esc closed it: typing is the shell's again.
        assert!(!settings.is_open());
        let a = press(Key::Char('a'), Modifiers::empty());
        assert_eq!(settings.key(&a), Goes::ToTerminal);
    }

    #[test]
    fn ctrl_z_brings_the_theme_back() {
        let path = folder("undo").join("settings.json");
        let (mut store, _) = Store::open(path, Arc::new(SystemClock::default()));
        let before = store.snapshot();
        let mut settings = window();
        settings.key(&keys_for(Action::OpenSettings));
        let edit = ThemeEdit::Color(ColorSlot::Background, Rgb::hex(0x102030));
        let change = Change::EditTheme(before.theme.clone(), edit);
        carry_out(
            &mut store,
            &mut settings.ui,
            vec![Request::Apply(change)],
            None,
        );
        assert_ne!(store.snapshot().theme, before.theme);

        settings.key(&press(Key::Char('z'), COMMAND));
        let requests = settings.take_requests();
        carry_out(&mut store, &mut settings.ui, requests, None);

        assert_eq!(store.snapshot(), before);
    }

    #[test]
    fn exporting_a_theme_does_not_overwrite_a_file() {
        let home = folder("export");
        let (store, _) = Store::open(home.join("settings.json"), Arc::new(SystemClock::default()));
        let kept = home.join("notes.txt");
        fs::write(&kept, "mine").unwrap();
        let theme = store.snapshot().theme.clone();

        assert!(export(&store, &theme, "~/notes.txt", Some(&home)).is_err());

        assert_eq!(fs::read_to_string(&kept).unwrap(), "mine");
    }
}
