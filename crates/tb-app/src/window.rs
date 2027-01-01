//! One window: its renderer and the winit events that become terminal or menu input.

use std::sync::Arc;
use std::time::{Duration, Instant};

use tb_core::clock::SystemClock;
use tb_core::geom::{CellPos, PixelSize};
use tb_core::id::ViewId;
use tb_core::input::{CellSide, Modifiers, MouseButton, MouseEvent, MouseKind};
use tb_core::settings::{Settings, WindowSettings};
use tb_panes::SplitDirection;
use tb_render::{Frame, Layer, Overlay, RenderStyle, Renderer};
use tb_settings::{Section, egui};
use winit::dpi::{LogicalSize, PhysicalPosition, PhysicalSize};
use winit::event::{ElementState, Ime, MouseScrollDelta, Touch, TouchPhase, WindowEvent};
use winit::event_loop::ActiveEventLoop;
use winit::window::{CursorIcon, WindowAttributes, WindowId};

use crate::keys;
use crate::menu_window::MenuWindow;
use crate::report;
use crate::scroll;
use crate::settings_window::SettingsWindow;
use crate::terminal::{Effect, Spawner, Terminal};

/// Presses closer together than this on one cell count as a double or triple click.
const MULTI_CLICK: Duration = Duration::from_millis(400);
/// A finger held this long opens the menu (BH-term-11).
const LONG_PRESS: Duration = Duration::from_millis(500);
/// How often an open question about a plugin command looks whether that still runs.
const LOOK: Duration = Duration::from_millis(100);
/// How far a held finger may wander, in logical pixels.
const PRESS_SLOP: f64 = 10.0;

#[derive(Default)]
struct Pointer {
    position: PhysicalPosition<f64>,
    cell: CellPos,
    held: Option<MouseButton>,
    last_press: Option<(Instant, CellPos, MouseButton, u8)>,
    wheel: scroll::Wheel,
    bars: scroll::Scrollbars,
    /// The finger that may be a long press: its number, when it counts, where it went down.
    finger: Option<(u64, Instant, PhysicalPosition<f64>)>,
}

pub struct Window {
    // Before `window`, so that the surface goes first.
    renderer: Renderer,
    /// The graphics device that the painters of Settings and the menu were made on.
    device: u64,
    window: Arc<winit::window::Window>,
    pub terminal: Terminal,
    pub settings: SettingsWindow,
    /// Setup was asked for while the shell's `PATH` was: it opens with what is then found.
    setup_waits: bool,
    modifiers: Modifiers,
    pointer: Pointer,
    menu: MenuWindow,
    focused: bool,
    /// Nothing of the window can be seen.
    hidden: bool,
    title: String,
    /// When the renderer wants the next frame. `None` while nothing moves.
    pub redraw_at: Option<Instant>,
    /// When moving art on the start screen shows its next frame, or its values are read again.
    pub play_at: Option<Instant>,
}

/// Whether what can move on the start screen does.
pub fn start_motion(settings: &Settings, reduced_motion: bool) -> bool {
    let still = reduced_motion && settings.cursor.respect_reduced_motion;
    settings.start_motion && !still
}

pub fn style(settings: &Settings, reduced_motion: bool) -> RenderStyle {
    RenderStyle {
        theme: settings
            .find_theme(&settings.theme)
            .unwrap_or_else(|| tb_core::builtin::default_theme())
            .clone(),
        font_size: settings.font_size,
        cursor: settings.cursor,
        window: settings.window,
        reduced_motion,
    }
}

/// Where winit can blur: macOS, and Wayland with KDE.
fn can_blur(event_loop: &ActiveEventLoop) -> bool {
    #[cfg(target_os = "linux")]
    {
        use winit::platform::wayland::ActiveEventLoopExtWayland;
        let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
        event_loop.is_wayland() && desktop.contains("KDE")
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = event_loop;
        cfg!(target_os = "macos")
    }
}

