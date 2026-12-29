//! Draws a sample screen in three themes and saves each as a PNG.
//!
//! `cargo run -p tb-render --example sample -- <folder> [scale]`

use std::error::Error;
use std::io::Write;
use std::sync::Arc;
use std::time::Duration;

use tb_core::builtin;
use tb_core::clock::ManualClock;
use tb_core::color::ColorRole;
use tb_core::geom::{CellPos, GridSize, PixelSize};
use tb_core::grid::{Attrs, CellColor, CellWidth, CursorState, GridSnapshot, Selection, Underline};
use tb_core::id::{ThemeId, ViewId};
use tb_core::settings::{CursorSettings, WindowSettings};
use tb_render::{Frame, Image, Layer, RenderError, RenderStyle, Renderer};

const ART: &str = include_str!("../../../docs/design-system/art/pieces/midnight-night-city.json");
const SIZE: GridSize = GridSize::new(112, 52);

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let folder = args.next().unwrap_or_else(|| ".".into());
    let scale: f64 = args.next().map_or(Ok(1.25), |s| s.parse())?;
    for id in ["midnight", "mars", "daylight"] {
        let theme = builtin::themes()
            .iter()
            .find(|t| t.id == ThemeId::new(id))
            .ok_or("no such theme")?;
        let style = RenderStyle {
            theme: theme.clone(),
            font_size: 14,
            cursor: CursorSettings {
                style: theme.cursor,
                ..CursorSettings::default()
            },
            window: WindowSettings::default(),
            reduced_motion: false,
        };
        let clock = Arc::new(ManualClock::default());
        let size = PixelSize {
            width: 0,
            height: 0,
        };
        let mut renderer = Renderer::offscreen(size, scale, style, clock.clone())?;
        let cell = renderer.cell_metrics();
        renderer.resize(
            PixelSize {
                width: u32::from(SIZE.cols) * cell.width,
                height: u32::from(SIZE.rows) * cell.height,
            },
            scale,
        );
        let mut grid = sample();
        // Move the cursor once, and take the picture while it glides.
        draw(&mut renderer, &grid)?;
        clock.advance(Duration::from_millis(100));
        grid.cursor.pos.col += 9;
        draw(&mut renderer, &grid)?;
        clock.advance(Duration::from_millis(40));
        let image = draw(&mut renderer, &grid)?;
        let path = format!("{folder}/render-{id}.png");
        std::fs::write(&path, png(&image)?)?;
        println!("{path}");
    }
    Ok(())
}

fn draw(renderer: &mut Renderer, grid: &GridSnapshot) -> Result<Image, RenderError> {
    renderer.render_to_image(&Frame {
        size: SIZE,
        layers: &[Layer {
            view: Some(ViewId(1)),
            origin: CellPos::new(0, 0),
            grid,
            focused: true,
        }],
    })
}

/// Writes text from `col`, `row` and returns the next free column.
fn put(grid: &mut GridSnapshot, col: u16, row: u16, text: &str, fg: CellColor) -> u16 {
    put_with(grid, col, row, text, fg, Attrs::empty())
}

fn put_with(
    grid: &mut GridSnapshot,
    mut col: u16,
    row: u16,
    text: &str,
    fg: CellColor,
    attrs: Attrs,
) -> u16 {
    for ch in text.chars() {
        if ('\u{300}'..='\u{36f}').contains(&ch) {
            if let Some(cell) = grid.cell_mut(CellPos::new(col - 1, row)) {
                cell.combining = Some(ch.to_string().into());
            }
            continue;
        }
        let wide = matches!(ch, '\u{3000}'..='\u{9fff}' | '\u{ac00}'..='\u{d7a3}' | '\u{1f300}'..);
        if let Some(cell) = grid.cell_mut(CellPos::new(col, row)) {
            (cell.ch, cell.fg, cell.attrs) = (ch, fg, attrs);
            cell.width = if wide {
                CellWidth::Wide
            } else {
                CellWidth::Narrow
            };
        }
        col += 1;
        if wide {
            if let Some(cell) = grid.cell_mut(CellPos::new(col, row)) {
                cell.width = CellWidth::Spacer;
            }
            col += 1;
        }
    }
    col
}

