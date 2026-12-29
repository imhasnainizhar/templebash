//! Pixels to characters. A cell is twice as tall as wide, so it is sampled 2 across and 4 down,
//! which are the dots of a braille character.

use image::RgbaImage;
use tb_core::art::{ArtBackground, ArtSize, ArtTheme, Technique, TextArt};
use tb_core::id::ArtId;

use crate::{ImageError, MAX_ROWS, MAX_WIDTH, MIN_WIDTH, Options, Paint, Style};

const SYMBOLS: [char; 10] = [' ', '.', ':', '-', '=', '+', '*', '#', '%', '@'];
const BLOCKS: [char; 5] = [' ', '░', '▒', '▓', '█'];
/// The smaller versions of a piece: the widths of the library's large and small pieces.
const SMALLER: [(&str, u16); 2] = [("large", 72), ("small", 34)];
/// Ordered dithering, so that a grey shows as fewer braille dots.
const BAYER: [[u8; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];
/// The bit of each braille dot, by row and column.
const DOTS: [[u32; 2]; 4] = [[0x01, 0x08], [0x02, 0x10], [0x04, 0x20], [0x40, 0x80]];

/// Makes the background clear: what is clear already, or close to the colour of the four corners,
/// and joined to the edge.
fn clear_backdrop(picture: &mut RgbaImage) {
    let (w, h) = (picture.width() as usize, picture.height() as usize);
    let pixels = picture.as_mut();
    let distance = |p: &[u8], rgb: [f32; 3]| {
        (0..3)
            .map(|k| (f32::from(p[k]) - rgb[k]).powi(2))
            .sum::<f32>()
            .sqrt()
    };
    let corners = [0, w - 1, (h - 1) * w, h * w - 1].map(|i| &pixels[i * 4..i * 4 + 4]);
    let mean: [f32; 3] =
        std::array::from_fn(|k| corners.iter().map(|c| f32::from(c[k])).sum::<f32>() / 4.0);
    let plain = corners
        .iter()
        .all(|c| c[3] > 200 && distance(c, mean) < 36.0);

    let like = |i: usize| {
        let p = &pixels[i * 4..i * 4 + 4];
        p[3] < 16 || (plain && distance(p, mean) < 44.0)
    };
    let mut seen = vec![false; w * h];
    let mut stack = Vec::new();
    let mut found = 0;
    let mut push = |i: usize, stack: &mut Vec<usize>| {
        if !seen[i] && like(i) {
            seen[i] = true;
            stack.push(i);
        }
    };
    for x in 0..w {
        push(x, &mut stack);
        push((h - 1) * w + x, &mut stack);
    }
    for y in 0..h {
        push(y * w, &mut stack);
        push(y * w + w - 1, &mut stack);
    }
    while let Some(i) = stack.pop() {
        found += 1;
        let (x, y) = (i % w, i / w);
        if x > 0 {
            push(i - 1, &mut stack);
        }
        if x + 1 < w {
            push(i + 1, &mut stack);
        }
        if y > 0 {
            push(i - w, &mut stack);
        }
        if y + 1 < h {
            push(i + w, &mut stack);
        }
    }
    // All of one colour: there is no background to tell apart.
    if found * 200 > w * h * 199 {
        return;
    }
    for (i, _) in seen.iter().enumerate().filter(|(_, s)| **s) {
        pixels[i * 4 + 3] = 0;
    }
}

/// Without its empty margins. `None` when nothing is left.
fn crop(picture: &RgbaImage) -> Option<RgbaImage> {
    let (mut left, mut top, mut right, mut bottom) = (u32::MAX, u32::MAX, 0, 0);
    for (x, y, pixel) in picture.enumerate_pixels() {
        if pixel.0[3] > 16 {
            (left, top) = (left.min(x), top.min(y));
            (right, bottom) = (right.max(x + 1), bottom.max(y + 1));
        }
    }
    (left < right).then(|| {
        image::imageops::crop_imm(picture, left, top, right - left, bottom - top).to_image()
    })
}

fn luminance(rgb: [f32; 3]) -> f32 {
    (0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2]) / 255.0
}

/// How brightness becomes density.
struct Tones {
    dense_is_dark: bool,
    low: f32,
    high: f32,
    /// The faintest a part of a cut out shape gets, so that the shape stays whole.
    floor: f32,
    contrast: f32,
}

