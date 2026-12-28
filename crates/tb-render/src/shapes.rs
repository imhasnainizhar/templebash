//! Characters and cursor parts the renderer draws itself, so that they meet exactly at cell edges
//! at every font size and scale factor (BH-term-05).

use std::f32::consts::{PI, TAU};

/// `tan(16deg)`, the lean of the slanted cursor.
const LEAN: f32 = 0.286_745;

/// Coverage, one byte per pixel.
pub struct Mask {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

impl Mask {
    fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            data: vec![0; width as usize * height as usize],
        }
    }

    fn rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, value: u8) {
        for y in y0.max(0)..y1.min(self.height as i32) {
            for x in x0.max(0)..x1.min(self.width as i32) {
                self.data[(y as u32 * self.width + x as u32) as usize] = value;
            }
        }
    }

    /// Adds the coverage `f` gives for each pixel centre.
    fn paint(&mut self, f: impl Fn(f32, f32) -> f32) {
        for y in 0..self.height {
            for x in 0..self.width {
                let cover = f(x as f32 + 0.5, y as f32 + 0.5).clamp(0.0, 1.0);
                let pixel = &mut self.data[(y * self.width + x) as usize];
                *pixel = (*pixel).max((cover * 255.0).round() as u8);
            }
        }
    }
}

/// Box drawing, block elements, braille and the four plain powerline separators.
pub fn is_drawn(ch: char) -> bool {
    matches!(ch, '\u{2500}'..='\u{259f}' | '\u{2800}'..='\u{28ff}' | '\u{e0b0}'..='\u{e0b3}')
}

/// The character `ch` filling a `width` by `height` cell. `line` is the thin line thickness.
pub fn cell(ch: char, width: u32, height: u32, line: u32) -> Mask {
    let mut mask = Mask::new(width, height);
    match ch {
        '\u{2504}'..='\u{250b}' => {
            let i = ch as u32 - 0x2504;
            let dashes = if i < 4 { 3 } else { 4 };
            dashed(&mut mask, dashes, i % 4 >= 2, i % 2 == 1, line);
        }
        '\u{254c}'..='\u{254f}' => {
            let i = ch as u32 - 0x254c;
            dashed(&mut mask, 2, i >= 2, i % 2 == 1, line);
        }
        '\u{256d}'..='\u{2570}' => {
            // Toward which side each end of the arc goes: ╭ ╮ ╯ ╰.
            let (dx, dy) =
                [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)][(ch as u32 - 0x256d) as usize];
            arc(&mut mask, dx, dy, line);
        }
        '\u{2571}'..='\u{2573}' => diagonals(&mut mask, ch != '\u{2572}', ch != '\u{2571}', line),
        '\u{2500}'..='\u{257f}' => arms(&mut mask, ch, line),
        '\u{2580}'..='\u{259f}' => block(&mut mask, ch),
        '\u{2800}'..='\u{28ff}' => braille(&mut mask, ch),
        '\u{e0b0}'..='\u{e0b3}' => powerline(&mut mask, ch, line),
        _ => {}
    }
    mask
}

const NONE: u8 = 0;
const HEAVY: u8 = 2;
const DOUBLE: u8 = 3;

/// The arms of U+2500 to U+257F as `up down left right`: 1 light, 2 heavy, 3 double.
/// `0000` marks the characters drawn another way.
const ARMS: &str = "
0011 0022 1100 2200 0000 0000 0000 0000 0000 0000 0000 0000 0101 0102 0201 0202
0110 0120 0210 0220 1001 1002 2001 2002 1010 1020 2010 2020 1101 1102 2101 1201
2201 2102 1202 2202 1110 1120 2110 1210 2210 2120 1220 2220 0111 0121 0112 0122
0211 0221 0212 0222 1011 1021 1012 1022 2011 2021 2012 2022 1111 1121 1112 1122
2111 1211 2211 2121 2112 1221 1212 2122 1222 2221 2212 2222 0000 0000 0000 0000
0033 3300 0103 0301 0303 0130 0310 0330 1003 3001 3003 1030 3010 3030 1103 3301
3303 1130 3310 3330 0133 0311 0333 1033 3011 3033 1133 3311 3333 0000 0000 0000
0000 0000 0000 0000 0010 1000 0001 0100 0020 2000 0002 0200 0012 1200 0021 2100
";

