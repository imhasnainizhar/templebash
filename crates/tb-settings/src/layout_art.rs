//! Picking the art of a piece: a list of names and a small drawing of the chosen one.

use egui::{Sense, Stroke, StrokeKind, Ui, vec2};
use tb_core::art::{self, ArtSize, TextArt};
use tb_core::id::{ArtId, TemplateId};
use tb_core::settings::Settings;
use tb_core::template::{ArtColor, ArtSource, Charset, Layout, Piece, PieceKind, Template};

use crate::kit::{self, color};
use crate::{layout_screen as screen, themes};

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
    let alone = Template {
        id: TemplateId::new("drawing"),
        name: String::new(),
        layout: Layout {
            stack_when_small: false,
            ..Layout::default()
        },
        pieces: vec![Piece {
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
            },
        }],
    };
    let canvas = screen::compose(&alone, settings, art.columns);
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

/// The art to use instead of `source`, when another one was picked.
pub fn art_picker(ui: &mut Ui, settings: &Settings, source: &ArtSource) -> Option<ArtSource> {
    let mut picked = None;
    // A third of the window, from six rows to twelve. The minimum is set too: inside the page's
    // own scroll area the list otherwise keeps only egui's least height, two and a half rows.
    let height = (ui.ctx().content_rect().height() / 3.0).clamp(160.0, 320.0);
    egui::ScrollArea::vertical()
        .id_salt("art list")
        .min_scrolled_height(height)
        .max_height(height)
        .show(ui, |ui| {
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
            for art in screen::all_art(settings) {
                let label = format!(
                    "{} ({}, {}×{})",
                    art.name,
                    size_name(art.size),
                    art.columns,
                    art.rows
                );
                entry(ui, ArtSource::Piece(art.id.clone()), label);
            }
        });
    if let Some(art) = screen::art_of(settings, source) {
        drawing(ui, settings, art);
    }
    picked
}