impl Tones {
    fn of(picture: &RgbaImage, options: &Options) -> Self {
        let dense_is_dark = options.light_background != options.invert;
        let mut histogram = [0u32; 256];
        let mut clear = 0u32;
        for pixel in picture.pixels() {
            let [r, g, b, a] = pixel.0.map(f32::from);
            if a <= 16.0 {
                clear += 1;
            } else if a > 128.0 {
                let y = luminance([r, g, b]);
                let y = if dense_is_dark { 1.0 - y } else { y };
                histogram[(y * 255.0).round().clamp(0.0, 255.0) as usize] += 1;
            }
        }
        let total: u32 = histogram.iter().sum();
        let percentile = |of: u32| {
            let mut counted = 0;
            let at = histogram.iter().position(|n| {
                counted += n;
                counted * 100 >= total * of && counted > 0
            });
            at.unwrap_or(255) as f32 / 255.0
        };
        let shape = clear * 50 > picture.width() * picture.height();
        Self {
            dense_is_dark,
            low: percentile(2),
            high: percentile(98),
            floor: if shape { 0.3 } else { 0.0 },
            contrast: f32::from(options.contrast.clamp(10, 400)) / 100.0,
        }
    }

    /// 0 for blank to 1 for the densest.
    fn ink(&self, sample: &Sample) -> f32 {
        let y = luminance(sample.rgb);
        let y = if self.dense_is_dark { 1.0 - y } else { y };
        let span = self.high - self.low;
        // One flat colour is all of one density.
        let tone = if span < 0.05 {
            1.0
        } else {
            (y - self.low) / span
        };
        let tone = ((tone - 0.5) * self.contrast + 0.5).clamp(0.0, 1.0);
        sample.alpha * (self.floor + (1.0 - self.floor) * tone)
    }
}

/// The mean of a rectangle of pixels. Colours count by how opaque they are.
struct Sample {
    alpha: f32,
    rgb: [f32; 3],
}

fn sample(picture: &RgbaImage, at: (u32, u32), of: (u32, u32)) -> Sample {
    let range = |i: u32, n: u32, length: u32| {
        let start = (u64::from(i) * u64::from(length) / u64::from(n)) as u32;
        let end = (u64::from(i + 1) * u64::from(length) / u64::from(n)) as u32;
        start.min(length - 1)..end.max(start + 1).min(length)
    };
    let (mut alpha, mut rgb, mut count) = (0.0, [0.0f32; 3], 0u32);
    for y in range(at.1, of.1, picture.height()) {
        for x in range(at.0, of.0, picture.width()) {
            let [r, g, b, a] = picture.get_pixel(x, y).0.map(f32::from);
            let a = a / 255.0;
            alpha += a;
            rgb = [rgb[0] + r * a, rgb[1] + g * a, rgb[2] + b * a];
            count += 1;
        }
    }
    Sample {
        rgb: rgb.map(|c| c / alpha.max(f32::EPSILON)),
        alpha: alpha / count.max(1) as f32,
    }
}

/// The role code of the theme colour nearest to `rgb`.
fn code(rgb: [f32; 3], ink: f32, paint: Paint) -> char {
    match paint {
        Paint::Accent => return 'a',
        Paint::Text => return 't',
        Paint::Theme => {}
    }
    let [r, g, b] = rgb;
    let max = r.max(g).max(b);
    let spread = max - r.min(g).min(b);
    if max < 50.0 || spread < max * 0.3 {
        return if ink > 0.55 { 't' } else { 'd' };
    }
    let hue = if max == r {
        60.0 * ((g - b) / spread)
    } else if max == g {
        60.0 * ((b - r) / spread) + 120.0
    } else {
        60.0 * ((r - g) / spread) + 240.0
    };
    match hue.rem_euclid(360.0) {
        h if !(20.0..330.0).contains(&h) => 'r',
        h if h < 70.0 => 'y',
        h if h < 165.0 => 'g',
        h if h < 200.0 => 'c',
        h if h < 260.0 => 'b',
        _ => 'm',
    }
}