/// Lines from the cell's centre to its edges.
fn arms(mask: &mut Mask, ch: char, line: u32) {
    let code = ARMS
        .split_ascii_whitespace()
        .nth((ch as u32 - 0x2500) as usize)
        .unwrap_or("0000");
    let mut style = [NONE; 4];
    for (slot, digit) in style.iter_mut().zip(code.bytes()) {
        *slot = digit - b'0';
    }
    let [up, down, left, right] = style;
    let (w, h, t) = (mask.width as i32, mask.height as i32, line as i32);
    // Where a thin line starts across each axis. Every other line is placed around it.
    let (bx, by) = ((w - t) / 2, (h - t) / 2);
    let span = |base: i32, style: u8| match style {
        HEAVY => (base - t / 2, base - t / 2 + 2 * t),
        DOUBLE => (base - t, base + 2 * t),
        _ => (base, base + t),
    };
    // Where an arm ends, seen from its own edge: past the lines that cross it, or at the nearer
    // line when it meets a double line that runs through.
    let reach = |base: i32, a: u8, b: u8, own: u8, opposite: u8, from_start: bool| {
        let through = a == DOUBLE && b == DOUBLE && opposite == NONE && own != DOUBLE;
        let spans = [a, b]
            .into_iter()
            .filter(|&s| s != NONE)
            .map(|s| span(base, s));
        if from_start {
            let end = spans.map(|s| s.1).max().unwrap_or(base + t);
            if through { base } else { end }
        } else {
            let start = spans.map(|s| s.0).min().unwrap_or(base);
            if through { base + t } else { start }
        }
    };
    // Each arm as its style and rectangle.
    let (ux, dx) = (span(bx, up), span(bx, down));
    let (ly, ry) = (span(by, left), span(by, right));
    let parts = [
        (up, ux.0, 0, ux.1, reach(by, left, right, up, down, true)),
        (down, dx.0, reach(by, left, right, down, up, false), dx.1, h),
        (left, 0, ly.0, reach(bx, up, down, left, right, true), ly.1),
        (
            right,
            reach(bx, up, down, right, left, false),
            ry.0,
            w,
            ry.1,
        ),
    ];
    for &(s, x0, y0, x1, y1) in &parts {
        if s == DOUBLE {
            mask.rect(x0, y0, x1, y1, 255);
        }
    }
    // The gap of a double line.
    if up == DOUBLE {
        mask.rect(bx, 0, bx + t, by + t, 0);
    }
    if down == DOUBLE {
        mask.rect(bx, by, bx + t, h, 0);
    }
    if left == DOUBLE {
        mask.rect(0, by, bx + t, by + t, 0);
    }
    if right == DOUBLE {
        mask.rect(bx, by, w, by + t, 0);
    }
    for &(s, x0, y0, x1, y1) in &parts {
        if s != NONE && s != DOUBLE {
            mask.rect(x0, y0, x1, y1, 255);
        }
    }
}

fn dashed(mask: &mut Mask, dashes: i32, vertical: bool, heavy: bool, line: u32) {
    let (w, h, t) = (mask.width as i32, mask.height as i32, line as i32);
    let thickness = if heavy { 2 * t } else { t };
    let length = if vertical { h } else { w };
    let across = ((if vertical { w } else { h }) - t) / 2 - if heavy { t / 2 } else { 0 };
    for i in 0..dashes {
        let (from, to) = (i * length / dashes, (i + 1) * length / dashes);
        let gap = ((to - from) / 3).max(1);
        let (from, to) = (from + gap / 2, to - (gap - gap / 2));
        if vertical {
            mask.rect(across, from, across + thickness, to, 255);
        } else {
            mask.rect(from, across, to, across + thickness, 255);
        }
    }
}

/// A rounded corner whose straight ends sit exactly where the thin lines do.
fn arc(mask: &mut Mask, dx: f32, dy: f32, line: u32) {
    let (w, h, t) = (mask.width, mask.height, line);
    let (bx, by) = (w.saturating_sub(t) / 2, h.saturating_sub(t) / 2);
    let half = t as f32 / 2.0;
    let (x, y) = (bx as f32 + half, by as f32 + half);
    let radius = x.min(y).min(w as f32 - x).min(h as f32 - y);
    let (cx, cy) = (x + dx * radius, y + dy * radius);
    mask.paint(|px, py| {
        let beyond_x = (px - cx) * dx >= 0.0;
        let beyond_y = (py - cy) * dy >= 0.0;
        let on = |value: f32, from: u32| value > from as f32 && value < (from + t) as f32;
        match (beyond_x, beyond_y) {
            (false, false) => half + 0.5 - ((px - cx).hypot(py - cy) - radius).abs(),
            (true, false) if on(py, by) => 1.0,
            (false, true) if on(px, bx) => 1.0,
            _ => 0.0,
        }
    });
}

fn diagonals(mask: &mut Mask, rising: bool, falling: bool, line: u32) {
    let (w, h) = (mask.width as f32, mask.height as f32);
    let half = line as f32 / 2.0;
    let length = w.hypot(h);
    mask.paint(|x, y| {
        let mut cover: f32 = 0.0;
        if rising {
            cover = cover.max(half + 0.5 - (h * x + w * y - w * h).abs() / length);
        }
        if falling {
            cover = cover.max(half + 0.5 - (h * x - w * y).abs() / length);
        }
        cover
    });
}

