//! The event loop: the windows, and the settings and clipboard they share.

use std::collections::{BTreeSet, HashMap};
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::AtomicU64;
use std::thread::{self, JoinHandle};
use std::time::Instant;

use tb_core::change::Change;
use tb_core::clock::SystemClock;
use tb_core::id::ViewId;
use tb_core::settings::{MAX_FONT_SIZE, MIN_FONT_SIZE, Settings, ShellChoice};
use tb_settings::History;
use tb_store::Store;
use tb_term::ShellCommand;
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::window::WindowId;

use crate::keys::Zoom;
use crate::platform;
use crate::report;
use crate::settings_window;
use crate::setup;
use crate::terminal::{Effect, Spawner};
use crate::window::{self, Window};

const NO_HOME: &str = "No home folder: running on defaults, nothing is saved.";

enum Wake {
    View(ViewId),
    ReducedMotion,
}

struct App {
    store: Store,
    /// Why the settings could not be loaded; shown in the first window.
    problem: Option<String>,
    proxy: EventLoopProxy<Wake>,
    windows: HashMap<WindowId, Window>,
    /// Shells of closed windows that are still being ended.
    closing: Vec<JoinHandle<()>>,
    /// egui's window state, used for its clipboard only; Settings will use the rest.
    clipboard: Option<egui_winit::State>,
    /// Views with something to poll. Polled once per turn of the loop, so that a flood of output
    /// cannot starve input and drawing (NF-scope-05).
    woken: BTreeSet<ViewId>,
    ids: Arc<AtomicU64>,
    reduced_motion: bool,
    /// Nobody has used templebash here: the first window shows setup.
    first_start: bool,
    failed: bool,
}

impl App {
    fn open_window(&mut self, event_loop: &ActiveEventLoop) {
        let settings = self.store.snapshot();
        let proxy = self.proxy.clone();
        let spawner = Spawner {
            command: platform::shell(&settings.shell),
            ids: Arc::clone(&self.ids),
            // Fails only while the program ends.
            wake: Arc::new(move |id| drop(proxy.send_event(Wake::View(id)))),
            home: platform::home(),
        };
        match Window::open(event_loop, spawner, &settings, self.reduced_motion) {
            Ok(mut window) => {
                let history = History {
                    can_undo: self.store.can_undo(),
                    can_redo: self.store.can_redo(),
                };
                window.settings.sync(Arc::clone(&settings), history);
                window.terminal.show_start_screen(&settings);
                window.terminal.explain_command_prompt(
                    settings.shell == ShellChoice::Default
                        && ShellCommand::system_default_is_command_prompt(),
                );
                // A settings problem takes the line from the hint above.
                if let Some(problem) = self.problem.take() {
                    window.terminal.set_notice(problem);
                }
                if std::mem::take(&mut self.first_start) {
                    setup::first_start(&mut self.store, &mut window);
                }
                self.windows.insert(window.id(), window);
            }
            Err(error) => {
                let reason = format!("cannot open a window: {error}");
                if self.windows.is_empty() {
                    report::failure(&reason);
                    self.failed = true;
                    event_loop.exit();
                } else {
                    eprintln!("templebash: {reason}");
                }
            }
        }
    }

    /// Takes a window away without making the others wait for its shells.
    fn retire(&mut self, mut window: Window) {
        self.closing.retain(|shell| !shell.is_finished());
        self.closing.extend(window.terminal.shut_down());
    }

    fn zoom(&mut self, zoom: Zoom) {
        let size = self.store.snapshot().font_size;
        let size = match zoom {
            Zoom::In => size.saturating_add(1),
            Zoom::Out => size.saturating_sub(1),
            Zoom::Reset => Settings::default().font_size,
        };
        let size = size.clamp(MIN_FONT_SIZE, MAX_FONT_SIZE);
        self.change(Change::SetFontSize(size));
    }

