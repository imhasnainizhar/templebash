//! SVGs made to hang or crash the converter are refused, and ordinary exports still import.
//! Every case is small, so that one which is not refused costs little.

use tb_image::{Options, convert};

fn svg(body: &str) -> Vec<u8> {
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="200" height="100">{body}</svg>"#
    )
    .into_bytes()
}

#[track_caller]
fn refused(body: &str, why: &str) {
    match convert(&svg(body), "a", "a", &Options::default()) {
        Ok(_) => panic!("imported: {}", &body[..body.len().min(300)]),
        Err(error) => {
            let error = error.to_string();
            assert!(
                error.contains(why),
                "{error}: {}",
                &body[..body.len().min(300)]
            );
        }
    }
}

#[track_caller]
fn imports(bytes: &[u8]) {
    let pieces = convert(bytes, "a", "a", &Options::default()).expect("imports");
    assert!(pieces[0].lines.iter().any(|l| !l.trim().is_empty()));
}

const SQUARE: &str = r#"<rect width="200" height="100"/>"#;

#[test]
fn a_filter_is_refused_wherever_it_is_written() {
    for body in [
        r#"<rect width="9" height="9" filter="opacity(1)"/>"#,
        r#"<rect width="9" height="9" filter=" BLUR(9) blur(9)"/>"#,
        r#"<rect width="9" height="9" filter="&#98;lur(9)"/>"#,
        r#"<rect width="9" height="9" style="filter:blur(9)"/>"#,
        r#"<rect width="9" height="9" style="fill:red!important filter /**/ : blur(9) !important"/>"#,
        r#"<style>rect { filter: blur(9) !important }</style><rect width="9" height="9"/>"#,
        r#"<style>rect{fil<![CDATA[ter]]>:blur(9)}</style><rect width="9" height="9"/>"#,
    ] {
        refused(body, "filter effects are not supported");
    }
    imports(&svg(
        r#"<style>rect{filter:none}</style><rect width="200" height="100" filter="none" style="filter: none !important"/>"#,
    ));
}

