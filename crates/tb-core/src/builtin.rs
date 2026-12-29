//! The built-in themes and templates, with the values of the approved preview.
//! They can never be changed or deleted (BR-set-05).

use std::sync::LazyLock;

use crate::color::{ColorRole, Rgb};
use crate::id::{ArtId, PieceId, TemplateId, ThemeId};
use crate::template::{
    ArtColor, ArtSource, BoxLine, Charset, Field, Layout, LineStyle, LineValue, Piece, PieceKind,
    Template, TextAlign, TextBox,
};
use crate::theme::{CursorShape, CursorStyle, Theme, ThemeColors};

/// The theme and the template of new settings, which also stand in for one that is gone.
pub const DEFAULT_THEME: &str = "midnight";
pub const DEFAULT_TEMPLATE: &str = "center-top";

pub fn default_theme() -> &'static Theme {
    let found = themes().iter().find(|t| t.id.as_str() == DEFAULT_THEME);
    found.expect("the default theme is built in")
}

pub fn default_template() -> &'static Template {
    let found = templates()
        .iter()
        .find(|t| t.id.as_str() == DEFAULT_TEMPLATE);
    found.expect("the default template is built in")
}

/// Daylight, Midnight, Organic, Mars, Forest.
pub fn themes() -> &'static [Theme] {
    static THEMES: LazyLock<Vec<Theme>> = LazyLock::new(build_themes);
    &THEMES
}

/// Art left, Art right, Above centred, Rounded box, Wide banner, Symbols and 3 boxes.
pub fn templates() -> &'static [Template] {
    static TEMPLATES: LazyLock<Vec<Template>> = LazyLock::new(build_templates);
    &TEMPLATES
}

