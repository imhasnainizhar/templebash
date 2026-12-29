//! Turns a frame into quads: colours, text, decorations, selection and cursors.

use std::time::Duration;

use cosmic_text::SwashContent;
use tb_core::color::Rgb;
use tb_core::geom::CellPos;
use tb_core::grid::{Attrs, Cell, CellColor, CellWidth, GridSnapshot, Selection, Underline};
use tb_core::theme::{CursorShape, ThemeColors};

use crate::atlas::{Key, Picture, Sprite};
use crate::cursor::{Animator, Motion, Pose, Target};
use crate::fonts::{Cluster, Fonts, Metrics};
use crate::gpu::{Gpu, MASK, PICTURE, Quad, SOLID, Scene};
use crate::shapes::{self, Mask};
use crate::{Frame, Layer, RenderStyle};

/// The backdrop is unknown, so text must stay readable over the worst one. As in the preview.
const READABLE: f64 = 4.6;
/// The most combining marks drawn on one character. Real scripts stack only a few.
const MARKS: usize = 32;

/// How opaque the window background is, 0 to 1 (BH-term-15).
pub fn background_alpha(style: &RenderStyle) -> f32 {
    let wanted = 1.0 - f32::from(style.window.transparency.min(100)) / 100.0;
    if style.window.keep_text_readable && wanted < 1.0 {
        wanted.max(readable_floor(&style.theme.colors))
    } else {
        wanted
    }
}

/// The most transparency, in percent, that "keep text readable" lets a theme with these colours
/// have.
pub fn transparency_limit(colors: &ThemeColors) -> u8 {
    ((1.0 - readable_floor(colors)) * 100.0).round() as u8
}

/// The least opacity at which every text colour keeps its contrast.
fn readable_floor(colors: &ThemeColors) -> f32 {
    // A light theme reads worst over black, a dark one over white.
    let backdrop = if colors.background.luminance() > 0.2 {
        Rgb::hex(0)
    } else {
        Rgb::hex(0xff_ffff)
    };
    let few = [colors.text, colors.dim, colors.accent];
    let surfaces = [
        (colors.background, &colors.ansi[1..7]),
        (colors.surface, &colors.ansi[0..0]),
    ];
    let readable = |alpha: f32| {
        surfaces.iter().all(|&(surface, more)| {
            let behind = mix(backdrop, surface, alpha);
            few.iter()
                .chain(more)
                .all(|text| text.contrast_ratio(behind) >= READABLE)
        })
    };
    let lowest_bad = (0..=100u8).rev().find(|&i| !readable(f32::from(i) / 100.0));
    lowest_bad.map_or(0.0, |i| (f32::from(i) + 1.0).min(100.0) / 100.0)
}

/// `from` with `amount` of `to`.
fn mix(from: Rgb, to: Rgb, amount: f32) -> Rgb {
    let channel = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * amount).round();
    Rgb {
        r: channel(from.r, to.r) as u8,
        g: channel(from.g, to.g) as u8,
        b: channel(from.b, to.b) as u8,
    }
}

fn rgba(color: Rgb, alpha: f32) -> [u8; 4] {
    let alpha = (alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
    [color.r, color.g, color.b, alpha]
}

/// The 256 colour palette; the first 16 are the theme's.
fn indexed(colors: &ThemeColors, index: u8) -> Rgb {
    match index {
        0..=15 => colors.ansi[usize::from(index)],
        16..=231 => {
            let i = index - 16;
            let level = |v: u8| if v == 0 { 0 } else { 55 + v * 40 };
            Rgb {
                r: level(i / 36),
                g: level(i / 6 % 6),
                b: level(i % 6),
            }
        }
        _ => {
            let v = 8 + (index - 232) * 10;
            Rgb { r: v, g: v, b: v }
        }
    }
}

fn selected(selection: &Selection, col: u16, row: u16) -> bool {
    let Selection { start, end, block } = *selection;
    if block {
        (start.row..=end.row).contains(&row)
            && (start.col.min(end.col)..=start.col.max(end.col)).contains(&col)
    } else {
        (start.row, start.col) <= (row, col) && (row, col) <= (end.row, end.col)
    }
}

/// The final colours of a cell.
struct Ink {
    fg: Rgb,
    bg: Rgb,
    bg_alpha: f32,
}

pub struct Painter<'a> {
    pub gpu: &'a mut Gpu,
    pub fonts: &'a mut Fonts,
    pub cursors: &'a mut Animator,
    pub style: &'a RenderStyle,
    pub metrics: Metrics,
    /// Opacity of the window background.
    pub alpha: f32,
    pub now: Duration,
    pub scene: Scene,
    /// The soonest change of any cursor.
    pub next: Option<Duration>,
}

