//! One window: its renderer and the winit events that become terminal input.

use std::sync::Arc;
use std::time::{Duration, Instant};

use tb_core::clock::SystemClock;
use tb_core::geom::{CellPos, PixelSize};
use tb_core::input::{CellSide, Modifiers, MouseButton, MouseEvent, MouseKind};
use tb_core::settings::{Settings, WindowSettings};
use tb_panes::SplitDirection;
use tb_render::{Frame, Layer, Overlay, RenderStyle, Renderer};
use winit::dpi::{LogicalSize, PhysicalPosition, PhysicalSize};
use winit::event::{ElementState, Ime, MouseScrollDelta, WindowEvent};
use winit::event_loop::ActiveEventLoop;
use winit::window::{CursorIcon, WindowAttributes, WindowId};

use crate::keys;
use crate::report;
use crate::settings_window::SettingsWindow;
use crate::terminal::{Effect, Spawner, Terminal};

/// Presses closer together than this on one cell count as a double or triple click.
const MULTI_CLICK: Duration = Duration::from_millis(400);
/// Lines per notch of a mouse wheel.
const WHEEL_LINES: f32 = 3.0;

#[derive(Default)]
struct Pointer {
    position: PhysicalPosition<f64>,
    cell: CellPos,
    held: Option<MouseButton>,
    last_press: Option<(Instant, CellPos, MouseButton, u8)>,
    /// Wheel movement not yet worth a line.
    wheel: f32,
}

pub struct Window {
    // Before `window`, so that the surface goes first.
    renderer: Renderer,
    window: Arc<winit::window::Window>,
    pub terminal: Terminal,
    pub settings: SettingsWindow,
    modifiers: Modifiers,
    pointer: Pointer,
    focused: bool,
    title: String,
    /// When the renderer wants the next frame. `None` while nothing moves.
    pub redraw_at: Option<Instant>,
}

pub fn style(settings: &Settings, reduced_motion: bool) -> RenderStyle {
    let fallback = || &tb_core::builtin::themes()[1];
    RenderStyle {
        theme: settings
            .find_theme(&settings.theme)
            .unwrap_or_else(fallback)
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
            .create_window(attributes)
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
        let mut terminal = Terminal::new(spawner, renderer.grid_size(), settings.shortcuts.clone());
        terminal.set_pane_style(settings.panes);
        window.request_redraw();
        let blur = can_blur(event_loop);
        let settings = SettingsWindow::new(Arc::new(settings.clone()), blur, reduced_motion);
        Ok(Self {
            renderer,
            window,
            terminal,
            settings,
            modifiers: Modifiers::empty(),
            pointer: Pointer::default(),
            focused: true,
            title: String::new(),
            redraw_at: None,
        })
    }

    pub fn id(&self) -> WindowId {
        self.window.id()
    }

    pub fn request_redraw(&self) {
        self.window.request_redraw();
    }

    pub fn restyle(&mut self, style: RenderStyle) {
        self.window.set_blur(blurred(&style.window));
        self.renderer.set_style(style);
        self.terminal.resize(self.renderer.grid_size());
        self.request_redraw();
    }

    fn resize(&mut self, size: PhysicalSize<u32>, scale: f64) {
        self.renderer.resize(pixels(size), scale);
        // A minimised window has no size; the shells keep theirs.
        if size.width > 0 && size.height > 0 {
            self.terminal.resize(self.renderer.grid_size());
        }
        self.request_redraw();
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

    fn wheel(&mut self, delta: MouseScrollDelta) -> Vec<Effect> {
        self.pointer.wheel += match delta {
            MouseScrollDelta::LineDelta(_, y) => y * WHEEL_LINES,
            MouseScrollDelta::PixelDelta(moved) => {
                moved.y as f32 / self.renderer.cell_metrics().height as f32
            }
        };
        let whole = self.pointer.wheel.trunc();
        self.pointer.wheel -= whole;
        if whole == 0.0 {
            return Vec::new();
        }
        let lines = whole as i32;
        self.mouse(MouseKind::Scroll { lines }, 1)
    }

    pub fn event(&mut self, event: WindowEvent) -> Vec<Effect> {
        let held = self.pointer.held.is_some();
        if self
            .settings
            .takes(&self.window, &event, self.modifiers, held)
        {
            return Vec::new();
        }
        match event {
            WindowEvent::CloseRequested => return self.terminal.request_close(),
            WindowEvent::RedrawRequested => self.draw(),
            WindowEvent::Resized(size) => self.resize(size, self.window.scale_factor()),
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                self.resize(self.window.inner_size(), scale_factor);
            }
            WindowEvent::Occluded(false) => self.request_redraw(),
            WindowEvent::Focused(focused) => {
                self.focused = focused;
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
                let cell = self.renderer.cell_metrics();
                let at = |pixel: f64, size: u32| (pixel.max(0.0) / f64::from(size)) as u16;
                self.pointer.position = position;
                self.pointer.cell =
                    CellPos::new(at(position.x, cell.width), at(position.y, cell.height));
                if self.settings.is_open() {
                    return Vec::new();
                }
                let held = self.pointer.held;
                let effects = self.mouse(MouseKind::Move { held }, 1);
                self.window
                    .set_cursor(match self.terminal.divider_at(self.pointer.cell) {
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
                return match state {
                    ElementState::Pressed => self.press(button),
                    ElementState::Released => {
                        self.pointer.held = None;
                        self.mouse(MouseKind::Release(button), 1)
                    }
                };
            }
            WindowEvent::MouseWheel { delta, .. } => return self.wheel(delta),
            _ => {}
        }
        Vec::new()
    }

    fn draw(&mut self) {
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
        let mut egui_again = None;
        let settings = self.settings.frame(&self.window, &mut egui_again);
        let mut paint = |over: Overlay<'_>| self.settings.paint(over);
        let overlay: Option<&mut dyn FnMut(Overlay<'_>)> =
            if settings { Some(&mut paint) } else { None };
        self.redraw_at = match self.renderer.render(&frame, overlay) {
            Ok(status) => {
                report::started();
                status.redraw_after.map(|after| Instant::now() + after)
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
    }
}
