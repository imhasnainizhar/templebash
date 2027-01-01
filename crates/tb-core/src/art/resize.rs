//! A drawing at another size. Each kind of character is resampled as what it draws: braille and
//! block characters as dots, box drawing as a graph of joined cells, slashes and bars as line
//! segments, everything else as ink of some density. The result uses the drawing's own characters.

use super::TextArt;
use crate::template::ArtSize;

mod boxes;

use boxes::{LEFT, RIGHT, arms, box_char};

/// A character and its role code.
type Cell = (char, char);
type Grid = Vec<Vec<Cell>>;
/// A cell of the source: column, row and what is in it.
type Spot = (usize, usize, Cell);

/// `art` at `size`, every frame of it. The same size gives the same drawing.
pub fn resized(art: &TextArt, size: ArtSize) -> TextArt {
    let mut next = art.clone();
    if (size.columns, size.rows) == (art.columns, art.rows) {
        return next;
    }
    (next.columns, next.rows) = (size.columns, size.rows);
    let family = Family::of(art);
    (next.lines, next.roles) = family.frame(art, &art.lines, &art.roles, size);
    for (to, from) in next.frames.iter_mut().zip(&art.frames) {
        (to.lines, to.roles) = family.frame(art, &from.lines, &from.roles, size);
    }
    next
}

/// One frame of [`resized`], 0 for the first.
pub(super) fn resized_frame(
    art: &TextArt,
    size: ArtSize,
    frame: usize,
) -> (Vec<String>, Vec<String>) {
    let (lines, roles) = match frame.checked_sub(1).and_then(|i| art.frames.get(i)) {
        Some(frame) => (&frame.lines, &frame.roles),
        None => (&art.lines, &art.roles),
    };
    if (size.columns, size.rows) == (art.columns, art.rows) {
        return (lines.clone(), roles.clone());
    }
    Family::of(art).frame(art, lines, roles, size)
}

/// What the whole drawing is made of, so that all its frames are drawn alike.
struct Family {
    /// `-`, `=`, `~` and `+` are lines, not shades of grey.
    linear: bool,
    /// The characters that fill, the faintest first.
    tones: Vec<char>,
    /// The block characters a cell of blocks can become.
    blocks: Vec<char>,
}

impl Family {
    fn of(art: &TextArt) -> Self {
        let linear = art.technique == super::Technique::LineDrawing;
        let mut tones = Vec::new();
        let mut blocks = Vec::new();
        let frames = art.frames.iter().map(|f| &f.lines);
        for line in std::iter::once(&art.lines).chain(frames).flatten() {
            for ch in line.chars() {
                if block_mask(ch).is_some() {
                    push_new(&mut blocks, ch);
                } else if ch != ' '
                    && !ch.is_alphabetic()
                    && !is_braille(ch)
                    && arms(ch).is_none()
                    && segments(ch, linear).is_empty()
                {
                    push_new(&mut tones, ch);
                }
            }
        }
        // Solid blocks give halves and quarters too: the same kind of character, which follows an
        // edge closer. Both side halves give the solid block, for a stroke they draw together.
        if blocks.contains(&'█') || (blocks.contains(&'▌') && blocks.contains(&'▐')) {
            for ch in "█▀▄▌▐▘▝▖▗▚▞▙▛▜▟".chars() {
                push_new(&mut blocks, ch);
            }
        }
        tones.sort_by(|a, b| density(*a).total_cmp(&density(*b)).then(a.cmp(b)));
        Self {
            linear,
            tones,
            blocks,
        }
    }

    fn frame(
        &self,
        art: &TextArt,
        lines: &[String],
        roles: &[String],
        size: ArtSize,
    ) -> (Vec<String>, Vec<String>) {
        let source = read(lines, roles, art.columns, art.rows);
        let to = Scale::new(&source, size);
        let mut out = vec![vec![(' ', '.'); to.columns]; to.rows];
        let parts = sort(&source, self.linear);
        fill(&mut out, &to, &parts, self);
        stroke(&mut out, &to, &parts, self.linear);
        boxes::join(&mut out, &to, &parts.boxes);
        place_marks(&mut out, &to, &parts.marks);
        place_sprites(&mut out, &to, &parts.sprites);
        write_words(&mut out, &to, &parts.words);
        out.iter()
            .map(|row| {
                let line: String = row.iter().map(|c| c.0).collect();
                let codes: String = row.iter().map(|c| c.1).collect();
                (line, codes)
            })
            .unzip()
    }
}