fn build_themes() -> Vec<Theme> {
    vec![
        Theme {
            id: ThemeId::new("daylight"),
            name: "Daylight".into(),
            description: "warm paper, blue accent".into(),
            colors: ThemeColors {
                background: Rgb::hex(0xf7f5ef),
                surface: Rgb::hex(0xebe8df),
                surface_high: Rgb::hex(0xdfdbcf),
                text: Rgb::hex(0x23211d),
                dim: Rgb::hex(0x5a564c),
                faint: Rgb::hex(0xb3aea0),
                accent: Rgb::hex(0x0b5f9e),
                accent_text: Rgb::hex(0xffffff),
                cursor: Rgb::hex(0x0b5f9e),
                selection: Rgb::hex(0xc3d4dd),
                settings_accent: Rgb::hex(0x6cb8f0),
                ansi: [
                    Rgb::hex(0x23211d),
                    Rgb::hex(0xa8281f),
                    Rgb::hex(0x1d6a30),
                    Rgb::hex(0x77500a),
                    Rgb::hex(0x0b57a3),
                    Rgb::hex(0x82297e),
                    Rgb::hex(0x0b6270),
                    Rgb::hex(0xdfdbcf),
                    Rgb::hex(0x5a564c),
                    Rgb::hex(0x831f18),
                    Rgb::hex(0x175325),
                    Rgb::hex(0x5d3e08),
                    Rgb::hex(0x09447f),
                    Rgb::hex(0x652062),
                    Rgb::hex(0x094c57),
                    Rgb::hex(0x000000),
                ],
            },
            template: TemplateId::new("side-left"),
            art: ArtId::new("daylight-sun"),
            cursor: CursorStyle {
                shape: CursorShape::Bar,
                blink: true,
                glide: true,
                trail: false,
            },
        },
        Theme {
            id: ThemeId::new("midnight"),
            name: "Midnight".into(),
            description: "neutral black, soft grey, green accents".into(),
            colors: ThemeColors {
                background: Rgb::hex(0x0b0b0b),
                surface: Rgb::hex(0x151515),
                surface_high: Rgb::hex(0x212121),
                text: Rgb::hex(0xd4d4d4),
                dim: Rgb::hex(0x8e8e8e),
                faint: Rgb::hex(0x454545),
                accent: Rgb::hex(0x9bd48b),
                accent_text: Rgb::hex(0x0b0b0b),
                cursor: Rgb::hex(0xd4d4d4),
                selection: Rgb::hex(0x364731),
                settings_accent: Rgb::hex(0x9bd48b),
                ansi: [
                    Rgb::hex(0x212121),
                    Rgb::hex(0xe87c7c),
                    Rgb::hex(0x8fcf7e),
                    Rgb::hex(0xe0c060),
                    Rgb::hex(0x82a4cc),
                    Rgb::hex(0xc49ac4),
                    Rgb::hex(0x7fc4c0),
                    Rgb::hex(0xd4d4d4),
                    Rgb::hex(0x8e8e8e),
                    Rgb::hex(0xed9999),
                    Rgb::hex(0xa8da9a),
                    Rgb::hex(0xe7ce83),
                    Rgb::hex(0x9eb8d7),
                    Rgb::hex(0xd1b0d1),
                    Rgb::hex(0x9bd1ce),
                    Rgb::hex(0xffffff),
                ],
            },
            template: TemplateId::new("center-top"),
            art: ArtId::new("midnight-moon"),
            cursor: CursorStyle {
                shape: CursorShape::Block,
                blink: true,
                glide: true,
                trail: true,
            },
        },
        Theme {
            id: ThemeId::new("organic"),
            name: "Organic".into(),
            description: "cream, olive, clay".into(),
            colors: ThemeColors {
                background: Rgb::hex(0xf2ebd8),
                surface: Rgb::hex(0xe7dec5),
                surface_high: Rgb::hex(0xdacfae),
                text: Rgb::hex(0x2b2819),
                dim: Rgb::hex(0x575032),
                faint: Rgb::hex(0xbaac84),
                accent: Rgb::hex(0x4a5a14),
                accent_text: Rgb::hex(0xfffaf0),
                cursor: Rgb::hex(0xa8412a),
                selection: Rgb::hex(0xcdcbad),
                settings_accent: Rgb::hex(0xb9cc5e),
                ansi: [
                    Rgb::hex(0x2b2819),
                    Rgb::hex(0x90321f),
                    Rgb::hex(0x38661a),
                    Rgb::hex(0x735204),
                    Rgb::hex(0x2b5675),
                    Rgb::hex(0x7e3d5b),
                    Rgb::hex(0x1b655d),
                    Rgb::hex(0xdacfae),
                    Rgb::hex(0x575032),
                    Rgb::hex(0x702718),
                    Rgb::hex(0x2c5014),
                    Rgb::hex(0x5a4003),
                    Rgb::hex(0x22435b),
                    Rgb::hex(0x623047),
                    Rgb::hex(0x154f49),
                    Rgb::hex(0x000000),
                ],
            },
            template: TemplateId::new("boxed"),
            art: ArtId::new("organic-leaf"),
            cursor: CursorStyle {
                shape: CursorShape::Underline,
                blink: true,
                glide: true,
                trail: false,
            },
        },
        Theme {
            id: ThemeId::new("mars"),
            name: "Mars".into(),
            description: "dark rust, sand, orange".into(),
            colors: ThemeColors {
                background: Rgb::hex(0x150a06),
                surface: Rgb::hex(0x1f100a),
                surface_high: Rgb::hex(0x2c1810),
                text: Rgb::hex(0xe8d6bb),
                dim: Rgb::hex(0xb8997a),
                faint: Rgb::hex(0x553322),
                accent: Rgb::hex(0xff8f45),
                accent_text: Rgb::hex(0x150a06),
                cursor: Rgb::hex(0xff8f45),
                selection: Rgb::hex(0x5b3219),
                settings_accent: Rgb::hex(0xff8f45),
                ansi: [
                    Rgb::hex(0x2c1810),
                    Rgb::hex(0xff8c7a),
                    Rgb::hex(0xb9d77a),
                    Rgb::hex(0xf5c76b),
                    Rgb::hex(0x8fc2e8),
                    Rgb::hex(0xe7a0c0),
                    Rgb::hex(0x7fd6c8),
                    Rgb::hex(0xe8d6bb),
                    Rgb::hex(0xb8997a),
                    Rgb::hex(0xffa597),
                    Rgb::hex(0xc8e097),
                    Rgb::hex(0xf7d38c),
                    Rgb::hex(0xa8cfed),
                    Rgb::hex(0xecb5ce),
                    Rgb::hex(0x9bdfd4),
                    Rgb::hex(0xffffff),
                ],
            },
            template: TemplateId::new("wide-banner"),
            art: ArtId::new("mars-planet"),
            cursor: CursorStyle {
                shape: CursorShape::Block,
                blink: false,
                glide: false,
                trail: false,
            },
        },
        Theme {
            id: ThemeId::new("forest"),
            name: "Forest".into(),
            description: "deep green, moss, amber".into(),
            colors: ThemeColors {
                background: Rgb::hex(0x09130c),
                surface: Rgb::hex(0x0f1e14),
                surface_high: Rgb::hex(0x172c1d),
                text: Rgb::hex(0xd9e4cf),
                dim: Rgb::hex(0x9ab18e),
                faint: Rgb::hex(0x32503b),
                accent: Rgb::hex(0xf2b73f),
                accent_text: Rgb::hex(0x09130c),
                cursor: Rgb::hex(0xf2b73f),
                selection: Rgb::hex(0x4f441b),
                settings_accent: Rgb::hex(0xf2b73f),
                ansi: [
                    Rgb::hex(0x172c1d),
                    Rgb::hex(0xff9a86),
                    Rgb::hex(0x9bd77a),
                    Rgb::hex(0xf2d27a),
                    Rgb::hex(0x8fc4e6),
                    Rgb::hex(0xd9a6d9),
                    Rgb::hex(0x7fd8c0),
                    Rgb::hex(0xd9e4cf),
                    Rgb::hex(0x9ab18e),
                    Rgb::hex(0xffb0a1),
                    Rgb::hex(0xb1e097),
                    Rgb::hex(0xf5dc97),
                    Rgb::hex(0xa8d1ec),
                    Rgb::hex(0xe1bae1),
                    Rgb::hex(0x9be1ce),
                    Rgb::hex(0xffffff),
                ],
            },
            template: TemplateId::new("side-right"),
            art: ArtId::new("forest-pine"),
            cursor: CursorStyle {
                shape: CursorShape::Slanted,
                blink: true,
                glide: true,
                trail: true,
            },
        },
    ]
}