    /// Applies one change to the settings and shows it in every window.
    fn change(&mut self, change: Change) {
        let done = self.store.apply(change);
        // A change that could not be written can still be in force, and another process's
        // changes can have been read: show what the store holds now either way.
        self.restyle();
        if let Err(error) = done {
            for window in self.windows.values_mut() {
                window.terminal.set_notice(error.to_string());
            }
        }
    }

    fn restyle(&mut self) {
        let settings = self.store.snapshot();
        let style = window::style(&settings, self.reduced_motion);
        let history = History {
            can_undo: self.store.can_undo(),
            can_redo: self.store.can_redo(),
        };
        for window in self.windows.values_mut() {
            window.terminal.set_shortcuts(settings.shortcuts.clone());
            window.terminal.set_pane_style(settings.panes);
            window.terminal.set_theme(settings.theme.clone());
            window.terminal.menu.set_own_themes(&settings.own_themes);
            window.terminal.retheme_start_screen(&settings);
            window.settings.sync(Arc::clone(&settings), history);
            window.restyle(style.clone());
        }
    }

    fn carry_out(&mut self, event_loop: &ActiveEventLoop, from: WindowId, effects: Vec<Effect>) {
        for effect in effects {
            match effect {
                Effect::CloseWindow => {
                    if let Some(window) = self.windows.remove(&from) {
                        self.retire(window);
                    }
                    if self.windows.is_empty() {
                        event_loop.exit();
                    }
                }
                Effect::NewWindow => self.open_window(event_loop),
                Effect::Copy(text) => {
                    if let Some(clipboard) = &mut self.clipboard {
                        clipboard.set_clipboard_text(text);
                    }
                }
                Effect::Paste => {
                    let clipboard = self.clipboard.as_mut();
                    let text = clipboard.and_then(egui_winit::State::clipboard_text);
                    if let (Some(text), Some(window)) = (text, self.windows.get_mut(&from)) {
                        window.terminal.paste(&text);
                    }
                }
                Effect::Zoom(zoom) => self.zoom(zoom),
                Effect::Theme(theme) => self.change(Change::SelectTheme(theme)),
                Effect::OpenSettings => {
                    if let Some(window) = self.windows.get_mut(&from) {
                        window.open_settings();
                    }
                }
                Effect::OpenPlugins(only) => {
                    if let Some(window) = self.windows.get_mut(&from) {
                        window.open_plugins(only);
                    }
                }
                Effect::Setup => {
                    if let Some(window) = self.windows.get_mut(&from) {
                        window.open_setup();
                    }
                }
                Effect::ShowQuestion => {
                    if let Some(window) = self.windows.get_mut(&from) {
                        window.show_question();
                    }
                }
                Effect::Quit => {
                    let ids: Vec<WindowId> = self.windows.keys().copied().collect();
                    for id in ids {
                        if let Some(window) = self.windows.get_mut(&id) {
                            // A question about a running program must be seen.
                            window.settings.ui.close();
                            window.read_plugin_job();
                            let effects = window.terminal.request_close();
                            self.carry_out(event_loop, id, effects);
                        }
                    }
                }
            }
        }
    }
}