fn push_new(all: &mut Vec<char>, ch: char) {
    if !all.contains(&ch) {
        all.push(ch);
    }
}

fn read(lines: &[String], roles: &[String], columns: u16, rows: u16) -> Grid {
    let mut grid = vec![vec![(' ', '.'); usize::from(columns)]; usize::from(rows)];
    for (row, (line, codes)) in grid.iter_mut().zip(lines.iter().zip(roles)) {
        for (cell, (ch, code)) in row.iter_mut().zip(line.chars().zip(codes.chars())) {
            if ch != ' ' && !ch.is_control() {
                *cell = (ch, code);
            }
        }
    }
    grid
}

/// Source cells for each target cell, across and down.
struct Scale {
    columns: usize,
    rows: usize,
    across: f32,
    down: f32,
}

impl Scale {
    fn new(source: &Grid, size: ArtSize) -> Self {
        let (columns, rows) = (usize::from(size.columns), usize::from(size.rows));
        let wide = source.first().map_or(0, Vec::len);
        Self {
            columns,
            rows,
            across: wide as f32 / columns.max(1) as f32,
            down: source.len() as f32 / rows.max(1) as f32,
        }
    }

    /// The target cell that the middle of source cell (`x`, `y`) falls in.
    fn middle(&self, x: usize, y: usize) -> (usize, usize) {
        let at = |v: usize, by: f32, most: usize| {
            (((v as f32 + 0.5) / by) as usize).min(most.saturating_sub(1))
        };
        (
            at(x, self.across, self.columns),
            at(y, self.down, self.rows),
        )
    }
}

/// The source cells by what kind of thing they draw.
struct Parts {
    /// Dots and tones: what fills an area.
    areas: Grid,
    lines: Grid,
    boxes: Grid,
    /// Single characters unlike those round them, as an eye: placed once at any size.
    marks: Vec<Spot>,
    /// Little things standing alone, as a star or a bird: copied as they are.
    sprites: Vec<Vec<Spot>>,
    words: Vec<Word>,
}

struct Word {
    x: usize,
    y: usize,
    text: Vec<Cell>,
    /// A box line runs into it from the left, or on from its right.
    lined: (bool, bool),
}

fn sort(source: &Grid, linear: bool) -> Parts {
    let blank = || {
        source
            .iter()
            .map(|r| vec![(' ', '.'); r.len()])
            .collect::<Grid>()
    };
    let mut parts = Parts {
        areas: blank(),
        lines: blank(),
        boxes: blank(),
        marks: Vec::new(),
        sprites: Vec::new(),
        words: Vec::new(),
    };
    // Cells already given a part.
    let mut taken = blank();
    for (y, row) in source.iter().enumerate() {
        for (from, to) in phrases(row) {
            let line = |x: usize, side: usize| {
                let cell = row.get(x).and_then(|c| arms(c.0));
                cell.is_some_and(|a| a[side] > 0)
            };
            parts.words.push(Word {
                x: from,
                y,
                text: row[from..to].to_vec(),
                lined: (line(from.wrapping_sub(1), RIGHT), line(to, LEFT)),
            });
            taken[y][from..to].fill(('w', '.'));
        }
    }
    for sprite in sprites(source, &taken) {
        for &(x, y, _) in &sprite {
            taken[y][x] = ('s', '.');
        }
        parts.sprites.push(sprite);
    }
    let at = |x: usize, y: usize| source.get(y).and_then(|r| r.get(x)).map_or(' ', |c| c.0);
    for (y, row) in source.iter().enumerate() {
        for (x, &(ch, code)) in row.iter().enumerate() {
            if ch == ' ' || taken[y][x].0 != ' ' {
                continue;
            }
            let round = [
                at(x.wrapping_sub(1), y),
                at(x + 1, y),
                at(x, y.wrapping_sub(1)),
                at(x, y + 1),
            ];
            // A `+` where ascii lines meet is part of them.
            let junction =
                linear && ch == '+' && round.iter().any(|&c| matches!(c, '-' | '|' | '=' | '+'));
            if arms(ch).is_some() {
                parts.boxes[y][x] = (ch, code);
            } else if !segments(ch, linear).is_empty() || junction {
                parts.lines[y][x] = (ch, code);
            } else if linear && block_mask(ch).is_none() && !is_braille(ch) && !round.contains(&ch)
            {
                parts.marks.push((x, y, (ch, code)));
            } else {
                parts.areas[y][x] = (ch, code);
            }
        }
    }
    parts
}

