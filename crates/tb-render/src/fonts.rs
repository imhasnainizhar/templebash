//! The bundled JetBrains Mono, the system fonts behind it, cell metrics and shaping.

use std::collections::HashMap;
use std::sync::Arc;

use cosmic_text::{
    Attrs, Buffer, CacheKey, CacheKeyFlags, Family, FontSystem, Shaping, Style, SwashCache,
    SwashImage, Weight, fontdb,
};

use tb_core::geom::CELL_ADVANCE;

use crate::{CellMetrics, RenderError};

const FAMILY: &str = "JetBrains Mono";

const FACES: [&[u8]; 4] = [
    include_bytes!("../assets/JetBrainsMono-Regular.ttf"),
    include_bytes!("../assets/JetBrainsMono-Bold.ttf"),
    include_bytes!("../assets/JetBrainsMono-Italic.ttf"),
    include_bytes!("../assets/JetBrainsMono-BoldItalic.ttf"),
];

// JetBrains Mono's metrics, in em. The width is `CELL_ADVANCE`, which Settings draws with too.
const ASCENT: f32 = 1.02;
const DESCENT: f32 = 0.3;

/// Cached clusters. Beyond this the cache starts over.
const SHAPED_LIMIT: usize = 20_000;

/// Sizes in physical pixels that follow from the font size and the scale factor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Metrics {
    pub cell: CellMetrics,
    pub font_px: f32,
    /// From the top of a cell.
    pub baseline: i32,
    /// Thickness of thin lines.
    pub line: u32,
    pub scale: f32,
}

impl Metrics {
    pub fn new(font_size: u16, scale: f64) -> Self {
        let scale = if scale.is_finite() {
            scale.clamp(0.25, 8.0) as f32
        } else {
            1.0
        };
        let px = f32::from(font_size.clamp(1, 200)) * scale;
        let width = (px * CELL_ADVANCE).round().max(1.0);
        let height = (px * (ASCENT + DESCENT)).round().max(1.0);
        Self {
            cell: CellMetrics {
                width: width as u32,
                height: height as u32,
            },
            font_px: px,
            baseline: ((height - px * (ASCENT + DESCENT)) / 2.0 + px * ASCENT).round() as i32,
            line: (px / 14.0).round().max(1.0) as u32,
            scale,
        }
    }

    /// `logical` pixels as physical ones, never less than one.
    pub fn px(&self, logical: f32) -> u32 {
        (logical * self.scale).round().max(1.0) as u32
    }
}

/// What one cell's text looks like.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Cluster {
    pub ch: char,
    pub combining: Option<Box<str>>,
    pub bold: bool,
    pub italic: bool,
    /// Cells it covers, 1 or 2.
    pub span: u32,
}

/// A glyph placed from the left of its cell and the baseline.
#[derive(Debug, Clone, Copy)]
pub struct Glyph {
    pub key: CacheKey,
    pub x: i32,
    pub y: i32,
}

pub struct Fonts {
    system: FontSystem,
    swash: SwashCache,
    shaped: HashMap<Cluster, Arc<[Glyph]>>,
}

impl Fonts {
    pub fn new() -> Result<Self, RenderError> {
        let mut system = FontSystem::new();
        let db = system.db_mut();
        // An installed copy must not stand in for the bundled one.
        let installed: Vec<_> = db
            .faces()
            .filter(|face| face.families.iter().any(|(name, _)| name == FAMILY))
            .map(|face| face.id)
            .collect();
        for id in installed {
            db.remove_face(id);
        }
        for data in FACES {
            db.load_font_data(data.to_vec());
        }
        // Every style must be a real face; nothing is synthesized.
        for weight in [Weight::NORMAL, Weight::BOLD] {
            for style in [Style::Normal, Style::Italic] {
                let found = db
                    .query(&fontdb::Query {
                        families: &[Family::Name(FAMILY)],
                        weight,
                        style,
                        ..Default::default()
                    })
                    .and_then(|id| db.face(id))
                    .is_some_and(|face| face.weight == weight && face.style == style);
                if !found {
                    return Err(RenderError::Font(format!(
                        "bundled {FAMILY} has no face of weight {} and style {style:?}",
                        weight.0
                    )));
                }
            }
        }
        Ok(Self {
            system,
            swash: SwashCache::new(),
            shaped: HashMap::new(),
        })
    }

    /// Forgets shaped text, for a new size.
    pub fn clear(&mut self) {
        self.shaped.clear();
    }

    pub fn shape(&mut self, cluster: &Cluster, metrics: &Metrics) -> Arc<[Glyph]> {
        if let Some(glyphs) = self.shaped.get(cluster) {
            return glyphs.clone();
        }
        let mut text = String::from(cluster.ch);
        text.push_str(cluster.combining.as_deref().unwrap_or_default());
        let room = (cluster.span * metrics.cell.width) as f32;
        let (mut glyphs, mut width) = self.layout(&text, cluster, metrics, metrics.font_px);
        // A fallback font can be wider than the cells: shrink it so that nothing is cut.
        if width > room * 1.1 {
            let size = metrics.font_px * room / width;
            (glyphs, width) = self.layout(&text, cluster, metrics, size);
        }
        let shift = ((room - width) / 2.0).floor() as i32;
        for glyph in &mut glyphs {
            glyph.x += shift;
        }
        let glyphs: Arc<[Glyph]> = glyphs.into();
        if self.shaped.len() >= SHAPED_LIMIT {
            self.shaped.clear();
        }
        self.shaped.insert(cluster.clone(), glyphs.clone());
        glyphs
    }

    fn layout(
        &mut self,
        text: &str,
        cluster: &Cluster,
        metrics: &Metrics,
        size: f32,
    ) -> (Vec<Glyph>, f32) {
        let attrs = Attrs::new()
            .family(Family::Name(FAMILY))
            .weight(if cluster.bold {
                Weight::BOLD
            } else {
                Weight::NORMAL
            })
            .style(if cluster.italic {
                Style::Italic
            } else {
                Style::Normal
            });
        let line = cosmic_text::Metrics::new(size.max(1.0), metrics.cell.height as f32);
        let mut buffer = Buffer::new(&mut self.system, line);
        buffer.set_text(text, &attrs, Shaping::Advanced, None);
        buffer.shape_until_scroll(&mut self.system, false);
        let mut glyphs = Vec::new();
        let mut width: f32 = 0.0;
        for run in buffer.layout_runs() {
            width = width.max(run.line_w);
            for glyph in run.glyphs {
                let physical = glyph.physical((0.0, 0.0), 1.0);
                let mut key = physical.cache_key;
                key.flags.remove(CacheKeyFlags::FAKE_ITALIC);
                glyphs.push(Glyph {
                    key,
                    x: physical.x,
                    y: physical.y,
                });
            }
        }
        (glyphs, width)
    }

    pub fn rasterize(&mut self, key: CacheKey) -> Option<SwashImage> {
        self.swash.get_image_uncached(&mut self.system, key)
    }
}
