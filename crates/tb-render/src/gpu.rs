//! The graphics device, the two pipelines and reading a frame back.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use bytemuck::{Pod, Zeroable};
use tb_core::geom::PixelSize;

use crate::atlas::Atlas;
use crate::{RenderError, wgpu};

/// How a quad takes its colour.
pub const SOLID: u32 = 0;
/// The atlas gives coverage, the quad the colour.
pub const MASK: u32 = 1;
/// The atlas gives the colour.
pub const PICTURE: u32 = 2;

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct Quad {
    /// Left, top, width, height in pixels.
    pub rect: [f32; 4],
    /// The same in atlas texels.
    pub uv: [f32; 4],
    /// Straight, not premultiplied.
    pub color: [u8; 4],
    pub kind: u32,
}

struct Batch {
    /// Backgrounds replace what is under them; everything else blends over it.
    replace: bool,
    page: Option<usize>,
    start: u32,
    end: u32,
}

/// The quads of one frame, back to front.
#[derive(Default)]
pub struct Scene {
    quads: Vec<Quad>,
    batches: Vec<Batch>,
    /// Behind everything, straight colour.
    pub clear: [u8; 4],
}

impl Scene {
    pub fn push(&mut self, replace: bool, page: Option<usize>, quad: Quad) {
        let start = self.quads.len() as u32;
        self.quads.push(quad);
        if let Some(last) = self.batches.last_mut() {
            let same_page = last.page.is_none() || page.is_none() || last.page == page;
            if last.replace == replace && same_page {
                last.page = last.page.or(page);
                last.end = start + 1;
                return;
            }
        }
        self.batches.push(Batch {
            replace,
            page,
            start,
            end: start + 1,
        });
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Globals {
    screen: [f32; 2],
    /// The target stores sRGB itself, so colours go in linear.
    linear: u32,
    pad: u32,
}

const SHADER: &str = r"
struct Globals { screen: vec2f, linear: u32, pad: u32 }
@group(0) @binding(0) var<uniform> globals: Globals;
@group(0) @binding(1) var smooth_sampler: sampler;
@group(1) @binding(0) var atlas: texture_2d<f32>;

struct Out {
    @builtin(position) position: vec4f,
    @location(0) uv: vec2f,
    @location(1) color: vec4f,
    @location(2) @interpolate(flat) kind: u32,
}

@vertex
fn vertex(
    @builtin(vertex_index) index: u32,
    @location(0) rect: vec4f,
    @location(1) uv: vec4f,
    @location(2) color: vec4f,
    @location(3) kind: u32,
) -> Out {
    let corner = vec2f(f32(index & 1u), f32(index >> 1u));
    let at = (rect.xy + corner * rect.zw) / globals.screen;
    var out: Out;
    out.position = vec4f(at.x * 2.0 - 1.0, 1.0 - at.y * 2.0, 0.0, 1.0);
    out.uv = (uv.xy + corner * uv.zw) / vec2f(textureDimensions(atlas));
    out.color = color;
    out.kind = kind;
    return out;
}

fn to_linear(c: vec3f) -> vec3f {
    return select(pow((c + 0.055) / 1.055, vec3f(2.4)), c / 12.92, c <= vec3f(0.04045));
}

@fragment
fn fragment(in: Out) -> @location(0) vec4f {
    let texel = textureSampleLevel(atlas, smooth_sampler, in.uv, 0.0);
    var color = in.color;
    if in.kind == 1u {
        color.a *= texel.a;
    } else if in.kind == 2u {
        color = vec4f(texel.rgb, texel.a * color.a);
    }
    if globals.linear == 1u {
        color = vec4f(to_linear(color.rgb), color.a);
    }
    return vec4f(color.rgb * color.a, color.a);
}
";

pub struct Gpu {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub atlas: Atlas,
    pub format: wgpu::TextureFormat,
    replace: wgpu::RenderPipeline,
    blend: wgpu::RenderPipeline,
    globals: wgpu::Buffer,
    globals_bind: wgpu::BindGroup,
    quads: wgpu::Buffer,
    /// The first error the device reported on its own; without a handler wgpu would panic.
    failed: Arc<Mutex<Option<String>>>,
    /// The device is gone for good: a driver update, a GPU reset, an unplugged GPU.
    lost: Arc<AtomicBool>,
}

impl Gpu {
    /// An adapter and device that can draw to `surface`, or offscreen.
    pub fn request(
        instance: &wgpu::Instance,
        surface: Option<&wgpu::Surface<'_>>,
    ) -> Result<(wgpu::Adapter, wgpu::Device, wgpu::Queue), RenderError> {
        let adapter = [false, true]
            .into_iter()
            .find_map(|software| {
                pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
                    compatible_surface: surface,
                    force_fallback_adapter: software,
                    ..Default::default()
                }))
                .ok()
            })
            .ok_or(RenderError::NoAdapter)?;
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("tb-render"),
            required_limits: wgpu::Limits::downlevel_defaults().using_resolution(adapter.limits()),
            ..Default::default()
        }))
        .map_err(|e| RenderError::Device(e.to_string()))?;
        Ok((adapter, device, queue))
    }

    /// A device that draws to images only.
    pub fn offscreen() -> Result<Self, RenderError> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let (_, device, queue) = Self::request(&instance, None)?;
        let gpu = Self::new(device, queue, wgpu::TextureFormat::Rgba8Unorm);
        gpu.check()?;
        Ok(gpu)
    }

    pub fn new(device: wgpu::Device, queue: wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        let failed = Arc::new(Mutex::new(None));
        let slot = failed.clone();
        device.on_uncaptured_error(Arc::new(move |error: wgpu::Error| {
            let mut slot = slot.lock().unwrap_or_else(PoisonError::into_inner);
            slot.get_or_insert_with(|| error.to_string());
        }));
        let lost = Arc::new(AtomicBool::new(false));
        let flag = lost.clone();
        device.set_device_lost_callback(move |_, _| flag.store(true, Ordering::Relaxed));
        let atlas = Atlas::new(&device);
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("tb-render"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let globals_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("tb globals"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let globals = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("tb globals"),
            size: size_of::<Globals>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let globals_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("tb globals"),
            layout: &globals_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: globals.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("tb-render"),
            bind_group_layouts: &[Some(&globals_layout), Some(&atlas.layout)],
            immediate_size: 0,
        });
        let attributes = wgpu::vertex_attr_array![
            0 => Float32x4, 1 => Float32x4, 2 => Unorm8x4, 3 => Uint32
        ];
        let pipeline = |blend: Option<wgpu::BlendState>| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("tb-render"),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vertex"),
                    compilation_options: Default::default(),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: size_of::<Quad>() as u64,
                        step_mode: wgpu::VertexStepMode::Instance,
                        attributes: &attributes,
                    })],
                },
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleStrip,
                    ..Default::default()
                },
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("fragment"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let replace = pipeline(None);
        let blend = pipeline(Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING));
        let quads = quad_buffer(&device, 4096);
        Self {
            device,
            queue,
            atlas,
            format,
            replace,
            blend,
            globals,
            globals_bind,
            quads,
            failed,
            lost,
        }
    }

    /// Whether nothing can be drawn with this device any more.
    pub fn lost(&self) -> bool {
        self.lost.load(Ordering::Relaxed)
    }

    /// What the device reported since the last call.
    pub fn check(&self) -> Result<(), RenderError> {
        let mut slot = self.failed.lock().unwrap_or_else(PoisonError::into_inner);
        match slot.take() {
            Some(error) => Err(RenderError::Device(error)),
            None => Ok(()),
        }
    }

    pub fn draw(
        &mut self,
        scene: &Scene,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        size: PixelSize,
    ) {
        let linear = self.format.is_srgb();
        let globals = Globals {
            screen: [size.width as f32, size.height as f32],
            linear: u32::from(linear),
            pad: 0,
        };
        self.queue
            .write_buffer(&self.globals, 0, bytemuck::bytes_of(&globals));
        let bytes: &[u8] = bytemuck::cast_slice(&scene.quads);
        if bytes.len() as u64 > self.quads.size() {
            self.quads = quad_buffer(&self.device, scene.quads.len().next_power_of_two());
        }
        self.queue.write_buffer(&self.quads, 0, bytes);

        let [r, g, b, a] = scene.clear.map(|c| f64::from(c) / 255.0);
        let channel = |c: f64| {
            let c = if !linear {
                c
            } else if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            };
            c * a
        };
        let clear = wgpu::Color {
            r: channel(r),
            g: channel(g),
            b: channel(b),
            a,
        };
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("tb grid"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(clear),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        pass.set_bind_group(0, &self.globals_bind, &[]);
        pass.set_vertex_buffer(0, self.quads.slice(..));
        for batch in &scene.batches {
            let Some(page) = self.atlas.page(batch.page.unwrap_or(0)) else {
                continue;
            };
            pass.set_pipeline(if batch.replace {
                &self.replace
            } else {
                &self.blend
            });
            pass.set_bind_group(1, page, &[]);
            pass.draw(0..4, batch.start..batch.end);
        }
    }

    /// Draws `scene` into a texture and reads it back as straight RGBA.
    pub fn image(&mut self, scene: &Scene, size: PixelSize) -> Result<Vec<u8>, RenderError> {
        let max = self.device.limits().max_texture_dimension_2d;
        if size.width > max || size.height > max {
            return Err(RenderError::Device(format!(
                "an image of {}x{} is larger than the {max} pixel limit",
                size.width, size.height
            )));
        }
        let extent = wgpu::Extent3d {
            width: size.width,
            height: size.height,
            depth_or_array_layers: 1,
        };
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("tb image"),
            size: extent,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let row = (size.width * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("tb image"),
            size: u64::from(row) * u64::from(size.height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        self.draw(scene, &mut encoder, &view, size);
        encoder.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: None,
                },
            },
            extent,
        );
        self.queue.submit([encoder.finish()]);
        let slice = buffer.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        let failed = |e: &dyn std::fmt::Display| RenderError::Device(e.to_string());
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|e| failed(&e))?;
        self.check()?;
        let mapped = slice.get_mapped_range().map_err(|e| failed(&e))?;
        let bgra = matches!(
            self.format,
            wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb
        );
        let mut rgba = Vec::with_capacity(size.width as usize * size.height as usize * 4);
        for line in mapped.chunks(row as usize) {
            for pixel in line[..size.width as usize * 4].as_chunks::<4>().0 {
                let mut p = *pixel;
                if bgra {
                    p.swap(0, 2);
                }
                // The target holds premultiplied colour.
                let a = u32::from(p[3]);
                if a != 0 && a != 255 {
                    for c in &mut p[..3] {
                        *c = ((u32::from(*c) * 255 + a / 2) / a).min(255) as u8;
                    }
                }
                rgba.extend_from_slice(&p);
            }
        }
        Ok(rgba)
    }
}

fn quad_buffer(device: &wgpu::Device, quads: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("tb quads"),
        size: (quads * size_of::<Quad>()) as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}