/// Groups of characters touching each other, at most 3 by 3 cells and 5 characters. Box, block and
/// braille characters are no part of a group.
fn sprites(source: &Grid, taken: &Grid) -> Vec<Vec<Spot>> {
    let mut seen: Vec<Vec<bool>> = source.iter().map(|r| vec![false; r.len()]).collect();
    let free = |x: usize, y: usize| {
        let plain = |c: char| arms(c).is_none() && block_mask(c).is_none() && !is_braille(c);
        let cell = source.get(y).and_then(|r| r.get(x));
        cell.is_some_and(|c| c.0 != ' ' && plain(c.0)) && taken[y][x].0 == ' '
    };
    let mut found = Vec::new();
    for y in 0..source.len() {
        for x in 0..source[y].len() {
            if seen[y][x] || !free(x, y) {
                continue;
            }
            seen[y][x] = true;
            let mut group = vec![(x, y, source[y][x])];
            let mut next = 0;
            while let Some(&(cx, cy, _)) = group.get(next) {
                next += 1;
                for ny in cy.saturating_sub(1)..=cy + 1 {
                    for nx in cx.saturating_sub(1)..=cx + 1 {
                        if free(nx, ny) && !seen[ny][nx] {
                            seen[ny][nx] = true;
                            group.push((nx, ny, source[ny][nx]));
                        }
                    }
                }
            }
            let span = |of: fn(&Spot) -> usize| {
                let all = || group.iter().map(of);
                all().max().unwrap_or(0) - all().min().unwrap_or(0) + 1
            };
            let small = group.len() <= 5 && span(|c| c.0) <= 3 && span(|c| c.1) <= 3;
            if small {
                found.push(group);
            }
        }
    }
    found
}

/// The stretches of `row` that are text to read: words and numbers, with those one space away.
fn phrases(row: &[Cell]) -> Vec<(usize, usize)> {
    let mut found = Vec::new();
    let mut x = 0;
    let plain = |x: usize| {
        row.get(x)
            .is_some_and(|c| c.0 != ' ' && (c.0.is_alphanumeric() || ".,:'!?+=-/".contains(c.0)))
    };
    while x < row.len() {
        if !row[x].0.is_alphabetic() {
            x += 1;
            continue;
        }
        let mut end = x;
        while plain(end) || (row.get(end).is_some_and(|c| c.0 == ' ') && plain(end + 1)) {
            end += 1;
        }
        let read = || {
            row[x..end]
                .iter()
                .map(|c| c.0)
                .filter(|c| c.is_alphanumeric())
        };
        let varied = read().any(|c| Some(c) != read().next());
        let capitals = read().all(char::is_uppercase);
        let real = varied && (read().count() >= 3 || capitals);
        if real {
            found.push((x, end));
        }
        x = end.max(x + 1);
    }
    found
}

fn is_braille(ch: char) -> bool {
    ('\u{2800}'..='\u{28ff}').contains(&ch)
}

/// The bit of each braille dot, by row and column.
const DOTS: [[u32; 2]; 4] = [[0x01, 0x08], [0x02, 0x10], [0x04, 0x20], [0x40, 0x80]];

/// How much of each of the 2 by 4 parts of a cell a block character covers.
fn block_mask(ch: char) -> Option<[f32; 8]> {
    let solid = |rows: [u8; 4]| {
        Some(std::array::from_fn(|i| {
            f32::from(rows[i / 2] >> (i % 2) & 1)
        }))
    };
    // Bit 0 is the left half of a row, bit 1 the right.
    match ch {
        '█' | '▇' => solid([3; 4]),
        '▀' => solid([3, 3, 0, 0]),
        '▄' => solid([0, 0, 3, 3]),
        '▂' | '▃' => solid([0, 0, 0, 3]),
        '▅' | '▆' => solid([0, 3, 3, 3]),
        '▌' | '▋' | '▊' | '▉' | '▍' | '▎' | '▏' => solid([1; 4]),
        '▐' | '▕' => solid([2; 4]),
        '▘' => solid([1, 1, 0, 0]),
        '▝' => solid([2, 2, 0, 0]),
        '▖' => solid([0, 0, 1, 1]),
        '▗' => solid([0, 0, 2, 2]),
        '▚' => solid([1, 1, 2, 2]),
        '▞' => solid([2, 2, 1, 1]),
        '▙' => solid([1, 1, 3, 3]),
        '▛' => solid([3, 3, 1, 1]),
        '▜' => solid([3, 3, 2, 2]),
        '▟' => solid([2, 2, 3, 3]),
        '░' => Some([0.25; 8]),
        '▒' => Some([0.5; 8]),
        '▓' => Some([0.75; 8]),
        _ => None,
    }
}