fn sample() -> GridSnapshot {
    use CellColor::{Default as Text, Indexed, Role};
    let mut g = GridSnapshot::blank(SIZE);

    let prompt = |g: &mut GridSnapshot, row, command: &str| {
        let col = put_with(g, 0, row, "user@temple", Indexed(2), Attrs::BOLD);
        let col = put(g, col, row, ":", Text);
        let col = put_with(g, col, row, "~/code", Indexed(4), Attrs::BOLD);
        let col = put(g, col, row, "$ ", Text);
        put(g, col, row, command, Text)
    };
    prompt(&mut g, 0, "ls --color");
    let names: [(&str, CellColor, Attrs); 7] = [
        ("crates", Indexed(4), Attrs::BOLD),
        ("docs", Indexed(4), Attrs::BOLD),
        ("Cargo.toml", Text, Attrs::empty()),
        ("build.sh", Indexed(2), Attrs::BOLD),
        ("current", Indexed(6), Attrs::BOLD),
        ("shots.tar.gz", Indexed(1), Attrs::BOLD),
        ("night.png", Indexed(5), Attrs::BOLD),
    ];
    let mut col = 0;
    for (name, color, attrs) in names {
        col = put_with(&mut g, col, 1, name, color, attrs) + 2;
    }

    let mut col = 0;
    for (label, attrs) in [
        ("bold", Attrs::BOLD),
        ("italic", Attrs::ITALIC),
        ("bold italic", Attrs::BOLD | Attrs::ITALIC),
        ("dim", Attrs::DIM),
        ("inverse", Attrs::INVERSE),
        ("strikeout", Attrs::STRIKEOUT),
        ("hidden", Attrs::HIDDEN),
    ] {
        col = put_with(&mut g, col, 2, label, Text, attrs) + 2;
    }
    let mut col = 0;
    for (label, underline) in [
        ("single", Underline::Single),
        ("double", Underline::Double),
        ("curly underline", Underline::Curly),
        ("dotted line", Underline::Dotted),
        ("dashed line", Underline::Dashed),
    ] {
        let end = put(&mut g, col, 3, label, Text);
        for c in col..end {
            if let Some(cell) = g.cell_mut(CellPos::new(c, 3)) {
                cell.underline = underline;
                cell.underline_color = (underline == Underline::Curly).then_some(Indexed(1));
            }
        }
        col = end + 2;
    }
    for i in 0..16 {
        put(&mut g, u16::from(i) * 3, 4, "██", Indexed(i));
    }
    for i in 0..36 {
        put(
            &mut g,
            50 + i,
            4,
            "▀",
            Indexed(16 + u8::try_from(i).unwrap_or(0) * 6),
        );
    }

    put(
        &mut g,
        0,
        5,
        "Wide 漢字かな 한글  emoji 🚀🎉🌙 ❤  e\u{301} a\u{308} o\u{302}  Ελληνικά Привет",
        Text,
    );
    put(
        &mut g,
        0,
        6,
        "▁▂▃▄▅▆▇█ ▉▊▋▌▍▎▏ ░▒▓ ▖▗▘▙▚▛▜▝▞▟ ⠁⠃⠇⡇⣇⣧⣷⣿ ⡠⠔⠊⠑⠢⢄ \u{e0b0}\u{e0b1}\u{e0b2}\u{e0b3} ╱╲╳",
        Text,
    );

    // Borders of every style, each with joins.
    let styles = [
        ("┌┬┐├┼┤└┴┘─│", " thin "),
        ("╭┬╮├┼┤╰┴╯─│", " rounded "),
        ("┏┳┓┣╋┫┗┻┛━┃", " heavy "),
        ("╔╦╗╠╬╣╚╩╝═║", " double "),
        ("┌┬┐├┼┤└┴┘┄┆", " dashed "),
        ("╒╤╕╞╪╡╘╧╛═│", " mixed "),
        ("╓╥╖╟╫╢╙╨╜─║", " mixed 2 "),
    ];
    for (i, (chars, title)) in styles.into_iter().enumerate() {
        let c: Vec<char> = chars.chars().collect();
        let left = u16::try_from(i).unwrap_or(0) * 16;
        let line = |a: char, b: char, d: char| {
            let h = c[9].to_string().repeat(6);
            format!("{a}{h}{b}{h}{d}")
        };
        let space = format!("{v}      {v}      {v}", v = c[10]);
        let rows = [
            line(c[0], c[1], c[2]),
            space.clone(),
            line(c[3], c[4], c[5]),
            space.clone(),
            line(c[6], c[7], c[8]),
        ];
        for (row, text) in (8..).zip(rows) {
            put(&mut g, left, row, &text, Role(ColorRole::Faint));
        }
        put(&mut g, left + 1, 8, title, Role(ColorRole::Accent));
    }

    for (row, (line, roles)) in (14..).zip(strings("lines").into_iter().zip(strings("roles"))) {
        for (col, (ch, role)) in (0..).zip(line.chars().zip(roles.chars())) {
            let color = ColorRole::from_art_code(role).map_or(Text, Role);
            put(&mut g, col + 4, row, &ch.to_string(), color);
        }
    }

    let end = prompt(&mut g, 46, "echo selected text stays readable");
    g.selection = Some(Selection {
        start: CellPos::new(end - 28, 46),
        end: CellPos::new(end - 16, 46),
        block: false,
    });
    for col in 0..SIZE.cols {
        if let Some(cell) = g.cell_mut(CellPos::new(col, 48)) {
            cell.bg = CellColor::Surface;
        }
    }
    put(&mut g, 1, 48, "~/code/templebash", Role(ColorRole::Dim));
    put(
        &mut g,
        SIZE.cols - 11,
        48,
        "/ commands",
        Role(ColorRole::Dim),
    );
    let end = prompt(&mut g, 50, "git log");
    g.cursor = CursorState {
        pos: CellPos::new(end - 7, 50),
        visible: true,
        shape: None,
        blink: None,
    };
    g
}