fn block(mask: &mut Mask, ch: char) {
    let (w, h) = (mask.width as i32, mask.height as i32);
    let eighth = |size: i32, n: i32| (size * n + 4) / 8;
    let (mx, my) = (w / 2, h / 2);
    let code = ch as u32;
    match code {
        0x2580 => mask.rect(0, 0, w, my, 255),
        0x2581..=0x2588 => mask.rect(0, h - eighth(h, (code - 0x2580) as i32), w, h, 255),
        0x2589..=0x258f => mask.rect(0, 0, eighth(w, (0x2590 - code) as i32), h, 255),
        0x2590 => mask.rect(mx, 0, w, h, 255),
        0x2591..=0x2593 => mask.rect(0, 0, w, h, [64, 128, 191][(code - 0x2591) as usize]),
        0x2594 => mask.rect(0, 0, w, eighth(h, 1), 255),
        0x2595 => mask.rect(w - eighth(w, 1), 0, w, h, 255),
        _ => {
            // Quadrants as bits: upper left, upper right, lower left, lower right.
            const QUADRANTS: [u8; 10] = [
                0b0100, 0b1000, 0b0001, 0b1101, 0b1001, 0b0111, 0b1011, 0b0010, 0b0110, 0b1110,
            ];
            let set = QUADRANTS[(code - 0x2596) as usize];
            let parts = [
                (1, 0, 0, mx, my),
                (2, mx, 0, w, my),
                (4, 0, my, mx, h),
                (8, mx, my, w, h),
            ];
            for (bit, x0, y0, x1, y1) in parts {
                if set & bit != 0 {
                    mask.rect(x0, y0, x1, y1, 255);
                }
            }
        }
    }
}

fn braille(mask: &mut Mask, ch: char) {
    // (column, row) of dots 1 to 8.
    const DOTS: [(u8, u8); 8] = [
        (0, 0),
        (0, 1),
        (0, 2),
        (1, 0),
        (1, 1),
        (1, 2),
        (0, 3),
        (1, 3),
    ];
    let (w, h) = (mask.width as f32, mask.height as f32);
    let radius = ((w / 4.0).min(h / 8.0) * 0.7).max(0.7);
    let bits = ch as u32 - 0x2800;
    for (i, (col, row)) in DOTS.into_iter().enumerate() {
        if bits & (1 << i) != 0 {
            let cx = w * (f32::from(col) * 2.0 + 1.0) / 4.0;
            let cy = h * (f32::from(row) * 2.0 + 1.0) / 8.0;
            mask.paint(|x, y| radius + 0.5 - (x - cx).hypot(y - cy));
        }
    }
}

fn powerline(mask: &mut Mask, ch: char, line: u32) {
    let (w, h) = (mask.width as f32, mask.height as f32);
    let left = ch >= '\u{e0b2}';
    let solid = ch == '\u{e0b0}' || ch == '\u{e0b2}';
    let half = line as f32 / 2.0;
    mask.paint(|x, y| {
        let x = if left { w - x } else { x };
        // The edge runs from a corner to the middle of the other side and back.
        let edge = w * (1.0 - (2.0 * y / h - 1.0).abs());
        if solid {
            edge - x + 0.5
        } else {
            half + 0.5 - (x - edge).abs() / 1f32.hypot(2.0 * w / h)
        }
    });
}

/// One period of the curly underline, so that neighbouring cells join.
pub fn curl(width: u32, line: u32) -> Mask {
    let amplitude = line as f32 * 1.5;
    let mut mask = Mask::new(width, (amplitude * 2.0).ceil() as u32 + line);
    let middle = mask.height as f32 / 2.0;
    let half = line as f32 / 2.0;
    mask.paint(|x, y| {
        let wave = middle + amplitude * (x / width as f32 * TAU).sin();
        half + 0.5 - (y - wave).abs()
    });
    mask
}

/// How far a slanted shape of this height reaches past its upright width.
pub fn lean(height: u32) -> u32 {
    (height as f32 * (PI * 16.0 / 180.0).tan()).ceil() as u32
}

/// The slanted cursor: `width` upright pixels leaning right, filled or an outline of `stroke`.
/// The mask is [`lean`] pixels wider than `width`.
pub fn slanted(width: u32, height: u32, stroke: Option<u32>) -> Mask {
    let extra = lean(height);
    let mut mask = Mask::new(width + extra, height);
    let (w, h) = (width as f32, height as f32);
    let overlap = |x: f32, from: f32, to: f32| ((x + 0.5).min(to) - (x - 0.5).max(from)).max(0.0);
    mask.paint(|x, y| {
        let from = extra as f32 / 2.0 + LEAN * (h / 2.0 - y);
        let outer = overlap(x, from, from + w);
        match stroke {
            None => outer,
            Some(s) => {
                let s = s as f32;
                if y < s || y > h - s {
                    outer
                } else {
                    outer - overlap(x, from + s, from + w - s)
                }
            }
        }
    });
    mask
}