fn density(ch: char) -> f32 {
    match ch {
        '`' | '·' | '˙' => 0.07,
        '.' | '\'' | ',' | '°' => 0.11,
        ':' | '"' | '^' | '-' | '¨' => 0.2,
        '~' | ';' | '!' => 0.26,
        '=' | '>' | '<' | '•' | '◦' => 0.34,
        '+' | '○' | '¤' => 0.4,
        '*' | 'o' | 'c' => 0.46,
        'O' | '0' | '▪' => 0.54,
        '%' | '&' | '$' => 0.66,
        '#' | '●' => 0.76,
        '@' | '■' => 0.86,
        _ => 0.45,
    }
}

/// The overlap of the source span of a target cell with each source cell it touches.
fn overlaps(from: f32, to: f32, most: usize) -> impl Iterator<Item = (usize, f32)> {
    let first = from.max(0.0) as usize;
    (first..most)
        .take_while(move |&i| (i as f32) < to - 1e-4)
        .map(move |i| (i, (to.min(i as f32 + 1.0) - from.max(i as f32)).max(0.0)))
}

/// The role that the most ink has.
#[derive(Default)]
struct Votes(Vec<(char, f32)>);

impl Votes {
    fn add(&mut self, of: char, weight: f32) {
        match self.0.iter_mut().find(|v| v.0 == of) {
            Some(v) => v.1 += weight,
            None => self.0.push((of, weight)),
        }
    }

    fn most(&self) -> Option<(char, f32)> {
        self.0
            .iter()
            .copied()
            .reduce(|a, b| if b.1 > a.1 { b } else { a })
    }
}

/// Dots, blocks and filling characters, by the area of each target cell that they cover.
fn fill(out: &mut Grid, to: &Scale, parts: &Parts, family: &Family) {
    let source = &parts.areas;
    let wide = source.first().map_or(0, Vec::len);
    // The source as a field of dots, 2 by 4 to a cell.
    let mut dots = vec![0.0f32; wide * 2 * source.len() * 4];
    let mut braille = false;
    for (y, row) in source.iter().enumerate() {
        for (x, &(ch, _)) in row.iter().enumerate() {
            let mask = if is_braille(ch) {
                braille = true;
                let bits = u32::from(ch) - 0x2800;
                Some(std::array::from_fn(|i| {
                    f32::from(u8::from(bits & DOTS[i / 2][i % 2] != 0))
                }))
            } else {
                block_mask(ch)
            };
            for (i, v) in mask.into_iter().flatten().enumerate() {
                dots[(y * 4 + i / 2) * wide * 2 + x * 2 + i % 2] = v;
            }
        }
    }
    let dotted = braille || !family.blocks.is_empty();
    for (row, cells) in out.iter_mut().enumerate() {
        let (top, bottom) = (row as f32 * to.down, (row + 1) as f32 * to.down);
        for (col, cell) in cells.iter_mut().enumerate() {
            let (left, right) = (col as f32 * to.across, (col + 1) as f32 * to.across);
            let area = to.across * to.down;
            let (mut covered, mut ink) = (0.0, 0.0);
            let (mut dot_covered, mut blocks, mut shades) = (0.0, 0.0, 0.0);
            let (mut chars, mut roles, mut dot_roles, mut shade) = (
                Votes::default(),
                Votes::default(),
                Votes::default(),
                Votes::default(),
            );
            for (y, high) in overlaps(top, bottom, source.len()) {
                for (x, broad) in overlaps(left, right, wide) {
                    let (ch, code) = source[y][x];
                    let part = high * broad / area;
                    if ch == ' ' {
                        continue;
                    }
                    if dotted && (is_braille(ch) || block_mask(ch).is_some()) {
                        dot_covered += part;
                        if !is_braille(ch) {
                            blocks += part;
                        }
                        if is_shade(ch) {
                            shades += part;
                            shade.add(ch, part);
                        }
                        dot_roles.add(code, part * dot_weight(ch));
                    } else {
                        covered += part;
                        ink += part * density(ch);
                        chars.add(ch, part * (0.3 + density(ch)));
                        roles.add(code, part * (0.3 + density(ch)));
                    }
                }
            }
            if dot_covered > covered {
                let target = sample(&dots, (wide * 2, source.len() * 4), to, col, row);
                let code = dot_roles.most().map_or('t', |v| v.0);
                let ch = if shades * 2.0 > dot_covered {
                    shade.most().filter(|_| dot_covered >= 0.45).map(|v| v.0)
                } else if blocks * 2.0 > dot_covered {
                    nearest_block(&target, &family.blocks)
                } else {
                    braille_of(&target, col, row)
                };
                if let Some(ch) = ch {
                    *cell = (ch, code);
                }
            } else if covered >= 0.42 {
                let (Some((most, _)), Some((code, _))) = (chars.most(), roles.most()) else {
                    continue;
                };
                // Where several meet, the one whose density is that of the whole.
                let mean = ink / covered;
                let ch = if (density(most) - mean).abs() <= 0.14 || most.is_alphanumeric() {
                    most
                } else {
                    let off = |c: &char| (density(*c) - mean).abs();
                    let near = family.tones.iter().copied();
                    near.min_by(|a, b| off(a).total_cmp(&off(b)))
                        .unwrap_or(most)
                };
                *cell = (ch, code);
            }
        }
    }
}

