//! Draws grids: glyphs, borders, cursor animation, transparency.

// Stubs: the slice that implements this crate removes this line.
#![allow(unused_variables)]

use std::sync::Arc;
use std::time::Duration;

use tb_core::clock::Clock;
use tb_core::geom::{CellPos, GridSize, PixelSize};
use tb_core::grid::GridSnapshot;
use tb_core::id::ViewId;
use tb_core::settings::{CursorSettings, WindowSettings};
use tb_core::theme::Theme;

pub use wgpu;

/// How to draw. Colours come from the theme.
#[derive(Debug, Clone, PartialEq)]
pub struct RenderStyle {
    pub theme: Theme,
    /// Logical pixels.
    pub font_size: u16,
    pub cursor: CursorSettings,
    pub window: WindowSettings,
    /// The system asks for less motion (BH-term-08).
    pub reduced_motion: bool,
}

/// One grid placed in the window. The chrome (bars, borders, menus) is a layer too.
#[derive(Debug, Clone, Copy)]
pub struct Layer<'a> {
    /// Identifies the grid between frames, so that its cursor can glide. `None` for chrome.
    pub view: Option<ViewId>,
    pub origin: CellPos,
    pub grid: &'a GridSnapshot,
    /// Only the focused layer's cursor blinks and moves.
    pub focused: bool,
}

/// Everything in the window, back to front.
#[derive(Debug, Clone, Copy)]
pub struct Frame<'a> {
    pub size: GridSize,
    pub layers: &'a [Layer<'a>],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CellMetrics {
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FrameStatus {
    /// Draw again after this long, for blink and animation. `None` when nothing moves.
    pub redraw_after: Option<Duration>,
}

/// A drawn frame: `width * height * 4` bytes of RGBA, row by row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image {
    pub size: PixelSize,
    pub rgba: Vec<u8>,
}

/// What another painter (egui) needs to draw on top of a frame.
pub struct Overlay<'a> {
    pub device: &'a wgpu::Device,
    pub queue: &'a wgpu::Queue,
    pub encoder: &'a mut wgpu::CommandEncoder,
    pub target: &'a wgpu::TextureView,
    pub format: wgpu::TextureFormat,
    pub size: PixelSize,
}

#[derive(Debug, thiserror::Error)]
pub enum RenderError {
    #[error("no usable graphics adapter")]
    NoAdapter,
    #[error("graphics device: {0}")]
    Device(String),
    #[error("window surface: {0}")]
    Surface(String),
    #[error("font: {0}")]
    Font(String),
}

/// Owns the graphics device, the glyph cache and the cursor animation.
pub struct Renderer {
    _private: (),
}

impl Renderer {
    /// Draws to a window.
    pub fn for_window(
        target: impl Into<wgpu::SurfaceTarget<'static>>,
        size: PixelSize,
        scale_factor: f64,
        style: RenderStyle,
        clock: Arc<dyn Clock>,
    ) -> Result<Self, RenderError> {
        todo!()
    }

    /// Draws to an image only. For tests.
    pub fn offscreen(
        size: PixelSize,
        scale_factor: f64,
        style: RenderStyle,
        clock: Arc<dyn Clock>,
    ) -> Result<Self, RenderError> {
        todo!()
    }

    pub fn set_style(&mut self, style: RenderStyle) {
        todo!()
    }

    pub fn resize(&mut self, size: PixelSize, scale_factor: f64) {
        todo!()
    }

    pub fn cell_metrics(&self) -> CellMetrics {
        todo!()
    }

    /// How many cells fit in the current size.
    pub fn grid_size(&self) -> GridSize {
        todo!()
    }

    /// Draws to the window. `overlay` runs after the grid, on the same surface.
    pub fn render(
        &mut self,
        frame: &Frame<'_>,
        overlay: Option<&mut dyn FnMut(Overlay<'_>)>,
    ) -> Result<FrameStatus, RenderError> {
        todo!()
    }

    /// Draws to an image of the current size, at the clock's time.
    pub fn render_to_image(&mut self, frame: &Frame<'_>) -> Result<Image, RenderError> {
        todo!()
    }
}
