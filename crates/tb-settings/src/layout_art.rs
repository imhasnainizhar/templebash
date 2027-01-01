//! Picking the art of a piece: a list of names and a small drawing of the chosen one.

use egui::{Sense, Stroke, StrokeKind, Ui, vec2};
use tb_core::art::{self, ArtSize, TextArt};
use tb_core::id::{ArtId, TemplateId};
use tb_core::settings::Settings;
use tb_core::template::{
    Anchor, ArtColor, ArtFrame, ArtSource, Charset, Crop, Layout, LineStyle, MAX_WIDEST, Piece,
    PieceKind, Template,
};

use crate::art_filter::Filter;
use crate::kit::{self, Typing, color};
use crate::layout::number;
use crate::scrollbar;
use crate::{SettingsUi, layout_screen as screen, themes, window};

/// The frame of a picture: its border, its title and their colours. A border of none takes the
/// frame away.
pub fn frame_fields(ui: &mut Ui, page: &mut SettingsUi, frame: &mut Option<ArtFrame>) {
    let mut border = frame.as_ref().map_or(LineStyle::None, |f| f.border);
    kit::row(ui, "Frame", |ui| {
        kit::select::<LineStyle>(ui, "Picture frame", &mut border, &window::LINES);
    });
    match (frame.as_mut(), border) {
        (Some(_), LineStyle::None) => *frame = None,
        (Some(f), border) => f.border = border,
        (None, LineStyle::None) => {}
        (None, border) => {
            *frame = Some(ArtFrame {
                border,
                ..ArtFrame::default()
            });
        }
    }
    let Some(frame) = frame else {
        return;
    };
    kit::row(ui, "Title", |ui| {
        let width = ui.available_width().clamp(80.0, 200.0) - 16.0;
        if let Some(title) = page.typing.field(ui, "Frame title", &frame.title, width) {
            frame.title = title;
        }
    });
    for (label, role) in [
        ("Frame", &mut frame.border_color),
        ("Frame title", &mut frame.title_color),
    ] {
        kit::row(ui, &format!("{label} colour"), |ui| {
            kit::select(ui, &format!("{label} colour"), role, &window::ROLES);
        });
    }
}

/// How far a picture of `width` columns grows in a window wider than its size is designed for.
pub fn widest_fields(ui: &mut Ui, widest: &mut Option<u16>, width: u16) {
    kit::row(ui, "In a wide window", |ui| {
        if kit::choice(ui, widest.is_none(), "Automatic").clicked() {
            *widest = None;
        }
        if kit::choice(ui, widest.is_some(), "Up to a width").clicked() && widest.is_none() {
            *widest = Some(width);
        }
    });
    if let Some(columns) = widest {
        ui.horizontal_wrapped(|ui| {
            number(
                ui,
                "Widest",
                columns,
                tb_core::template::ArtSize::MIN_COLUMNS..=MAX_WIDEST,
                true,
            );
        });
    }
    kit::hint(
        ui,
        "For a size that fills the window. Automatic takes a detailed picture to the edge and keeps \
         a simple one, such as the planet, as it is. Widest sets the most columns by hand: the \
         width of the picture keeps it at that.",
    );
}

/// The name of a library subject: the id of a piece without the size it ends with.
fn subject(id: &ArtId) -> &str {
    let id = id.as_str();
    ["-small", "-large", "-full"]
        .iter()
        .find_map(|end| id.strip_suffix(end))
        .unwrap_or(id)
}

/// The user's picture `id` in all its sizes: the pieces that fall back to one another. Its ids do
/// not say which belong together, since `cat small` is the id of another picture, not a size of
/// `cat`.
fn chain<'a>(own: &'a [TextArt], id: &ArtId) -> Vec<&'a TextArt> {
    let find = |id: &ArtId| own.iter().find(|a| &a.id == id);
    let mut widest = find(id);
    // The counts are for a settings file edited into a circle.
    for _ in 0..own.len() {
        let wider = widest.and_then(|w| own.iter().find(|a| a.fallback.as_ref() == Some(&w.id)));
        widest = wider.or(widest);
    }
    let next = |a: &&'a TextArt| a.fallback.as_ref().and_then(find);
    let mut all: Vec<&TextArt> = Vec::new();
    for art in std::iter::successors(widest, next) {
        if all.iter().any(|a| a.id == art.id) {
            break;
        }
        all.push(art);
    }
    all
}