/// The strings of the JSON array `key` of the art file, which has no escapes but `\\` and `\"`.
fn strings(key: &str) -> Vec<String> {
    let mut found = Vec::new();
    let Some((_, rest)) = ART.split_once(&format!("\"{key}\":")) else {
        return found;
    };
    let mut chars = rest.chars().skip_while(|&c| c != '[').skip(1);
    while let Some(c) = chars.next() {
        match c {
            ']' => break,
            '"' => {
                let mut text = String::new();
                while let Some(c) = chars.next() {
                    match c {
                        '"' => break,
                        '\\' => text.extend(chars.next()),
                        _ => text.push(c),
                    }
                }
                found.push(text);
            }
            _ => {}
        }
    }
    found
}

/// A PNG with stored (uncompressed) data, so that no image library is needed.
fn png(image: &Image) -> std::io::Result<Vec<u8>> {
    let mut raw = Vec::new();
    for line in image.rgba.chunks(image.size.width as usize * 4) {
        raw.push(0);
        raw.extend_from_slice(line);
    }
    let mut zlib = vec![0x78, 0x01];
    let blocks = raw.chunks(0xffff).count();
    for (i, block) in raw.chunks(0xffff).enumerate() {
        let length = u16::try_from(block.len()).unwrap_or(u16::MAX);
        zlib.push(u8::from(i + 1 == blocks));
        zlib.write_all(&length.to_le_bytes())?;
        zlib.write_all(&(!length).to_le_bytes())?;
        zlib.write_all(block)?;
    }
    let (mut a, mut b) = (1u32, 0u32);
    for &byte in &raw {
        a = (a + u32::from(byte)) % 65521;
        b = (b + a) % 65521;
    }
    zlib.write_all(&((b << 16) | a).to_be_bytes())?;

    let mut header = Vec::new();
    header.write_all(&image.size.width.to_be_bytes())?;
    header.write_all(&image.size.height.to_be_bytes())?;
    header.write_all(&[8, 6, 0, 0, 0])?;

    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    for (name, data) in [(b"IHDR", header), (b"IDAT", zlib), (b"IEND", Vec::new())] {
        out.write_all(&u32::try_from(data.len()).unwrap_or(u32::MAX).to_be_bytes())?;
        let start = out.len();
        out.write_all(name)?;
        out.write_all(&data)?;
        let mut crc = u32::MAX;
        for &byte in &out[start..] {
            crc ^= u32::from(byte);
            for _ in 0..8 {
                crc = (crc >> 1) ^ (0xedb8_8320 & 0u32.wrapping_sub(crc & 1));
            }
        }
        out.write_all(&(!crc).to_be_bytes())?;
    }
    Ok(out)
}