/// Gives the window its icon. Without one, Windows shows a blank program in the title bar and
/// the taskbar, and an X11 desktop that finds no desktop file shows none. Wayland takes the icon
/// from the desktop file and macOS from the bundle.
fn with_icon(attributes: WindowAttributes) -> WindowAttributes {
    #[cfg(windows)]
    {
        use winit::platform::windows::{IconExtWindows, WindowAttributesExtWindows};
        use winit::window::Icon;
        // Resource 1 of the exe (packaging/windows/templebash.rc). A plain cargo build has none.
        let big = PhysicalSize::new(256, 256);
        attributes
            .with_window_icon(Icon::from_resource(1, None).ok())
            .with_taskbar_icon(Icon::from_resource(1, Some(big)).ok())
    }
    #[cfg(target_os = "linux")]
    {
        // Drawn by packaging/icon/make_icons.py; the type checks its size.
        const PIXELS: &[u8; 128 * 128 * 4] =
            include_bytes!("../../../packaging/icon/templebash.rgba");
        attributes.with_window_icon(winit::window::Icon::from_rgba(PIXELS.to_vec(), 128, 128).ok())
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    attributes
}

/// Only some systems can blur; winit ignores the request on the others (BH-term-15).
fn blurred(window: &WindowSettings) -> bool {
    window.blur > 0 && window.transparency > 0
}

fn pixels(size: PhysicalSize<u32>) -> PixelSize {
    PixelSize {
        width: size.width,
        height: size.height,
    }
}

impl Window {
    pub fn open(
        event_loop: &ActiveEventLoop,
        spawner: Spawner,
        settings: &Settings,
        reduced_motion: bool,
    ) -> Result<Self, String> {
        let attributes = WindowAttributes::default()
            .with_title("templebash")
            .with_inner_size(LogicalSize::new(960.0, 600.0))
            .with_min_inner_size(LogicalSize::new(240.0, 120.0))
            .with_transparent(true)
            .with_blur(blurred(&settings.window));
        #[cfg(target_os = "linux")]
        let attributes = {
            use winit::platform::wayland::WindowAttributesExtWayland;
            attributes.with_name("templebash", "templebash")
        };
        let window = event_loop
            .create_window(with_icon(attributes))
            .map_err(|e| e.to_string())?;
        let window = Arc::new(window);
        window.set_ime_allowed(true);
        window.set_cursor(CursorIcon::Text);
        let renderer = Renderer::for_window(
            Arc::clone(&window),
            pixels(window.inner_size()),
            window.scale_factor(),
            style(settings, reduced_motion),
            Arc::new(SystemClock::default()),
        )
        .map_err(|e| e.to_string())?;
        let cells = scroll::cells(
            renderer.grid_size(),
            pixels(window.inner_size()),
            renderer.cell_metrics(),
            window.scale_factor(),
        );
        let mut terminal = Terminal::new(spawner, cells, settings.shortcuts.clone());
        terminal.set_pane_style(settings.panes);
        terminal.set_theme(settings.theme.clone());
        terminal.set_start_motion(start_motion(settings, reduced_motion));
        terminal.menu.set_own_themes(&settings.own_themes);
        window.request_redraw();
        let blur = can_blur(event_loop);
        let settings = SettingsWindow::new(Arc::new(settings.clone()), blur, reduced_motion);
        let mut opened = Self {
            device: renderer.device_generation(),
            renderer,
            window,
            terminal,
            settings,
            setup_waits: false,
            modifiers: Modifiers::empty(),
            pointer: Pointer::default(),
            menu: MenuWindow::default(),
            focused: true,
            hidden: false,
            title: String::new(),
            redraw_at: None,
            play_at: None,
        };
        opened.fit();
        Ok(opened)
    }

    /// Tells the terminal the size of a cell, which the menu's place is counted in.
    fn fit(&mut self) {
        let cell = self.renderer.cell_metrics();
        let scale = self.window.scale_factor() as f32;
        self.terminal.set_cell_size(egui::vec2(
            cell.width as f32 / scale,
            cell.height as f32 / scale,
        ));
    }

    /// A pixel of the window in the menu's units.
    fn point(&self, at: PhysicalPosition<f64>) -> egui::Pos2 {
        let at = at.to_logical::<f32>(self.window.scale_factor());
        egui::pos2(at.x, at.y)
    }

    fn cell_at(&self, at: PhysicalPosition<f64>) -> CellPos {
        let cell = self.renderer.cell_metrics();
        let of = |pixel: f64, size: u32| (pixel.max(0.0) / f64::from(size)) as u16;
        CellPos::new(of(at.x, cell.width), of(at.y, cell.height))
    }

    /// Gives the menu a button of the pointer or a finger.
    fn menu_button(&mut self, at: egui::Pos2, button: MouseButton, pressed: bool) {
        let button = match button {
            MouseButton::Left => egui::PointerButton::Primary,
            MouseButton::Middle => egui::PointerButton::Middle,
            MouseButton::Right => egui::PointerButton::Secondary,
        };
        self.menu.push(egui::Event::PointerMoved(at));
        self.menu.push(egui::Event::PointerButton {
            pos: at,
            button,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
        self.request_redraw();
    }

    /// Winit sends fingers apart from the mouse: they work the menu and hold it open.
    fn touch(&mut self, touch: Touch) -> Vec<Effect> {
        // Settings has had it already.
        if self.settings.is_open() {
            return Vec::new();
        }
        let at = self.point(touch.location);
        if self.terminal.menu.is_open() {
            self.pointer.finger = None;
            match touch.phase {
                TouchPhase::Started if self.terminal.menu.contains(at) => {
                    self.menu_button(at, MouseButton::Left, true);
                }
                TouchPhase::Started => self.terminal.close_menu(),
                TouchPhase::Moved => {
                    self.menu.push(egui::Event::PointerMoved(at));
                    self.request_redraw();
                }
                TouchPhase::Ended => self.menu_button(at, MouseButton::Left, false),
                TouchPhase::Cancelled => self.menu.push(egui::Event::PointerGone),
            }
            return Vec::new();
        }
        match (touch.phase, self.pointer.finger) {
            (TouchPhase::Started, _) => {
                let due = Instant::now() + LONG_PRESS;
                self.pointer.finger = Some((touch.id, due, touch.location));
            }
            (TouchPhase::Moved, Some((id, _, start))) if id == touch.id => {
                let slop = PRESS_SLOP * self.window.scale_factor();
                if (touch.location.x - start.x).hypot(touch.location.y - start.y) > slop {
                    self.pointer.finger = None;
                }
            }
            (TouchPhase::Ended | TouchPhase::Cancelled, _) => self.pointer.finger = None,
            _ => {}
        }
        Vec::new()
    }

    /// When a held finger becomes a long press.
    pub fn press_at(&self) -> Option<Instant> {
        self.pointer.finger.map(|(_, due, _)| due)
    }

    /// Takes in what a view of this window has to say.
    pub fn poll(&mut self, view: ViewId) -> Vec<Effect> {
        self.read_plugin_job();
        self.terminal.poll(view)
    }

    /// Has the terminal take in what its plugin commands answered and are still changing.
    pub fn read_plugin_job(&mut self) {
        self.terminal.read_plugin_job();
    }

    /// Takes Settings out of the way of a question.
    pub fn show_question(&mut self) {
        self.settings.ui.close();
        self.cover();
        self.request_redraw();
    }

    /// Nothing tells the window that a plugin command has ended, or that another second of it
    /// has passed, so it looks again.
    pub fn look_at(&self, now: Instant) -> Option<Instant> {
        let looks = self.terminal.awaits_plugin_job() || self.terminal.counts_seconds();
        looks.then(|| now + LOOK)
    }

    pub fn tick(&mut self, now: Instant) -> Vec<Effect> {
        if let Some((_, due, at)) = self.pointer.finger
            && due <= now
        {
            self.pointer.finger = None;
            self.terminal.open_menu(self.cell_at(at));
        }
        self.read_plugin_job();
        // Not behind Settings, nor in a window that nobody sees.
        let seen = !self.hidden && !self.settings.is_open();
        let frame = seen.then(|| self.terminal.play_start_screen(now)).flatten();
        let window = &self.window;
        let minimised = || window.is_minimized() == Some(true);
        let read = seen.then(|| self.terminal.refresh_start_screen(now, minimised));
        self.play_at = [frame, read.flatten()].into_iter().flatten().min();
        self.terminal.settle_question()
    }

    pub fn id(&self) -> WindowId {
        self.window.id()
    }

    pub fn request_redraw(&self) {
        self.window.request_redraw();
    }

    /// Opens Settings for the menus; its own chord opens it without the terminal.
    pub fn open_settings(&mut self) {
        self.settings.ui.open(Section::Themes);
        self.cover();
        self.request_redraw();
    }

    /// Opens first-run setup, which stands where Settings does.
    pub fn open_setup(&mut self) {
        if self.terminal.looking {
            self.setup_waits = true;
            return;
        }
        self.settings.ui.open_setup(crate::setup::found());
        self.cover();
        self.request_redraw();
    }

    /// Until [`Window::path_known`], what looks for programs waits: they may not be found yet.
    pub fn wait_for_path(&mut self) {
        self.terminal.looking = true;
    }

    /// Opens what waited.
    pub fn path_known(&mut self) {
        self.terminal.path_known();
        if std::mem::take(&mut self.setup_waits) {
            self.open_setup();
        }
    }

    /// Settings covers the terminal: nothing of the menu stays behind it.
    fn cover(&mut self) {
        self.terminal.close_menu();
        // Settings takes the input method from here on, so a half composed text would never end
        // and would hold back every key afterwards.
        self.terminal.set_preedit(String::new());
        self.pointer.finger = None;
    }

    pub fn restyle(&mut self, style: RenderStyle) {
        self.window.set_blur(blurred(&style.window));
        self.renderer.set_style(style);
        self.resize_shells(self.window.inner_size());
        self.fit();
        self.request_redraw();
    }

    fn resize(&mut self, size: PhysicalSize<u32>, scale: f64) {
        self.renderer.resize(pixels(size), scale);
        self.terminal.close_menu();
        self.fit();
        self.resize_shells(size);
        self.request_redraw();
    }

    /// Fits the shells to a window of `size`. A minimised window has none; they keep theirs.
    fn resize_shells(&mut self, size: PhysicalSize<u32>) {
        if size.width > 0 && size.height > 0 {
            self.terminal.resize(scroll::cells(
                self.renderer.grid_size(),
                pixels(size),
                self.renderer.cell_metrics(),
                self.window.scale_factor(),
            ));
        }
    }

    fn mouse(&mut self, kind: MouseKind, clicks: u8) -> Vec<Effect> {
        let width = f64::from(self.renderer.cell_metrics().width);
        let within = self.pointer.position.x.max(0.0) % width;
        let side = if within * 2.0 < width {
            CellSide::Left
        } else {
            CellSide::Right
        };
        self.terminal.mouse(MouseEvent {
            kind,
            pos: self.pointer.cell,
            side,
            mods: self.modifiers,
            clicks,
        })
    }

    fn press(&mut self, button: MouseButton) -> Vec<Effect> {
        let now = Instant::now();
        let clicks = match self.pointer.last_press {
            Some((at, cell, last, clicks))
                if now - at < MULTI_CLICK && cell == self.pointer.cell && last == button =>
            {
                clicks % 3 + 1
            }
            _ => 1,
        };
        self.pointer.last_press = Some((now, self.pointer.cell, button, clicks));
        self.pointer.held = Some(button);
        self.mouse(MouseKind::Press(button), clicks)
    }

    /// The left button on a scrollbar, and the end of a drag of one. Nothing of it reaches the
    /// view: no text is selected and no program hears of it. True when the event was the bar's.
    fn bar_button(&mut self, state: ElementState, button: MouseButton) -> bool {
        if button != MouseButton::Left {
            return false;
        }
        let taken = match state {
            ElementState::Released => self.pointer.bars.release(),
            ElementState::Pressed if self.terminal.menu.is_open() => false,
            ElementState::Pressed => match self.pointer.bars.press(self.pointer.position) {
                Some(to) => {
                    if let Some((view, first)) = to {
                        self.terminal.scroll_view_to(view, first);
                    }
                    true
                }
                None => false,
            },
        };
        if taken {
            self.request_redraw();
        }
        taken
    }

    fn wheel(&mut self, delta: MouseScrollDelta) -> Vec<Effect> {
        // A program that takes the mouse gets its events at the usual pace.
        let takes = self
            .terminal
            .program_takes_wheel(self.pointer.cell, self.modifiers);
        let speed = if takes {
            1.0
        } else {
            self.settings.scroll_speed()
        };
        let high = self.renderer.cell_metrics().height;
        let lines = self.pointer.wheel.lines(delta, high, speed);
        if lines == 0 {
            return Vec::new();
        }
        self.mouse(MouseKind::Scroll { lines }, 1)
    }

    /// Settings and the menu scroll by the wheel at the chosen speed; a view counts its own.
    fn paced(&self, mut event: WindowEvent) -> WindowEvent {
        if let WindowEvent::MouseWheel { delta, .. } = &mut event
            && (self.settings.is_open() || self.terminal.menu.is_open())
        {
            *delta = scroll::paced(*delta, self.settings.scroll_speed());
        }
        event
    }

    pub fn event(&mut self, event: WindowEvent) -> Vec<Effect> {
        let event = self.paced(event);
        let held = self.pointer.held.is_some();
        if self
            .settings
            .takes(&self.window, &event, self.modifiers, held)
        {
            if self.settings.is_open() {
                self.cover();
            }
            return Vec::new();
        }
        // For every way of closing that the event may be.
        self.read_plugin_job();
        match event {
            WindowEvent::CloseRequested => return self.terminal.request_close(),
            WindowEvent::RedrawRequested => return self.draw(),
            WindowEvent::Resized(size) => self.resize(size, self.window.scale_factor()),
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                self.resize(self.window.inner_size(), scale_factor);
            }
            WindowEvent::Occluded(hidden) => {
                self.hidden = hidden;
                if !hidden {
                    self.request_redraw();
                }
            }
            WindowEvent::Focused(focused) => {
                self.focused = focused;
                if !focused {
                    self.terminal.close_menu();
                    self.pointer.bars.release();
                }
                self.request_redraw();
            }
            WindowEvent::ModifiersChanged(modifiers) => {
                self.modifiers = keys::modifiers(modifiers.state());
            }
            WindowEvent::KeyboardInput {
                event,
                is_synthetic: false,
                ..
            } if event.state == ElementState::Pressed && !self.terminal.composing() => {
                if let Some(key) = keys::key_event(&event, self.modifiers) {
                    return self.terminal.key(&key);
                }
            }
            WindowEvent::Ime(Ime::Preedit(text, _)) => self.terminal.set_preedit(text),
            WindowEvent::Ime(Ime::Commit(text)) => return self.terminal.commit(&text),
            WindowEvent::Ime(Ime::Disabled) => self.terminal.set_preedit(String::new()),
            WindowEvent::CursorMoved { position, .. } => {
                self.pointer.position = position;
                self.pointer.cell = self.cell_at(position);
                if self.settings.is_open() {
                    return Vec::new();
                }
                if self.pointer.bars.holding() {
                    if let Some((view, first)) = self.pointer.bars.drag(position) {
                        self.terminal.scroll_view_to(view, first);
                        self.request_redraw();
                    }
                    return Vec::new();
                }
                let over_menu = self.terminal.menu.is_open();
                if over_menu {
                    self.menu
                        .push(egui::Event::PointerMoved(self.point(position)));
                    self.request_redraw();
                }
                let held = self.pointer.held;
                let effects = self.mouse(MouseKind::Move { held }, 1);
                self.window
                    .set_cursor(match self.terminal.divider_at(self.pointer.cell) {
                        _ if over_menu || self.pointer.bars.over(position) => CursorIcon::Default,
                        Some(SplitDirection::Right) => CursorIcon::ColResize,
                        Some(SplitDirection::Down) => CursorIcon::RowResize,
                        None => CursorIcon::Text,
                    });
                return effects;
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let button = match button {
                    winit::event::MouseButton::Left => MouseButton::Left,
                    winit::event::MouseButton::Middle => MouseButton::Middle,
                    winit::event::MouseButton::Right => MouseButton::Right,
                    _ => return Vec::new(),
                };
                if self.bar_button(state, button) {
                    return Vec::new();
                }
                if self.terminal.menu.is_open() {
                    let at = self.point(self.pointer.position);
                    let pressed = state == ElementState::Pressed;
                    // The menu gets its own clicks, and every release.
                    if self.terminal.menu.contains(at) || !pressed {
                        self.menu_button(at, button, pressed);
                        if pressed {
                            return Vec::new();
                        }
                    }
                }
                return match state {
                    ElementState::Pressed => self.press(button),
                    ElementState::Released => {
                        self.pointer.held = None;
                        self.mouse(MouseKind::Release(button), 1)
                    }
                };
            }
            WindowEvent::MouseWheel { delta, .. } if self.terminal.menu.is_open() => {
                let (unit, delta) = match delta {
                    MouseScrollDelta::LineDelta(x, y) => {
                        (egui::MouseWheelUnit::Line, egui::vec2(x, y))
                    }
                    MouseScrollDelta::PixelDelta(moved) => {
                        let moved = moved.to_logical::<f32>(self.window.scale_factor());
                        (egui::MouseWheelUnit::Point, egui::vec2(moved.x, moved.y))
                    }
                };
                self.menu.push(egui::Event::MouseWheel {
                    unit,
                    delta,
                    phase: egui::TouchPhase::Move,
                    modifiers: egui::Modifiers::NONE,
                    source: egui::MouseWheelSource::Unknown,
                });
                self.request_redraw();
            }
            WindowEvent::MouseWheel { delta, .. } => return self.wheel(delta),
            WindowEvent::CursorLeft { .. } => self.menu.push(egui::Event::PointerGone),
            WindowEvent::Touch(touch) => return self.touch(touch),
            _ => {}
        }
        Vec::new()
    }

    fn draw(&mut self) -> Vec<Effect> {
        // A lost device was replaced: what egui made on the old one must not be painted with.
        let device = self.renderer.device_generation();
        if std::mem::replace(&mut self.device, device) != device {
            self.settings.drop_gui();
            self.menu.drop_gui();
        }
        let size = self.window.inner_size();
        let mut menu_again = None;
        let chosen = self.menu.frame(
            &mut self.terminal.menu,
            [size.width, size.height],
            self.window.scale_factor() as f32,
            &mut menu_again,
        );
        let effects = chosen.map_or_else(Vec::new, |action| self.terminal.menu_chose(action));
        if chosen.is_some() {
            self.window.set_cursor(CursorIcon::Text);
        }
        // Read with the panes: no poll comes between them.
        let from_shell = self.terminal.shell_has_output();
        let panes = self.terminal.panes(self.focused);
        let layers: Vec<Layer<'_>> = panes
            .iter()
            .map(|p| Layer {
                view: p.view,
                origin: p.origin,
                grid: &p.grid,
                focused: p.focused,
            })
            .collect();
        let frame = Frame {
            size: self.renderer.grid_size(),
            layers: &layers,
        };
        let bars = self.pointer.bars.show(
            &self.terminal.scrolled(&panes),
            self.renderer.cell_metrics(),
            pixels(size),
            self.window.scale_factor(),
        );
        self.renderer
            .set_scrollbars(bars, self.terminal.base_panes());
        let mut egui_again = None;
        // Read at each frame, so that it follows the window while it is resized.
        if self.settings.is_open() {
            let view = self.terminal.start_view_size();
            self.settings.ui.set_view(view);
            let readings = self.terminal.start_readings();
            self.settings.ui.set_readings(readings);
        }
        let settings = self.settings.frame(&self.window, &mut egui_again);
        let menu = self.terminal.menu.is_open();
        let mut paint = |over: Overlay<'_>| {
            if settings {
                self.settings.paint(over);
            } else {
                self.menu.paint(over);
            }
        };
        let overlay: Option<&mut dyn FnMut(Overlay<'_>)> = if settings || menu {
            Some(&mut paint)
        } else {
            None
        };
        self.redraw_at = match self.renderer.render(&frame, overlay) {
            Ok(status) => {
                report::started();
                if from_shell && status.presented {
                    report::shell_shown();
                }
                let blink = status.redraw_after.map(|after| Instant::now() + after);
                [blink, menu_again].into_iter().flatten().min()
            }
            Err(error) => {
                report::draw_failed(&format!("cannot draw: {error}"));
                None
            }
        };
        self.redraw_at = [self.redraw_at, egui_again].into_iter().flatten().min();
        // Where the input method puts its candidates. Settings places its own.
        if let Some(pane) = panes.first()
            && !self.settings.is_open()
        {
            let cell = self.renderer.cell_metrics();
            let cursor = pane.grid.cursor.pos;
            self.window.set_ime_cursor_area(
                PhysicalPosition::new(
                    u32::from(pane.origin.col + cursor.col) * cell.width,
                    u32::from(pane.origin.row + cursor.row) * cell.height,
                ),
                PhysicalSize::new(cell.width, cell.height),
            );
        }
        let title = self.terminal.title();
        if title != self.title {
            self.window.set_title(&if title.is_empty() {
                "templebash".into()
            } else {
                format!("{title} - templebash")
            });
            self.title = title;
        }
        effects
    }
}