/// The picture `width` cells across, or narrower where it would be too tall.
fn piece(picture: &RgbaImage, tones: &Tones, options: &Options, width: u16) -> TextArt {
    let ratio = picture.height() as f32 / picture.width() as f32 / 2.0;
    let mut columns = width;
    let mut rows = (f32::from(columns) * ratio).round().max(1.0);
    if rows > f32::from(MAX_ROWS) {
        rows = f32::from(MAX_ROWS);
        columns = (rows / ratio).round().clamp(1.0, f32::from(width)) as u16;
    }
    let rows = rows as u16;
    let threshold = (f32::from(options.threshold.min(95)) / 100.0).max(0.05);
    let grid = (u32::from(columns) * 2, u32::from(rows) * 4);

    let mut lines = Vec::new();
    let mut roles = Vec::new();
    for row in 0..u32::from(rows) {
        let (mut line, mut codes) = (String::new(), String::new());
        for col in 0..u32::from(columns) {
            let (mut total, mut rgb, mut dots) = (0.0, [0.0f32; 3], 0);
            for (y, bits) in DOTS.iter().enumerate() {
                for (x, bit) in bits.iter().enumerate() {
                    let at = (col * 2 + x as u32, row * 4 + y as u32);
                    let sample = sample(picture, at, grid);
                    let ink = tones.ink(&sample);
                    let step = BAYER[at.1 as usize % 4][at.0 as usize % 4];
                    if ink > threshold + (1.0 - threshold) * (f32::from(step) + 0.5) / 16.0 {
                        dots |= bit;
                    }
                    total += ink;
                    rgb = std::array::from_fn(|k| rgb[k] + sample.rgb[k] * ink);
                }
            }
            let ink = total / 8.0;
            let ramp = |ramp: &[char]| {
                let top = ramp.len() - 1;
                let step = (ink * top as f32).round() as usize;
                (ink >= threshold).then(|| ramp[step.clamp(1, top)])
            };
            let ch = match options.style {
                Style::Symbols => ramp(&SYMBOLS),
                Style::Blocks => ramp(&BLOCKS),
                Style::Braille => char::from_u32(0x2800 + dots).filter(|_| dots != 0),
            };
            match ch {
                Some(ch) => {
                    let rgb = rgb.map(|c| c / total.max(f32::EPSILON));
                    line.push(ch);
                    codes.push(code(rgb, ink, options.paint));
                }
                None => {
                    line.push(' ');
                    codes.push('.');
                }
            }
        }
        lines.push(line);
        roles.push(codes);
    }

    let technique = match options.style {
        Style::Symbols => Technique::AsciiShading,
        Style::Blocks => Technique::BlockShading,
        Style::Braille => Technique::Braille,
    };
    TextArt {
        id: ArtId::new(""),
        name: String::new(),
        theme: ArtTheme::Neutral,
        size: match columns {
            0..=40 => ArtSize::Small,
            41..=72 => ArtSize::Large,
            _ => ArtSize::Full,
        },
        technique,
        techniques: vec![technique],
        bg: if options.light_background {
            ArtBackground::Light
        } else {
            ArtBackground::Dark
        },
        columns,
        rows,
        fallback: None,
        note: String::new(),
        lines,
        roles,
    }
}

fn blank(art: &TextArt) -> bool {
    art.lines.iter().all(|l| l.trim().is_empty())
}

pub(crate) fn pieces(
    mut picture: RgbaImage,
    id: &str,
    name: &str,
    options: &Options,
) -> Result<Vec<TextArt>, ImageError> {
    if picture.width() == 0 || picture.height() == 0 {
        return Err(ImageError::Blank);
    }
    clear_backdrop(&mut picture);
    let picture = crop(&picture).ok_or(ImageError::Blank)?;
    let tones = Tones::of(&picture, options);
    let width = options.width.clamp(MIN_WIDTH, MAX_WIDTH);

    let mut main = piece(&picture, &tones, options, width);
    if blank(&main) {
        return Err(ImageError::Blank);
    }
    main.id = ArtId::new(id);
    let mut all = vec![main];
    for (suffix, width) in SMALLER {
        let last = all.len() - 1;
        if width >= all[last].columns {
            continue;
        }
        let mut smaller = piece(&picture, &tones, options, width);
        if blank(&smaller) {
            continue;
        }
        smaller.id = ArtId::new(format!("{id}.{suffix}"));
        all[last].fallback = Some(smaller.id.clone());
        all.push(smaller);
    }
    for art in &mut all {
        art.name = name.into();
    }
    Ok(all)
}