/// `levels` masks or clip paths, each using the one before it three times.
fn chain(tag: &str, property: &str, levels: usize) -> String {
    let mut body = format!(r#"<{tag} id="m0"><rect width="9" height="9"/></{tag}>"#);
    for level in 1..=levels {
        let user = format!(
            r#"<rect width="9" height="9" {property}="url(#m{})"/>"#,
            level - 1
        );
        body += &format!(r#"<{tag} id="m{level}">{}</{tag}>"#, user.repeat(3));
    }
    body + &format!(r#"<rect width="9" height="9" {property}="url(#m{levels})"/>"#)
}

#[test]
fn masks_and_clip_paths_inside_each_other_are_refused() {
    let why = "inside each other";
    refused(&chain("mask", "mask", 4), why);
    refused(&chain("clipPath", "clip-path", 4), why);

    let clip = r#"<clipPath id="c"><rect width="9" height="9"/></clipPath>"#;
    let mask = r#"<mask id="m"><rect width="9" height="9" fill="white"/></mask>"#;
    for inner in [
        // On the clip path or the mask itself.
        r#"<clipPath id="d" clip-path="url(#c)"><rect width="9" height="9"/></clipPath>"#,
        r#"<mask id="d" mask="url(#m)"><rect width="9" height="9"/></mask>"#,
        // Through a style, a style sheet and a `use`.
        r#"<mask id="d"><rect width="9" height="9" style="clip-path:url(#c)"/></mask>"#,
        r#"<style>.x{mask:url(#m)}</style><mask id="d"><rect class="x" width="9" height="9"/></mask>"#,
        r#"<style>mask rect { clip-path : url('#c') !important }</style><mask id="d"><rect width="9" height="9"/></mask>"#,
        r##"<g id="g"><rect width="9" height="9" mask="url(#m)"/></g><clipPath id="d"><use href="#g"/></clipPath>"##,
    ] {
        refused(&format!("{clip}{mask}{inner}{SQUARE}"), why);
    }
}

#[test]
fn a_mask_or_clip_path_cannot_be_inherited() {
    let body = r#"<clipPath id="c"><rect width="9" height="9"/></clipPath>
        <g clip-path="url(#c)"><rect width="9" height="9" clip-path="inherit"/></g>"#;
    refused(body, "inherited");
}

#[test]
fn what_a_shared_mask_copies_is_counted() {
    let shape = r#"<rect width="9" height="9"/>"#;
    let user = r#"<rect width="9" height="9" mask="url(#m)"/>"#;
    let body = format!(
        r#"<mask id="m">{}</mask>{}"#,
        shape.repeat(200),
        user.repeat(150)
    );
    refused(&body, "too many elements");

    let sheet = format!(
        r#"<style>.u{{mask:url(#m)}}</style><mask id="m">{}</mask>{}"#,
        shape.repeat(200),
        r#"<rect class="u" width="9" height="9"/>"#.repeat(150)
    );
    refused(&sheet, "too many elements");
}

#[test]
fn a_use_is_counted_by_the_link_the_parser_follows() {
    let body = format!(
        r##"<defs><rect id="tiny" width="1" height="1"/><g id="big">{}</g></defs>{}"##,
        r#"<rect width="1" height="1"/>"#.repeat(100),
        r##"<use xlink:href="#tiny" href="#big"/>"##.repeat(250)
    );
    refused(&body, "too many elements");
}

#[test]
fn a_use_that_leads_back_to_itself_is_refused() {
    let pair = |to: &str| format!(r##"<use href="#{to}"/><use href="#{to}"/>"##);
    let body = format!(
        r#"<defs><g id="a">{}</g><g id="b">{}</g><g id="c">{}</g></defs>"#,
        pair("b"),
        pair("c"),
        pair("a")
    );
    refused(&body, "refers to itself");
}

#[test]
fn a_long_value_copied_many_times_is_refused() {
    let path = format!(
        r##"<defs><path id="p" d="M0 0{}"/></defs>{}"##,
        "l1 1".repeat(50_000),
        r##"<use href="#p"/>"##.repeat(100)
    );
    refused(&path, "copies too much");

    // Read again for every shape that inherits it.
    let dashes = format!(
        r#"<g stroke="red" stroke-dasharray="{}">{SQUARE}</g>"#,
        "1 ".repeat(5_000)
    );
    refused(&dashes, "too long");
}

#[test]
fn a_gradient_with_very_many_stops_is_refused() {
    let stops = |n| r#"<stop offset="0.5" stop-color="red"/>"#.repeat(n);
    let body = format!(
        r#"<linearGradient id="g">{}</linearGradient><rect width="200" height="100" fill="url(#g)"/>"#,
        stops(1_000)
    );
    refused(&body, "gradient stops");

    // Fewer stops, but searched for every pixel of every shape that uses them.
    let body = format!(
        r#"<linearGradient id="g">{}</linearGradient>{}"#,
        // Offsets that differ: the parser drops repeated ones.
        (0..200)
            .map(|i| format!(
                r#"<stop offset="{}" stop-color="red"/>"#,
                f64::from(i) / 200.0
            ))
            .collect::<String>(),
        r#"<rect width="200" height="100" fill="url(#g)"/>"#.repeat(500)
    );
    refused(&body, "too long to draw");
}

#[test]
fn a_wide_line_of_tiny_dashes_is_refused() {
    let body = r#"<path fill="none" stroke="red" stroke-width="600" stroke-dasharray="0.05"
        d="M0 0L200 100L0 100L200 0L0 0L200 100L0 100L200 0"/>"#;
    refused(body, "too long to draw");
}

#[test]
fn style_sheet_selectors_that_search_for_ever_are_refused() {
    let selector = "z * * * * * * rect{fill:red}";
    let body = format!(
        "<style>{selector}</style>{}{SQUARE}{}",
        "<g>".repeat(30),
        "</g>".repeat(30)
    );
    refused(&body, "style sheet");

    // Every declaration is copied to every element it matches.
    let body = format!(
        "<style>{}{{{}}}</style>{}",
        "rect,".repeat(2_000) + "rect",
        "a:1;".repeat(400),
        SQUARE.repeat(200)
    );
    refused(&body, "style sheet");
}

/// Each of these hides a rule from a reader that does not split a sheet the way the parser does.
#[test]
fn a_style_sheet_that_can_be_read_two_ways_is_refused() {
    let mask = r#"<mask id="m"><rect width="9" height="9" fill="white"/></mask>
        <mask id="d"><rect class="x" width="9" height="9"/></mask>"#;
    for sheet in [
        "@ .x{mask:url(#m)}",
        "@- .x{mask:url(#m)}",
        r#"rect{a:x(")");} .n{y:";mask:url(#m);z:"}"#,
        "rect{a:b /*}*/} .x{mask:url(#m)}",
        r"rect{a:\} .x{mask:url(#m)}",
    ] {
        refused(
            &format!("<style>{sheet}</style>{mask}{SQUARE}"),
            "style sheet",
        );
    }
}

#[test]
fn a_style_sheet_with_comments_and_at_rules_still_imports() {
    imports(&svg(
        r#"<style>@charset "utf-8"; /* by hand */ @media (prefers-color-scheme: dark) { .a{fill:#fff} }
        .a:hover, g > .a { fill: red }</style><g><rect class="a" width="200" height="100"/></g>"#,
    ));
}

#[test]
fn text_references_are_refused() {
    let body = r##"<text id="t">words</text><text><tref xlink:href="#t"/></text>"##;
    refused(body, "text references");
}

#[test]
fn a_tag_with_thousands_of_attributes_is_refused_before_parsing() {
    let attributes: String = (0..5_000).map(|i| format!(r#" a{i}="""#)).collect();
    refused(&format!("<rect{attributes}/>"), "attributes");
}

#[test]
fn an_export_from_inkscape_illustrator_or_figma_with_a_clip_path_imports() {
    let inkscape = r##"<?xml version="1.0" encoding="UTF-8" standalone="no"?>
<!-- Created with Inkscape (http://www.inkscape.org/) -->
<svg width="210mm" height="210mm" viewBox="0 0 210 210" version="1.1" id="svg5"
   inkscape:version="1.2" xmlns:inkscape="http://www.inkscape.org/namespaces/inkscape"
   xmlns:sodipodi="http://sodipodi.sourceforge.net/DTD/sodipodi-0.0.dtd"
   xmlns:xlink="http://www.w3.org/1999/xlink" xmlns="http://www.w3.org/2000/svg">
  <sodipodi:namedview id="namedview7" pagecolor="#ffffff" inkscape:zoom="0.7"/>
  <defs id="defs2">
    <inkscape:path-effect effect="fillet_chamfer" id="path-effect1" nodesatellites_param="LONG"/>
    <clipPath clipPathUnits="userSpaceOnUse" id="clipPath945">
      <circle style="fill:#000000;stroke:none" id="circle947" cx="105" cy="105" r="80"/>
    </clipPath>
    <linearGradient inkscape:collect="always" id="linearGradient1">
      <stop style="stop-color:#ff0000;stop-opacity:1;" offset="0" id="stop1"/>
      <stop style="stop-color:#0000ff;" offset="1" id="stop2"/>
    </linearGradient>
    <linearGradient xlink:href="#linearGradient1" id="linearGradient2" x1="20" y1="20"
       x2="190" y2="190" gradientUnits="userSpaceOnUse"/>
  </defs>
  <g inkscape:label="Layer 1" inkscape:groupmode="layer" id="layer1">
    <rect style="fill:url(#linearGradient2);stroke-width:0.26;filter:none" id="rect1"
       width="170" height="170" x="20" y="20" clip-path="url(#clipPath945)"/>
  </g>
</svg>"##;
    let illustrator = r##"<?xml version="1.0" encoding="utf-8"?>
<!-- Generator: Adobe Illustrator 27.0.0, SVG Export Plug-In . SVG Version: 6.00 Build 0)  -->
<svg version="1.1" id="Layer_1" xmlns="http://www.w3.org/2000/svg"
	 xmlns:xlink="http://www.w3.org/1999/xlink" x="0px" y="0px" viewBox="0 0 200 200"
	 style="enable-background:new 0 0 200 200;" xml:space="preserve">
<style type="text/css">
	.st0{clip-path:url(#SVGID_00000002_);}
	.st1{fill:#231F20;font-family:'MyriadPro-Regular';}
</style>
<g>
	<g>
		<defs>
			<rect id="SVGID_1_" x="20" y="20" width="160" height="160"/>
		</defs>
		<clipPath id="SVGID_00000002_">
			<use xlink:href="#SVGID_1_"  style="overflow:visible;"/>
		</clipPath>
		<g class="st0">
			<circle class="st1" cx="100" cy="100" r="100"/>
		</g>
	</g>
</g>
</svg>"##;
    let figma = r##"<svg width="200" height="200" viewBox="0 0 200 200" fill="none" xmlns="http://www.w3.org/2000/svg">
<g clip-path="url(#clip0_1_2)">
<rect width="200" height="200" fill="white"/>
<mask id="mask0_1_2" style="mask-type:alpha" maskUnits="userSpaceOnUse" x="0" y="0" width="200" height="200">
<circle cx="100" cy="100" r="90" fill="#D9D9D9"/>
</mask>
<g mask="url(#mask0_1_2)">
<path d="M20 20H180V180H20Z" fill="#0D99FF"/>
</g>
</g>
<defs>
<clipPath id="clip0_1_2">
<rect width="200" height="200" fill="white"/>
</clipPath>
</defs>
</svg>"##;
    // Inkscape's own settings can be long, and are not read.
    let inkscape = inkscape.replace("LONG", &"F,0,0,1,0,0,0,1 @ ".repeat(200));
    for export in [inkscape.as_str(), illustrator, figma] {
        imports(export.as_bytes());
    }
}
