//! The glyph atlas: pages of textures that fill row by row. A full page adds another, so no glyph
//! is ever dropped; too many pages are thrown away between frames.

use std::collections::HashMap;

use cosmic_text::CacheKey;

const PAGE: u32 = 1024;
/// Pages kept from one frame to the next.
const KEPT_PAGES: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Key {
    Glyph(CacheKey),
    /// A character drawn by the renderer, this many pixels wide.
    Cell {
        ch: char,
        width: u32,
    },
    Curl,
    Slanted {
        width: u32,
        stroke: Option<u32>,
    },
}

/// Where a picture sits in the atlas and where to draw it.
#[derive(Debug, Clone, Copy)]
pub struct Sprite {
    pub page: usize,
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    /// From the pen position to the left edge, and from the baseline up to the top edge.
    pub left: i32,
    pub top: i32,
    /// It has its own colours, as emoji do.
    pub color: bool,
}

/// Pixels to add: `rgba` holds `width * height * 4` bytes.
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub left: i32,
    pub top: i32,
    pub color: bool,
    pub rgba: Vec<u8>,
}

struct Page {
    texture: wgpu::Texture,
    bind: wgpu::BindGroup,
    size: u32,
    x: u32,
    y: u32,
    row: u32,
}

impl Page {
    /// A free place for `width` by `height`, with a pixel of space after it.
    fn place(&mut self, width: u32, height: u32) -> Option<(u32, u32)> {
        if self.x + width > self.size {
            self.x = 0;
            self.y += self.row;
            self.row = 0;
        }
        if self.x + width > self.size || self.y + height > self.size {
            return None;
        }
        let at = (self.x, self.y);
        self.x += width + 1;
        self.row = self.row.max(height + 1);
        Some(at)
    }
}

pub struct Atlas {
    pub layout: wgpu::BindGroupLayout,
    pages: Vec<Page>,
    sprites: HashMap<Key, Option<Sprite>>,
}

impl Atlas {
    pub fn new(device: &wgpu::Device) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("tb atlas page"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            }],
        });
        let mut atlas = Self {
            layout,
            pages: Vec::new(),
            sprites: HashMap::new(),
        };
        atlas.add_page(device, PAGE);
        atlas
    }

    /// Call before a frame: drops everything when the atlas has grown large.
    pub fn trim(&mut self) {
        if self.pages.len() > KEPT_PAGES {
            self.clear();
        }
    }

    /// Forgets every picture.
    pub fn clear(&mut self) {
        self.sprites.clear();
        self.pages.truncate(1);
        for page in &mut self.pages {
            (page.x, page.y, page.row) = (0, 0, 0);
        }
    }

    pub fn page(&self, page: usize) -> Option<&wgpu::BindGroup> {
        self.pages.get(page).map(|p| &p.bind)
    }

    /// The sprite for `key`, made with `draw` the first time. `None` for an empty picture.
    pub fn get(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        key: Key,
        draw: impl FnOnce() -> Option<Picture>,
    ) -> Option<Sprite> {
        if let Some(sprite) = self.sprites.get(&key) {
            return *sprite;
        }
        let sprite = draw().and_then(|picture| self.add(device, queue, &picture));
        self.sprites.insert(key, sprite);
        sprite
    }

    fn add(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        picture: &Picture,
    ) -> Option<Sprite> {
        let max = device.limits().max_texture_dimension_2d;
        let (width, height) = (picture.width.min(max), picture.height.min(max));
        if width == 0 || height == 0 {
            return None;
        }
        let place = self.pages.last_mut().and_then(|p| p.place(width, height));
        let (x, y) = match place {
            Some(at) => at,
            None => {
                self.add_page(device, PAGE.max(width).max(height).min(max));
                self.pages.last_mut()?.place(width, height)?
            }
        };
        let page = self.pages.len() - 1;
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.pages[page].texture,
                mip_level: 0,
                origin: wgpu::Origin3d { x, y, z: 0 },
                aspect: wgpu::TextureAspect::All,
            },
            &picture.rgba,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(picture.width * 4),
                rows_per_image: None,
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        Some(Sprite {
            page,
            x,
            y,
            width,
            height,
            left: picture.left,
            top: picture.top,
            color: picture.color,
        })
    }

    fn add_page(&mut self, device: &wgpu::Device, size: u32) {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("tb atlas page"),
            size: wgpu::Extent3d {
                width: size,
                height: size,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("tb atlas page"),
            layout: &self.layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&view),
            }],
        });
        self.pages.push(Page {
            texture,
            bind,
            size,
            x: 0,
            y: 0,
            row: 0,
        });
    }
}