/// The sizes `art` is drawn in, the smallest first.
pub fn sizes<'a>(settings: &'a Settings, art: &TextArt) -> Vec<&'a TextArt> {
    let own = &settings.own_art;
    let mut all = if own.iter().any(|a| a.id == art.id) {
        chain(own, &art.id)
    } else {
        art::library()
            .iter()
            .filter(|a| subject(&a.id) == subject(&art.id))
            .collect()
    };
    all.sort_by_key(|a| a.columns);
    all
}

fn size_name(size: ArtSize) -> &'static str {
    match size {
        ArtSize::Small => "small",
        ArtSize::Large => "large",
        ArtSize::Full => "full",
    }
}

/// A drawing of `art` alone, no wider than the room there is.
pub fn drawing(ui: &mut Ui, settings: &Settings, art: &TextArt) {
    let theme = themes::current(settings);
    let alone = Template::new(
        TemplateId::new("drawing"),
        String::new(),
        Layout {
            stack_when_small: false,
            anchor: Anchor::Spread,
            ..Layout::default()
        },
        vec![Piece {
            id: tb_core::id::PieceId::new("art"),
            visible: true,
            x: 0,
            y: 0,
            width: art.columns,
            height: art.rows,
            kind: PieceKind::Art {
                source: ArtSource::Piece(art.id.clone()),
                charset: Charset::Ascii,
                color: ArtColor::Theme,
                crop: Crop::default(),
                size: None,
                frame: None,
                widest: None,
            },
        }],
    );
    let canvas = screen::compose_now(ui, &alone, settings, art.columns);
    let width = ((ui.available_width() - 16.0) / f32::from(art.columns)).clamp(1.5, 5.0);
    let (_, height) = screen::font(ui.painter(), width);
    let size = vec2(ui.available_width(), f32::from(art.rows) * height + 12.0);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    painter.rect(
        rect,
        0.0,
        color(theme.colors.background),
        Stroke::new(1.0, kit::LINE),
        StrokeKind::Inside,
    );
    let at = rect.min + vec2(8.0, 6.0);
    screen::paint(&painter, at, &canvas, vec2(width, height), theme);
}

/// The art to use instead of `source`, when another one was picked. `filter` narrows the list.
pub fn art_picker(
    ui: &mut Ui,
    settings: &Settings,
    source: &ArtSource,
    filter: &mut Filter,
    typing: &mut Typing,
) -> Option<ArtSource> {
    let mut picked = None;
    filter.show_small(ui, typing);
    let all = screen::all_art(settings).count();
    let found: Vec<&TextArt> = screen::all_art(settings)
        .filter(|art| filter.takes(art))
        .collect();
    let count = match found.len() {
        0 => "No picture matches.".to_owned(),
        some if some == all => format!("{all} pictures"),
        some => format!("{some} of {all} pictures"),
    };
    kit::hint(ui, &count);
    // A third of the window, from six rows to twelve. The minimum is set too: inside the page's
    // own scroll area the list otherwise keeps only egui's least height, two and a half rows.
    let height = (ui.ctx().content_rect().height() / 3.0).clamp(160.0, 320.0);
    let area = egui::ScrollArea::vertical()
        .id_salt("art list")
        .min_scrolled_height(height)
        .max_height(height);
    scrollbar::show(ui, area, |ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        let mut entry = |ui: &mut Ui, value: ArtSource, label: String| {
            let chosen = &value == source;
            let response = ui.selectable_label(chosen, label);
            kit::ring(ui, &response);
            if response.clicked() && !chosen {
                picked = Some(value);
            }
        };
        entry(ui, ArtSource::Theme, "Follow the theme".into());
        for art in found {
            let label = format!(
                "{} ({}, {}×{}{})",
                art.name,
                size_name(art.size),
                art.columns,
                art.rows,
                if art.moves() { ", moving" } else { "" }
            );
            entry(ui, ArtSource::Piece(art.id.clone()), label);
        }
    });
    if let Some(art) = screen::art_of(settings, source) {
        drawing(ui, settings, art);
    }
    picked
}