fn dot_weight(ch: char) -> f32 {
    match block_mask(ch) {
        Some(mask) => mask.iter().sum::<f32>() / 8.0,
        None => (u32::from(ch) - 0x2800).count_ones() as f32 / 8.0,
    }
}

/// The share of each of the 2 by 4 dots of target cell (`col`, `row`) that the source dots cover.
fn sample(dots: &[f32], size: (usize, usize), to: &Scale, col: usize, row: usize) -> [f32; 8] {
    let (wide, tall) = (to.across, to.down);
    std::array::from_fn(|i| {
        // In source dots, of which a source cell has 2 across and 4 down.
        let left = (col as f32 + (i % 2) as f32 / 2.0) * wide * 2.0;
        let top = (row as f32 + (i / 2) as f32 / 4.0) * tall * 4.0;
        let (across, down) = (wide, tall);
        let mut sum = 0.0;
        for (y, high) in overlaps(top, top + down, size.1) {
            for (x, broad) in overlaps(left, left + across, size.0) {
                sum += dots[y * size.0 + x] * high * broad;
            }
        }
        sum / (across * down)
    })
}

/// Which dots show. A part covered in part is dithered, so that a grey stays a grey.
fn braille_of(cover: &[f32; 8], col: usize, row: usize) -> Option<char> {
    const BAYER: [[u8; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];
    let mut bits = 0;
    for (i, &v) in cover.iter().enumerate() {
        let step = BAYER[(row * 4 + i / 2) % 4][(col * 2 + i % 2) % 4];
        if v > 0.5 + ((f32::from(step) + 0.5) / 16.0 - 0.5) * 0.7 {
            bits |= DOTS[i / 2][i % 2];
        }
    }
    // A thin line that no dot takes still shows where it was.
    if bits == 0 && cover.iter().sum::<f32>() >= 0.6 {
        let best = (0..8).max_by(|&a, &b| cover[a].total_cmp(&cover[b]))?;
        bits = DOTS[best / 2][best % 2];
    }
    (bits != 0).then(|| char::from_u32(0x2800 + bits)).flatten()
}

fn is_shade(ch: char) -> bool {
    matches!(ch, '░' | '▒' | '▓')
}

/// The solid block of the family that covers most nearly what is covered. No shade stands for an
/// edge, so that the edge of a solid shape does not turn grey.
fn nearest_block(cover: &[f32; 8], family: &[char]) -> Option<char> {
    let off = |mask: [f32; 8]| (0..8).map(|i| (mask[i] - cover[i]).powi(2)).sum::<f32>();
    let mut best = (None, off([0.0; 8]));
    for &ch in family {
        let Some(mask) = block_mask(ch).filter(|_| !is_shade(ch)) else {
            continue;
        };
        let d = off(mask);
        if d < best.1 {
            best = (Some(ch), d);
        }
    }
    best.0
}

/// The strokes of a line character, in a cell 1 wide and 1 high. Empty for any other.
fn segments(ch: char, linear: bool) -> &'static [[f32; 4]] {
    match ch {
        '/' | '╱' => &[[0.0, 1.0, 1.0, 0.0]],
        '\\' | '╲' => &[[0.0, 0.0, 1.0, 1.0]],
        '╳' => &[[0.0, 1.0, 1.0, 0.0], [0.0, 0.0, 1.0, 1.0]],
        '|' | '¦' => &[[0.5, 0.0, 0.5, 1.0]],
        '_' | '▁' => &[[0.0, 0.93, 1.0, 0.93]],
        '‾' | '¯' | '▔' => &[[0.0, 0.07, 1.0, 0.07]],
        '-' | '~' if linear => &[[0.0, 0.5, 1.0, 0.5]],
        '=' if linear => &[[0.0, 0.5, 1.0, 0.5]],
        '(' => &[[0.75, 0.0, 0.3, 0.5], [0.3, 0.5, 0.75, 1.0]],
        ')' => &[[0.25, 0.0, 0.7, 0.5], [0.7, 0.5, 0.25, 1.0]],
        _ => &[],
    }
}