/// The theme's own art.
fn theme_art() -> Piece {
    art_piece(ArtSource::Theme, ArtColor::Theme, (0, 0), (36, 14))
}

fn art_piece(source: ArtSource, color: ArtColor, at: (u16, u16), size: (u16, u16)) -> Piece {
    Piece {
        id: PieceId::new("art"),
        visible: true,
        x: at.0,
        y: at.1,
        width: size.0,
        height: size.1,
        kind: PieceKind::Art {
            source,
            charset: Charset::Ascii,
            color,
        },
    }
}

fn box_piece(id: &str, at: (u16, u16), width: u16, text: TextBox) -> Piece {
    Piece {
        id: PieceId::new(id),
        visible: true,
        x: at.0,
        y: at.1,
        width,
        height: 0,
        kind: PieceKind::Text(text),
    }
}

fn line(label: &str, field: Field) -> BoxLine {
    BoxLine {
        label: label.into(),
        value: LineValue::Field(field),
    }
}

/// App name, then OS, shell and window size.
fn info() -> TextBox {
    TextBox {
        lines: vec![
            line("", Field::App),
            line("OS", Field::Os),
            line("Shell", Field::Shell),
            line("Window", Field::TerminalSize),
        ],
        ..TextBox::default()
    }
}

fn titled(title: &str, color: ColorRole, lines: Vec<BoxLine>) -> TextBox {
    TextBox {
        title: title.into(),
        border: LineStyle::Thin,
        border_color: color,
        title_color: color,
        label_color: color,
        lines,
        ..TextBox::default()
    }
}

fn template(id: &str, name: &str, pieces: Vec<Piece>) -> Template {
    Template {
        id: TemplateId::new(id),
        name: name.into(),
        layout: Layout::default(),
        pieces,
    }
}

fn build_templates() -> Vec<Template> {
    vec![
        template(
            "side-left",
            "Art left",
            vec![theme_art(), box_piece("info", (40, 3), 60, info())],
        ),
        template(
            "side-right",
            "Art right",
            vec![
                box_piece("info", (0, 3), 50, info()),
                Piece {
                    x: 54,
                    ..theme_art()
                },
            ],
        ),
        template(
            "center-top",
            "Above, centred",
            vec![
                art_piece(ArtSource::Theme, ArtColor::Theme, (34, 0), (44, 13)),
                box_piece(
                    "info",
                    (28, 14),
                    56,
                    TextBox {
                        align: TextAlign::Center,
                        ..info()
                    },
                ),
            ],
        ),
        template(
            "boxed",
            "Rounded box",
            vec![
                art_piece(ArtSource::Theme, ArtColor::Theme, (0, 0), (28, 15)),
                box_piece(
                    "info",
                    (32, 0),
                    60,
                    TextBox {
                        border: LineStyle::Rounded,
                        ..info()
                    },
                ),
            ],
        ),
        template(
            "wide-banner",
            "Wide banner",
            vec![
                art_piece(ArtSource::Theme, ArtColor::Theme, (0, 0), (64, 14)),
                box_piece("info", (0, 15), 112, info()),
            ],
        ),
        template(
            "sym-boxes",
            "Symbols and 3 boxes",
            vec![
                art_piece(
                    ArtSource::Piece(ArtId::new("temple-small")),
                    ArtColor::Role(ColorRole::Accent),
                    (0, 0),
                    (38, 17),
                ),
                box_piece(
                    "hardware",
                    (42, 0),
                    46,
                    titled(
                        "Hardware",
                        ColorRole::Blue,
                        vec![
                            line("Host", Field::Host),
                            line("CPU", Field::Cpu),
                            line("GPU", Field::Gpu),
                            line("Memory", Field::Memory),
                            line("Disk", Field::Disk),
                        ],
                    ),
                ),
                box_piece(
                    "software",
                    (42, 7),
                    46,
                    titled(
                        "Software",
                        ColorRole::Magenta,
                        vec![
                            line("OS", Field::Os),
                            line("Kernel", Field::Kernel),
                            line("Shell", Field::Shell),
                            line("Theme", Field::ThemeName),
                        ],
                    ),
                ),
                box_piece(
                    "session",
                    (42, 13),
                    46,
                    titled(
                        "Session",
                        ColorRole::Green,
                        vec![
                            line("Uptime", Field::Uptime),
                            line("Load", Field::Load),
                            line("Processes", Field::Processes),
                            line("Terminal", Field::TerminalSize),
                            line("", Field::ColorDots),
                        ],
                    ),
                ),
            ],
        ),
    ]
}