/// The layer being painted and where it starts, in pixels.
#[derive(Clone, Copy)]
struct Place<'g> {
    grid: &'g GridSnapshot,
    x: i32,
    y: i32,
    cols: u16,
    rows: u16,
}

impl Painter<'_> {
    pub fn frame(&mut self, frame: &Frame<'_>) {
        self.scene.clear = rgba(self.style.theme.colors.background, self.alpha);
        self.gpu.atlas.trim();
        self.cursors.begin();
        for (number, layer) in frame.layers.iter().enumerate() {
            let size = layer.grid.size();
            let place = Place {
                grid: layer.grid,
                x: i32::from(layer.origin.col) * self.metrics.cell.width as i32,
                y: i32::from(layer.origin.row) * self.metrics.cell.height as i32,
                cols: size
                    .cols
                    .min(frame.size.cols.saturating_sub(layer.origin.col)),
                rows: size
                    .rows
                    .min(frame.size.rows.saturating_sub(layer.origin.row)),
            };
            self.backgrounds(place);
            for row in 0..place.rows {
                for col in 0..place.cols {
                    self.cell(place, col, row);
                }
            }
            self.cursor(place, layer, number);
        }
        self.cursors.end();
    }

    fn ink(&self, grid: &GridSnapshot, col: u16, row: u16) -> Ink {
        let colors = &self.style.theme.colors;
        let size = grid.size();
        let at = |col: u16| grid.cell(CellPos::new(col, row));
        let Some(cell) = at(col) else {
            return Ink {
                fg: colors.text,
                bg: colors.background,
                bg_alpha: self.alpha,
            };
        };
        let resolve = |color: CellColor, default: Rgb| match color {
            CellColor::Default => default,
            CellColor::Indexed(i) => indexed(colors, i),
            CellColor::Rgb(rgb) => rgb,
            CellColor::Role(role) => colors.role(role),
            CellColor::Surface => colors.surface,
            CellColor::SurfaceHigh => colors.surface_high,
        };
        let mut fg = resolve(cell.fg, colors.text);
        let mut bg = resolve(cell.bg, colors.background);
        // Only the background and the soft surface are see-through.
        let mut bg_alpha = match cell.bg {
            CellColor::Default | CellColor::Surface => self.alpha,
            _ => 1.0,
        };
        // Either half of a wide character selects both.
        let other = match cell.width {
            CellWidth::Wide => col.checked_add(1).filter(|&c| c < size.cols),
            CellWidth::Spacer => col.checked_sub(1),
            _ => None,
        };
        let is_selected = grid
            .selection
            .is_some_and(|s| selected(&s, col, row) || other.is_some_and(|c| selected(&s, c, row)));
        if is_selected {
            (bg, bg_alpha) = (colors.selection, 1.0);
        } else if cell.attrs.contains(Attrs::INVERSE) {
            (fg, bg, bg_alpha) = (bg, fg, 1.0);
        }
        if cell.attrs.contains(Attrs::DIM) {
            fg = mix(fg, bg, 0.4);
        }
        Ink { fg, bg, bg_alpha }
    }

    /// One quad per run of equal background in each row.
    fn backgrounds(&mut self, place: Place<'_>) {
        let cell = self.metrics.cell;
        for row in 0..place.rows {
            let mut run: Option<(u16, [u8; 4])> = None;
            for col in 0..=place.cols {
                let color = (col < place.cols).then(|| {
                    let ink = self.ink(place.grid, col, row);
                    rgba(ink.bg, ink.bg_alpha)
                });
                if run.map(|r| r.1) == color {
                    continue;
                }
                if let Some((from, color)) = run {
                    let x = place.x + i32::from(from) * cell.width as i32;
                    let y = place.y + i32::from(row) * cell.height as i32;
                    let width = u32::from(col - from) * cell.width;
                    self.scene
                        .push(true, None, solid(x, y, width, cell.height, color));
                }
                run = color.map(|c| (col, c));
            }
        }
    }

    fn cell(&mut self, place: Place<'_>, col: u16, row: u16) {
        let Some(cell) = place.grid.cell(CellPos::new(col, row)) else {
            return;
        };
        if matches!(cell.width, CellWidth::Spacer | CellWidth::LeadingSpacer)
            || cell.attrs.contains(Attrs::HIDDEN)
        {
            return;
        }
        let ink = self.ink(place.grid, col, row);
        let span = if cell.width == CellWidth::Wide { 2 } else { 1 };
        let x = place.x + i32::from(col) * self.metrics.cell.width as i32;
        let y = place.y + i32::from(row) * self.metrics.cell.height as i32;
        // A thin outline in the background colour grows with transparency.
        let thin = 1.0 - self.alpha;
        if thin >= 0.03 && ink.bg_alpha < 1.0 {
            let d = self.metrics.px(1.0) as i32;
            for (dx, dy) in [(d, 0), (-d, 0), (0, d), (0, -d)] {
                self.text(cell, x + dx, y + dy, span, rgba(ink.bg, thin), true);
            }
        }
        self.text(cell, x, y, span, rgba(ink.fg, 1.0), false);
        self.decorations(cell, x, y, span, ink.fg);
    }

    /// The character of `cell` with its left top at `x`, `y`.
    fn text(&mut self, cell: &Cell, x: i32, y: i32, span: u32, color: [u8; 4], outline: bool) {
        if cell.ch == ' ' && cell.combining.is_none() {
            return;
        }
        let metrics = self.metrics;
        if shapes::is_drawn(cell.ch) && cell.combining.is_none() {
            let (width, height) = (metrics.cell.width * span, metrics.cell.height);
            let sprite = self.shape(Key::Cell { ch: cell.ch, width }, || {
                shapes::cell(cell.ch, width, height, metrics.line)
            });
            if let Some(s) = sprite {
                self.sprite(s, x, y, color);
            }
            return;
        }
        // A program can print millions of marks on one character: cut them off before they are
        // copied, shaped and cached.
        let combining = cell.combining.as_deref().map(|marks| {
            let end = marks
                .char_indices()
                .nth(MARKS)
                .map_or(marks.len(), |(at, _)| at);
            marks[..end].into()
        });
        let cluster = Cluster {
            ch: cell.ch,
            combining,
            bold: cell.attrs.contains(Attrs::BOLD),
            italic: cell.attrs.contains(Attrs::ITALIC),
            span,
        };
        for glyph in self.fonts.shape(&cluster, &metrics).iter() {
            let Gpu {
                atlas,
                device,
                queue,
                ..
            } = &mut *self.gpu;
            let fonts = &mut *self.fonts;
            let sprite = atlas.get(device, queue, Key::Glyph(glyph.key), || {
                let image = fonts.rasterize(glyph.key)?;
                let color = image.content == SwashContent::Color;
                let rgba = if color {
                    image.data
                } else {
                    white(&image.data)
                };
                Some(Picture {
                    width: image.placement.width,
                    height: image.placement.height,
                    left: image.placement.left,
                    top: image.placement.top,
                    color,
                    rgba,
                })
            });
            if let Some(s) = sprite {
                // A coloured glyph has no shape of its own to outline.
                if !(outline && s.color) {
                    let gx = x + glyph.x + s.left;
                    let gy = y + metrics.baseline + glyph.y - s.top;
                    self.sprite(s, gx, gy, color);
                }
            }
        }
    }

    fn shape(&mut self, key: Key, draw: impl FnOnce() -> Mask) -> Option<Sprite> {
        let Gpu {
            atlas,
            device,
            queue,
            ..
        } = &mut *self.gpu;
        atlas.get(device, queue, key, || {
            let mask = draw();
            Some(Picture {
                width: mask.width,
                height: mask.height,
                left: 0,
                top: 0,
                color: false,
                rgba: white(&mask.data),
            })
        })
    }

    fn sprite(&mut self, s: Sprite, x: i32, y: i32, color: [u8; 4]) {
        let quad = Quad {
            rect: [x as f32, y as f32, s.width as f32, s.height as f32],
            uv: [s.x as f32, s.y as f32, s.width as f32, s.height as f32],
            color,
            kind: if s.color { PICTURE } else { MASK },
        };
        self.scene.push(false, Some(s.page), quad);
    }

    fn fill(&mut self, x: i32, y: i32, width: u32, height: u32, color: [u8; 4]) {
        self.scene
            .push(false, None, solid(x, y, width, height, color));
    }

    fn decorations(&mut self, cell: &Cell, x: i32, y: i32, span: u32, fg: Rgb) {
        let m = self.metrics;
        let (width, t) = (m.cell.width * span, m.line as i32);
        if cell.attrs.contains(Attrs::STRIKEOUT) {
            let middle = y + m.baseline - (m.font_px * 0.3).round() as i32;
            self.fill(x, middle, width, m.line, rgba(fg, 1.0));
        }
        if cell.underline == Underline::None {
            return;
        }
        let colors = &self.style.theme.colors;
        let color = match cell.underline_color {
            None | Some(CellColor::Default) => fg,
            Some(CellColor::Indexed(i)) => indexed(colors, i),
            Some(CellColor::Rgb(rgb)) => rgb,
            Some(CellColor::Role(role)) => colors.role(role),
            Some(CellColor::Surface) => colors.surface,
            Some(CellColor::SurfaceHigh) => colors.surface_high,
        };
        let color = rgba(color, 1.0);
        let bottom = y + m.cell.height as i32;
        let line = y + (m.baseline + 2 * t).min(m.cell.height as i32 - t);
        match cell.underline {
            Underline::None => {}
            Underline::Single => self.fill(x, line, width, m.line, color),
            Underline::Double => {
                let second = line.min(bottom - t);
                self.fill(x, second - 2 * t, width, m.line, color);
                self.fill(x, second, width, m.line, color);
            }
            Underline::Curly => {
                let sprite = self.shape(Key::Curl, || shapes::curl(m.cell.width, m.line));
                if let Some(s) = sprite {
                    for i in 0..span {
                        let left = x + (i * m.cell.width) as i32;
                        self.sprite(s, left, bottom - s.height as i32, color);
                    }
                }
            }
            Underline::Dotted | Underline::Dashed => {
                let (on, off) = if cell.underline == Underline::Dotted {
                    (t, t)
                } else {
                    (3 * t, 2 * t)
                };
                // Counted from the window's left edge, so that the pattern runs across cells.
                let mut at = x - x.rem_euclid(on + off);
                while at < x + width as i32 {
                    let (from, to) = (at.max(x), (at + on).min(x + width as i32));
                    if to > from {
                        self.fill(from, line, (to - from) as u32, m.line, color);
                    }
                    at += on + off;
                }
            }
        }
    }

    fn cursor(&mut self, place: Place<'_>, layer: &Layer<'_>, number: usize) {
        let cursor = place.grid.cursor;
        let pos = cursor.pos;
        if !cursor.visible || pos.col >= place.cols || pos.row >= place.rows {
            return;
        }
        let Some(cell) = place.grid.cell(pos) else {
            return;
        };
        let settings = self.style.cursor;
        let still = self.style.reduced_motion && settings.respect_reduced_motion;
        let motion = layer.focused.then(|| Motion {
            blink: !still && cursor.blink.unwrap_or(settings.style.blink),
            glide: !still && settings.style.glide,
            trail: !still && settings.style.trail,
            speed: settings.speed,
        });
        let id = (layer.view, if layer.view.is_some() { 0 } else { number });
        let target = Target {
            pos,
            grid: place.grid.size(),
            scroll: place.grid.scroll_offset,
        };
        let pose = self.cursors.pose(id, target, motion, self.now);
        if let Some(next) = pose.next {
            self.next = Some(self.next.map_or(next, |n| n.min(next)));
        }
        let shape = cursor.shape.unwrap_or(settings.style.shape);
        let span = if cell.width == CellWidth::Wide { 2 } else { 1 };
        self.trails(place, &pose, shape, span);
        self.cursor_body(place, &pose, shape, span, cell, layer.focused);
    }

    fn trails(&mut self, place: Place<'_>, pose: &Pose, shape: CursorShape, span: u32) {
        let m = self.metrics;
        for trail in &pose.trails {
            let x = place.x + i32::from(trail.from) * m.cell.width as i32;
            let y = place.y + i32::from(trail.row) * m.cell.height as i32;
            let width = (u32::from(trail.to - trail.from) + span) * m.cell.width;
            let color = rgba(self.style.theme.colors.cursor, trail.opacity);
            match shape {
                CursorShape::Underline => {
                    let height = m.px(3.0);
                    let top = y + m.cell.height as i32 - (height + m.px(1.0)) as i32;
                    self.fill(x, top, width, height, color);
                }
                CursorShape::Slanted => self.slanted(x, y, width, None, color),
                CursorShape::Block | CursorShape::Bar => {
                    self.fill(x, y, width, m.cell.height, color);
                }
            }
        }
    }

    fn slanted(&mut self, x: i32, y: i32, width: u32, stroke: Option<u32>, color: [u8; 4]) {
        let height = self.metrics.cell.height;
        let sprite = self.shape(Key::Slanted { width, stroke }, || {
            shapes::slanted(width, height, stroke)
        });
        if let Some(s) = sprite {
            self.sprite(s, x - (shapes::lean(height) / 2) as i32, y, color);
        }
    }

    fn cursor_body(
        &mut self,
        place: Place<'_>,
        pose: &Pose,
        shape: CursorShape,
        span: u32,
        cell: &Cell,
        focused: bool,
    ) {
        let m = self.metrics;
        let x = place.x + (pose.at.0 * m.cell.width as f32).round() as i32;
        let y = place.y + (pose.at.1 * m.cell.height as f32).round() as i32;
        let (width, height) = (m.cell.width * span, m.cell.height);
        let colors = &self.style.theme.colors;
        let (cursor, behind) = (colors.cursor, colors.background);
        let opacity = if focused { pose.opacity } else { 1.0 };
        match shape {
            CursorShape::Block | CursorShape::Slanted if !focused => {
                let stroke = m.px(1.5);
                let color = rgba(cursor, 1.0);
                if shape == CursorShape::Slanted {
                    self.slanted(x, y, width, Some(stroke), color);
                } else {
                    let (w, h, s) = (width as i32, height as i32, stroke as i32);
                    self.fill(x, y, width, stroke, color);
                    self.fill(x, y + h - s, width, stroke, color);
                    self.fill(x, y, stroke, height, color);
                    self.fill(x + w - s, y, stroke, height, color);
                }
            }
            CursorShape::Block | CursorShape::Slanted => {
                let color = rgba(cursor, opacity);
                if shape == CursorShape::Slanted {
                    self.slanted(x, y, width, None, color);
                } else {
                    self.fill(x, y, width, height, color);
                }
                // The character under it, in the background colour.
                if !cell.attrs.contains(Attrs::HIDDEN) {
                    self.text(cell, x, y, span, rgba(behind, opacity), false);
                }
            }
            CursorShape::Bar => {
                let alpha = if focused { opacity } else { 0.5 };
                self.fill(x, y, m.px(2.0), height, rgba(cursor, alpha));
            }
            CursorShape::Underline => {
                let alpha = if focused { opacity } else { 0.5 };
                let thick = m.px(3.0);
                let top = y + height as i32 - (thick + m.px(1.0)) as i32;
                self.fill(x, top, width, thick, rgba(cursor, alpha));
            }
        }
    }
}

fn solid(x: i32, y: i32, width: u32, height: u32, color: [u8; 4]) -> Quad {
    Quad {
        rect: [x as f32, y as f32, width as f32, height as f32],
        uv: [0.0; 4],
        color,
        kind: SOLID,
    }
}

/// Coverage as white pixels with that alpha.
fn white(coverage: &[u8]) -> Vec<u8> {
    coverage.iter().flat_map(|&a| [255, 255, 255, a]).collect()
}