/// The target cells that the segments of the line characters cross, each with the character that
/// shows the direction there.
fn stroke(out: &mut Grid, to: &Scale, parts: &Parts, linear: bool) {
    let source = &parts.lines;
    let cells = to.columns * to.rows;
    let mut chars: Vec<Votes> = (0..cells).map(|_| Votes::default()).collect();
    let mut roles: Vec<Votes> = (0..cells).map(|_| Votes::default()).collect();
    for (y, row) in source.iter().enumerate() {
        for (x, &(ch, code)) in row.iter().enumerate() {
            if ch == ' ' {
                continue;
            }
            let own = segments(ch, linear);
            let junction: &[[f32; 4]] = &[[0.0, 0.5, 1.0, 0.5], [0.5, 0.0, 0.5, 1.0]];
            for &segment in if own.is_empty() { junction } else { own } {
                let [x0, y0, x1, y1] = segment;
                let from = ((x as f32 + x0) / to.across, (y as f32 + y0) / to.down);
                let end = ((x as f32 + x1) / to.across, (y as f32 + y1) / to.down);
                let (dx, dy) = (end.0 - from.0, end.1 - from.1);
                // A line along the foot of a row goes to the row whose foot is nearest, and one
                // along the head likewise, so that it is drawn with the same character.
                let lift = |y: f32| match ch {
                    '_' | '▁' if dy.abs() < 1e-6 => (y.round() - 0.5).max(0.5),
                    '‾' | '¯' | '▔' if dy.abs() < 1e-6 => y.round() + 0.5,
                    _ => y,
                };
                let (from, end) = ((from.0, lift(from.1)), (end.0, lift(end.1)));
                for (c, r, length, inside) in cells_of(from, end) {
                    let i = r.min(to.rows - 1) * to.columns + c.min(to.columns - 1);
                    chars[i].add(direction(ch, (dx, dy), inside), length);
                    roles[i].add(code, length);
                }
            }
        }
    }
    for (i, (ch, role)) in chars.iter().zip(&roles).enumerate() {
        let (Some((mut ch, length)), Some((code, _))) = (ch.most(), role.most()) else {
            continue;
        };
        // Downscaled, a bar and a line under it often share a cell.
        if linear && ch == '-' && chars[i].0.iter().any(|v| v.0 == '|' && v.1 > 0.6) {
            ch = '+';
        }
        let cell = &mut out[i / to.columns][i % to.columns];
        // A fill stays where the line only clips it.
        if cell.0 == ' ' || length >= 0.55 || density(cell.0) < 0.3 {
            *cell = (ch, code);
        }
    }
}

/// The cells that show the line from `from` to `end`: one in each row of a steep line and one in
/// each column of a flat one, so that it stays thin and whole. Each comes with how long the line is
/// there and at what height in the cell it runs.
fn cells_of(from: (f32, f32), end: (f32, f32)) -> Vec<(usize, usize, f32, f32)> {
    let (dx, dy) = (end.0 - from.0, end.1 - from.1);
    // A cell is twice as tall as wide.
    let steep = dy.abs() * 2.0 >= dx.abs();
    let (start, step, to) = if steep {
        (from.1, dy, end.1)
    } else {
        (from.0, dx, end.0)
    };
    let (low, high) = (start.min(to), start.max(to));
    let cell = |along: f32, length: f32| {
        let share = (along - start) / step;
        let (x, y) = (from.0 + dx * share, from.1 + dy * share);
        // A line on the edge between two rows belongs to the lower one.
        let (c, r) = (x.max(0.0) as usize, y.max(0.0) as usize);
        (c, r, length, y - r as f32)
    };
    let mut found: Vec<_> = (low.max(0.0) as usize..high.ceil() as usize)
        .filter_map(|i| {
            let (a, b) = (low.max(i as f32), high.min(i as f32 + 1.0));
            (b - a >= 0.5).then(|| cell((a + b) / 2.0, b - a))
        })
        .collect();
    if found.is_empty() {
        found.push(cell((low + high) / 2.0, high - low));
    }
    found
}

