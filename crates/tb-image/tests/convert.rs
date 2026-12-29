use std::io::Cursor;
use std::time::{Duration, Instant};

use image::{ImageFormat, Rgba, RgbaImage};
use tb_image::{ImageError, Options, convert};

fn svg(body: &str) -> Vec<u8> {
    format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="100">{body}</svg>"#)
        .into_bytes()
}

fn refused(bytes: &[u8]) -> ImageError {
    let start = Instant::now();
    let error = convert(bytes, "a", "a", &Options::default()).expect_err("refused");
    assert!(start.elapsed() < Duration::from_secs(10), "{error}");
    error
}

#[test]
fn an_svg_that_reaches_outside_the_file_is_refused() {
    for body in [
        r#"<image href="/etc/hostname" width="200" height="100"/>"#,
        r#"<image href="https://example.invalid/a.png" width="200" height="100"/>"#,
        r#"<rect width="200" height="100" style="fill:url(https://example.invalid/a#b)"/>"#,
        r#"<style>@import "a.css";</style><rect width="200" height="100"/>"#,
    ] {
        assert_eq!(refused(&svg(body)), ImageError::Outside, "{body}");
    }
}

#[test]
fn an_svg_that_would_take_for_ever_is_refused() {
    let huge = br#"<svg xmlns="http://www.w3.org/2000/svg" width="1000000" height="1000000">
        <rect width="9" height="9"/></svg>"#;
    assert_eq!(refused(huge), ImageError::PictureTooLarge);

    // Ten copies of ten copies, eight times over: a hundred million squares.
    let mut bomb = String::from(r#"<defs><rect id="l0" width="1" height="1"/>"#);
    for level in 1..=8 {
        let copy = format!(r##"<use href="#l{}"/>"##, level - 1);
        bomb += &format!(r#"<g id="l{level}">{}</g>"#, copy.repeat(10));
    }
    bomb += r##"</defs><use href="#l8"/>"##;
    assert!(matches!(refused(&svg(&bomb)), ImageError::TooComplex(_)));

    let deep = format!("{}{}", "<g>".repeat(100_000), "</g>".repeat(100_000));
    refused(&svg(&deep));
}

fn png(picture: &RgbaImage) -> Vec<u8> {
    let mut bytes = Cursor::new(Vec::new());
    picture.write_to(&mut bytes, ImageFormat::Png).unwrap();
    bytes.into_inner()
}

#[test]
fn a_png_that_is_cut_short_is_an_error() {
    let noise = RgbaImage::from_fn(200, 100, |x, y| {
        Rgba([(x * y) as u8, x as u8, y as u8, 255])
    });
    let mut bytes = png(&noise);
    bytes.truncate(bytes.len() / 2);
    assert!(matches!(refused(&bytes), ImageError::Damaged(_)));
}

#[test]
fn a_wide_piece_falls_back_to_narrower_ones() {
    let ring = r#"<ellipse cx="100" cy="50" rx="90" ry="30" fill="none" stroke="black" stroke-width="16"/>"#;
    let options = Options {
        width: 104,
        ..Options::default()
    };
    let pieces = convert(&svg(ring), "ring", "Ring", &options).unwrap();

    let widths: Vec<u16> = pieces.iter().map(|p| p.columns).collect();
    assert_eq!(widths, [104, 72, 34]);
    for pair in pieces.windows(2) {
        assert_eq!(pair[0].fallback.as_ref(), Some(&pair[1].id));
    }
    // A black shape for a dark theme is drawn, not left blank.
    assert!(
        pieces[2].lines.iter().any(|l| l.contains('@')),
        "{:#?}",
        pieces[2].lines
    );
    for piece in &pieces {
        assert_eq!(piece.lines.len(), usize::from(piece.rows));
        let wide = usize::from(piece.columns);
        assert!(
            piece
                .lines
                .iter()
                .chain(&piece.roles)
                .all(|l| l.chars().count() == wide)
        );
    }
}