impl ApplicationHandler<Wake> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if !self.windows.is_empty() {
            return;
        }
        self.clipboard = Some(egui_winit::State::new(
            egui_winit::egui::Context::default(),
            egui_winit::egui::ViewportId::ROOT,
            event_loop,
            None,
            None,
            None,
        ));
        self.open_window(event_loop);
    }

    fn user_event(&mut self, _: &ActiveEventLoop, wake: Wake) {
        match wake {
            Wake::View(id) => {
                self.woken.insert(id);
            }
            Wake::ReducedMotion => {
                self.reduced_motion = true;
                self.restyle();
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        let Some(window) = self.windows.get_mut(&id) else {
            return;
        };
        let in_setup = window.settings.ui.in_setup();
        let effects = window.event(event);
        let setup_ended = in_setup && !window.settings.ui.in_setup();
        let mut requests = window.settings.take_requests();
        setup::carry_out(window, &mut requests);
        if !requests.is_empty() {
            let home = platform::home();
            settings_window::carry_out(
                &mut self.store,
                &mut window.settings.ui,
                requests,
                home.as_deref(),
            );
            self.restyle();
        }
        if setup_ended && let Some(window) = self.windows.get_mut(&id) {
            let settings = self.store.snapshot();
            window.terminal.redraw_start_screen(&settings);
        }
        self.carry_out(event_loop, id, effects);
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        for view in std::mem::take(&mut self.woken) {
            let owner = self.windows.values_mut().find(|w| w.terminal.owns(view));
            let Some(window) = owner else {
                continue;
            };
            let (id, effects) = (window.id(), window.poll(view));
            self.carry_out(event_loop, id, effects);
        }
        let now = Instant::now();
        let mut next = None;
        let mut settled = Vec::new();
        for window in self.windows.values_mut() {
            settled.push((window.id(), window.tick(now)));
            let due = window.redraw_at.is_some_and(|at| at <= now);
            if due {
                window.redraw_at = None;
            }
            if window.terminal.take_dirty() || due {
                window.request_redraw();
            }
            let wake = [
                next,
                window.redraw_at,
                window.press_at(),
                window.look_at(now),
            ];
            next = wake.into_iter().flatten().min();
        }
        for (id, effects) in settled {
            self.carry_out(event_loop, id, effects);
        }
        // Idle: sleep until something happens.
        event_loop.set_control_flow(next.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
    }

    fn exiting(&mut self, _: &ActiveEventLoop) {
        for window in std::mem::take(&mut self.windows).into_values() {
            self.retire(window);
        }
        for shell in self.closing.drain(..) {
            // A shell that could not be ended is the system's to clean up.
            let _ = shell.join();
        }
        // Its connection to the display must end before the event loop's does.
        self.clipboard = None;
    }
}

/// Opens the first window and runs until the last one closes.
pub fn run() -> ExitCode {
    let mut builder = EventLoop::<Wake>::with_user_event();
    #[cfg(target_os = "macos")]
    {
        use winit::platform::macos::EventLoopBuilderExtMacOS;
        // Its Quit item would end the program without asking (BR-term-07).
        builder.with_default_menu(false);
    }
    let event_loop = match builder.build() {
        Ok(event_loop) => event_loop,
        Err(error) => {
            report::failure(&format!("cannot start: {error}"));
            return ExitCode::FAILURE;
        }
    };
    let settings_file = platform::settings_path();
    // Before the store, which makes and renames files.
    let first_start = settings_file.as_deref().is_some_and(setup::is_first_start);
    let clock = Arc::new(SystemClock::default());
    let (store, problem) = match settings_file {
        Some(file) => {
            let (store, problem) = Store::open(file, clock);
            (store, problem.map(|p| p.to_string()))
        }
        None => (Store::unsaved(clock), Some(NO_HOME.to_owned())),
    };
    let proxy = event_loop.create_proxy();
    let ask = proxy.clone();
    thread::spawn(move || {
        if platform::reduced_motion() {
            let _ = ask.send_event(Wake::ReducedMotion);
        }
    });
    let mut app = App {
        store,
        problem,
        proxy,
        windows: HashMap::new(),
        closing: Vec::new(),
        clipboard: None,
        woken: BTreeSet::new(),
        ids: Arc::new(AtomicU64::new(1)),
        reduced_motion: false,
        first_start,
        failed: false,
    };
    match event_loop.run_app(&mut app) {
        Ok(()) if !app.failed => ExitCode::SUCCESS,
        Ok(()) => ExitCode::FAILURE,
        Err(error) => {
            report::failure(&format!("stopped: {error}"));
            ExitCode::FAILURE
        }
    }
}