/// The character for a piece of the stroke of `ch` that runs by (`dx`, `dy`) target cells and
/// crosses a cell at height `inside`.
fn direction(ch: char, (dx, dy): (f32, f32), inside: f32) -> char {
    if dy.abs() < 1e-6 {
        return ch;
    }
    // Upright strokes and round brackets keep their shape: two of them stand for a longer one.
    if dx.abs() < 1e-6 || matches!(ch, '(' | ')') {
        return ch;
    }
    let slope = (dy.abs() * 2.0) / dx.abs();
    if slope < 0.55 {
        return if inside > 0.6 { '_' } else { '-' };
    }
    if slope > 9.0 {
        return '|';
    }
    if (dx > 0.0) == (dy > 0.0) { '\\' } else { '/' }
}

fn place_marks(out: &mut Grid, to: &Scale, marks: &[Spot]) {
    for &(x, y, mark) in marks {
        let (col, row) = to.middle(x, y);
        let cell = &mut out[row][col];
        if cell.0 == ' ' || density(cell.0) < density(mark.0) && arms(cell.0).is_none() {
            *cell = mark;
        }
    }
}

fn place_sprites(out: &mut Grid, to: &Scale, sprites: &[Vec<Spot>]) {
    for sprite in sprites {
        let middle = |of: fn(&Spot) -> usize, by: f32, most: usize| {
            let all = || sprite.iter().map(of);
            let (low, high) = (all().min().unwrap_or(0), all().max().unwrap_or(0));
            let centre = (low + high + 1) as f32 / 2.0 / by;
            let from = (centre - (high - low + 1) as f32 / 2.0).round();
            (from.max(0.0) as usize).min(most.saturating_sub(high - low + 1)) as isize
                - low as isize
        };
        let across = middle(|c| c.0, to.across, to.columns);
        let down = middle(|c| c.1, to.down, to.rows);
        for &(x, y, mark) in sprite {
            let at = (x.checked_add_signed(across), y.checked_add_signed(down));
            if let (Some(x), Some(y)) = at
                && let Some(cell) = out.get_mut(y).and_then(|r| r.get_mut(x))
                && cell.0 == ' '
            {
                *cell = mark;
            }
        }
    }
}

/// Text is read, not scaled: it is written whole round the place its middle falls.
fn write_words(out: &mut Grid, to: &Scale, words: &[Word]) {
    for word in words {
        let middle = (word.x as f32 + word.text.len() as f32 / 2.0) / to.across;
        let row = to.middle(word.x, word.y).1;
        let length = word.text.len().min(to.columns);
        let start = (middle - length as f32 / 2.0).round().max(0.0) as usize;
        let start = start.min(to.columns - length);
        for (cell, &ch) in out[row][start..].iter_mut().zip(&word.text[..length]) {
            *cell = if ch.0 == ' ' { (' ', '.') } else { ch };
        }
        let (before, after) = out[row].split_at_mut(start);
        if word.lined.0 {
            reach(before.iter_mut().rev(), RIGHT);
        }
        if word.lined.1 {
            reach(after[length..].iter_mut(), LEFT);
        }
    }
}

/// Runs a box line on over the blanks, from the first box character met that has an arm on `side`.
fn reach<'a>(cells: impl Iterator<Item = &'a mut Cell>, side: usize) {
    let mut gap = Vec::new();
    for cell in cells {
        if cell.0 == ' ' {
            gap.push(cell);
            continue;
        }
        if arms(cell.0).is_some_and(|a| a[side] > 0) {
            let weight = arms(cell.0).map_or(1, |a| a[side]);
            let line = box_char([0, weight, 0, 0], Some(cell.0)).unwrap_or('─');
            for blank in gap {
                *blank = (line, cell.1);
            }
        }
        return;
    }
}
