//! The window surface: creation, size, and recovery when it is lost or outdated.

use std::fmt;
use std::sync::Arc;

use tb_core::geom::PixelSize;
use wgpu::rwh;

use crate::gpu::Gpu;
use crate::{RenderError, wgpu};

/// The window, shared so that a lost surface can be made again.
#[derive(Clone)]
enum Source {
    Full(Arc<Box<dyn wgpu::DisplayAndWindowHandle>>),
    Window(Arc<Box<dyn wgpu::WindowHandle>>),
}

impl Source {
    fn surface(&self, instance: &wgpu::Instance) -> Result<wgpu::Surface<'static>, RenderError> {
        let target = match self {
            Self::Full(handle) => wgpu::SurfaceTarget::from(Shared(handle.clone())),
            Self::Window(handle) => {
                wgpu::SurfaceTarget::from_window_without_display(handle.clone())
            }
        };
        instance
            .create_surface(target)
            .map_err(|e| RenderError::Surface(e.to_string()))
    }
}

#[derive(Clone)]
struct Shared(Arc<Box<dyn wgpu::DisplayAndWindowHandle>>);

impl fmt::Debug for Shared {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("window")
    }
}

impl rwh::HasWindowHandle for Shared {
    fn window_handle(&self) -> Result<rwh::WindowHandle<'_>, rwh::HandleError> {
        self.0.window_handle()
    }
}

impl rwh::HasDisplayHandle for Shared {
    fn display_handle(&self) -> Result<rwh::DisplayHandle<'_>, rwh::HandleError> {
        self.0.display_handle()
    }
}

/// What came of asking for the next picture of the window.
pub enum Next {
    Draw(wgpu::SurfaceTexture),
    /// Nothing to draw now; try again after a while.
    Skip,
    /// The window is covered or minimised. Only the system knows when that ends.
    Hidden,
}

pub struct Window {
    instance: wgpu::Instance,
    source: Source,
    /// `None` only between a lost device and its successor.
    surface: Option<wgpu::Surface<'static>>,
    config: wgpu::SurfaceConfiguration,
    /// The last acquired picture asked for a new configuration.
    stale: bool,
}

impl Window {
    pub fn new(
        target: wgpu::SurfaceTarget<'static>,
        size: PixelSize,
    ) -> Result<(Self, Gpu), RenderError> {
        let source = match target {
            wgpu::SurfaceTarget::DisplayAndWindow(handle) => Source::Full(Arc::new(handle)),
            wgpu::SurfaceTarget::Window(handle) => Source::Window(Arc::new(handle)),
            _ => return Err(RenderError::Surface("unsupported target".into())),
        };
        Self::open(source, size)
    }

    /// Replaces everything that belongs to a lost device and returns the new one. On an error the
    /// window has no surface and this can be called again.
    pub fn reopen(&mut self, size: PixelSize) -> Result<Gpu, RenderError> {
        // A window takes one surface at a time.
        self.surface = None;
        let (window, gpu) = Self::open(self.source.clone(), size)?;
        *self = window;
        Ok(gpu)
    }

    fn open(source: Source, size: PixelSize) -> Result<(Self, Gpu), RenderError> {
        let mut descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
        // The plain DirectX swapchain cannot be see-through.
        descriptor.backend_options.dx12.presentation_system =
            wgpu::Dx12SwapchainKind::DxgiFromVisual;
        if let Source::Full(handle) = &source {
            descriptor.display = Some(Box::new(Shared(handle.clone())));
        }
        let instance = wgpu::Instance::new(descriptor);
        let surface = source.surface(&instance)?;
        let (adapter, device, queue) = Gpu::request(&instance, Some(&surface))?;

        let caps = surface.get_capabilities(&adapter);
        let mut config = surface
            .get_default_config(&adapter, 1, 1)
            .ok_or_else(|| RenderError::Surface("the adapter cannot draw to it".into()))?;
        use wgpu::TextureFormat::{Bgra8Unorm, Bgra8UnormSrgb, Rgba8Unorm, Rgba8UnormSrgb};
        // Colours are blended as they are written, so a plain format comes first.
        config.format = [Bgra8Unorm, Rgba8Unorm, Bgra8UnormSrgb, Rgba8UnormSrgb]
            .into_iter()
            .find(|f| caps.formats.contains(f))
            .unwrap_or(config.format);
        use wgpu::CompositeAlphaMode::{Opaque, PostMultiplied, PreMultiplied};
        // Metal calls premultiplied "post multiplied".
        config.alpha_mode = [
            Some(PreMultiplied),
            cfg!(target_os = "macos").then_some(PostMultiplied),
            Some(Opaque),
        ]
        .into_iter()
        .flatten()
        .find(|mode| caps.alpha_modes.contains(mode))
        .unwrap_or(config.alpha_mode);
        config.present_mode = wgpu::PresentMode::AutoVsync;

        let gpu = Gpu::new(device, queue, config.format);
        let mut window = Self {
            instance,
            source,
            surface: Some(surface),
            config,
            stale: false,
        };
        window.resize(&gpu, size);
        gpu.check()?;
        Ok((window, gpu))
    }

    /// Whether what is drawn see-through shows the desktop.
    pub fn transparent(&self) -> bool {
        use wgpu::CompositeAlphaMode::{PostMultiplied, PreMultiplied};
        matches!(self.config.alpha_mode, PreMultiplied | PostMultiplied)
    }

    /// A zero size is kept for later: a surface cannot be that small.
    pub fn resize(&mut self, gpu: &Gpu, size: PixelSize) {
        let max = gpu.device.limits().max_texture_dimension_2d;
        if size.width == 0 || size.height == 0 {
            return;
        }
        (self.config.width, self.config.height) = (size.width.min(max), size.height.min(max));
        if let Some(surface) = &self.surface {
            surface.configure(&gpu.device, &self.config);
        }
    }

    pub fn size(&self) -> PixelSize {
        PixelSize {
            width: self.config.width,
            height: self.config.height,
        }
    }

    /// The next picture. An outdated or lost surface is set up again and asked once more.
    pub fn acquire(&mut self, gpu: &Gpu) -> Result<Next, RenderError> {
        let Some(surface) = &mut self.surface else {
            return Ok(Next::Skip);
        };
        if std::mem::take(&mut self.stale) {
            surface.configure(&gpu.device, &self.config);
        }
        for _ in 0..2 {
            use wgpu::CurrentSurfaceTexture as Current;
            match surface.get_current_texture() {
                Current::Success(texture) => return Ok(Next::Draw(texture)),
                Current::Suboptimal(texture) => {
                    self.stale = true;
                    return Ok(Next::Draw(texture));
                }
                Current::Timeout => return Ok(Next::Skip),
                Current::Occluded => return Ok(Next::Hidden),
                Current::Outdated => surface.configure(&gpu.device, &self.config),
                Current::Lost => {
                    *surface = self.source.surface(&self.instance)?;
                    surface.configure(&gpu.device, &self.config);
                }
                Current::Validation => {
                    gpu.check()?;
                    return Err(RenderError::Surface("validation failed".into()));
                }
            }
        }
        Ok(Next::Skip)
    }
}
