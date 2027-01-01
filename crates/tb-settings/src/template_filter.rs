//! What each template is like, and narrowing the Templates page by it (BH-set-11).

use egui::Ui;
use tb_core::settings::Settings;
use tb_core::start;
use tb_core::template::{ArtFrame, ArtSize, ArtSource, LineStyle, PieceKind, Template};

use crate::kit::{self, Typing};
use crate::{art_filter, layout_screen as screen, themes};

/// A picture wider than this many columns is big art.
const BIG_ART: u16 = 40;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    Minimal,
    Cards,
    Filled,
    BigArt,
}

const STYLES: [(Option<Style>, &str); 5] = [
    (None, "All styles"),
    (Some(Style::Minimal), "Minimal"),
    (Some(Style::Cards), "Cards"),
    (Some(Style::Filled), "Filled"),
    (Some(Style::BigArt), "Big art"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    BuiltIn,
    Yours,
}

const KINDS: [(Option<Kind>, &str); 3] = [
    (None, "All kinds"),
    (Some(Kind::BuiltIn), "Built in"),
    (Some(Kind::Yours), "Yours"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Motion {
    Moving,
    Still,
}

const MOTIONS: [(Option<Motion>, &str); 3] = [
    (None, "All motion"),
    (Some(Motion::Moving), "Moving"),
    (Some(Motion::Still), "Still"),
];

/// Read from the template itself: the wide size for the style, every size for the motion.
#[derive(Debug)]
pub struct Facts {
    kind: Kind,
    styles: Vec<Style>,
    motion: Motion,
    /// Everything the search finds the template by.
    said: String,
}

impl Facts {
    pub fn of(template: &Template, settings: &Settings) -> Self {
        let theme_art = &themes::current(settings).art;
        let mut widest = 0;
        let mut boxes = 0;
        let mut said = vec![template.name.as_str(), template.note.as_str()];
        for piece in template.pieces.iter().filter(|piece| piece.visible) {
            match &piece.kind {
                PieceKind::Art {
                    source,
                    crop,
                    size,
                    frame,
                    ..
                } => {
                    boxes += usize::from(frame.as_ref().is_some_and(ArtFrame::is_drawn));
                    let id = match source {
                        ArtSource::Theme => theme_art,
                        ArtSource::Piece(id) => id,
                    };
                    let Some(art) = screen::find_art(settings, id) else {
                        continue;
                    };
                    let cells = size.map_or(art.cells(), |size| {
                        ArtSize::new(size.columns, size.rows).cells()
                    });
                    widest = widest.max(crop.of(cells).cols);
                    said.push(&art.name);
                }
                PieceKind::Text(text) => boxes += usize::from(text.border != LineStyle::None),
            }
        }
        let styles = styles(widest, boxes);
        let motion = match start::pace(template, theme_art, &settings.own_art) {
            Some(_) => Motion::Moving,
            None => Motion::Still,
        };
        said.extend(styles.iter().filter_map(|&style| label_of(&STYLES, style)));
        said.extend(label_of(&MOTIONS, motion));
        let kind = if screen::is_builtin(template) {
            Kind::BuiltIn
        } else {
            Kind::Yours
        };
        said.extend(label_of(&KINDS, kind));
        Self {
            kind,
            said: said.join("\n"),
            styles,
            motion,
        }
    }

    /// What the card says of the template, as in "Filled · Big art · Still".
    pub fn tags(&self) -> String {
        let styles = self.styles.iter();
        let styles = styles.filter_map(|&style| label_of(&STYLES, style));
        let all = styles.chain(label_of(&MOTIONS, self.motion));
        all.collect::<Vec<_>>().join(" · ")
    }
}

fn label_of<T: Copy + PartialEq>(
    all: &[(Option<T>, &'static str)],
    value: T,
) -> Option<&'static str> {
    let found = all.iter().find(|(each, _)| *each == Some(value));
    found.map(|(_, label)| *label)
}

/// The search and the choices of the Templates page.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Filter {
    find: String,
    kind: Option<Kind>,
    style: Option<Style>,
    motion: Option<Motion>,
}

impl Filter {
    pub fn takes(&self, facts: &Facts) -> bool {
        self.kind.is_none_or(|kind| kind == facts.kind)
            && self.style.is_none_or(|style| facts.styles.contains(&style))
            && self.motion.is_none_or(|motion| motion == facts.motion)
            && art_filter::has_words(&facts.said, &self.find)
    }

    /// Something is searched for or chosen.
    fn narrows(&self) -> bool {
        *self != Self::default()
    }

    pub fn show(&mut self, ui: &mut Ui, typing: &mut Typing) {
        kit::row(ui, "Find", |ui| {
            let width = (ui.available_width() - 96.0).clamp(80.0, 300.0);
            let hint = "name, note or picture";
            let typed = typing.hinted_field(ui, "Find a template", hint, &self.find, width);
            if let Some(find) = typed {
                self.find = find;
            }
            if self.narrows() && kit::button(ui, "Clear filters").clicked() {
                *self = Self::default();
            }
        });
        kit::row(ui, "Kind", |ui| choices(ui, &mut self.kind, &KINDS));
        kit::row(ui, "Style", |ui| choices(ui, &mut self.style, &STYLES));
        kit::row(ui, "Motion", |ui| choices(ui, &mut self.motion, &MOTIONS));
    }

    /// Said where the list is when nothing is left in it.
    pub fn empty(&mut self, ui: &mut Ui, none_are_yours: bool) {
        let find = self.find.trim();
        let text = if find.is_empty() {
            "No template matches these filters.".to_owned()
        } else {
            format!("No template matches \"{find}\".")
        };
        ui.vertical_centered(|ui| {
            ui.label(egui::RichText::new(text).size(14.0));
            if self.kind == Some(Kind::Yours) && none_are_yours {
                kit::hint(ui, "Duplicate a built-in template to make one of yours.");
            }
            if kit::button(ui, "Clear filters").clicked() {
                *self = Self::default();
            }
        });
    }
}

fn choices<T: Copy + PartialEq>(ui: &mut Ui, value: &mut T, all: &[(T, &str)]) {
    for &(each, label) in all {
        if kit::choice(ui, *value == each, label).clicked() {
            *value = each;
        }
    }
}

/// The line under the filters.
pub fn count(found: usize, all: usize) -> String {
    if found == all {
        format!("{all} templates")
    } else {
        format!("{found} of {all} templates")
    }
}

/// Big art is neither minimal nor cards, but can be filled.
fn styles(widest: u16, boxes: usize) -> Vec<Style> {
    let big = widest > BIG_ART;
    let by_boxes = match boxes {
        0 => (!big).then_some(Style::Minimal),
        1 | 2 => (!big).then_some(Style::Cards),
        _ => Some(Style::Filled),
    };
    by_boxes
        .into_iter()
        .chain(big.then_some(Style::BigArt))
        .collect()
}

#[cfg(test)]
mod tests {
    use tb_core::art::library;
    use tb_core::id::{ArtId, PieceId, TemplateId};
    use tb_core::template::{ArtFrame, Layout, Piece, TextBox};

    use super::*;

    fn piece(n: usize, kind: PieceKind) -> Piece {
        Piece {
            id: PieceId::new(format!("piece-{n}")),
            visible: true,
            x: 0,
            y: 0,
            width: 40,
            height: 0,
            kind,
        }
    }

    fn picture(source: ArtSource, columns: Option<u16>) -> PieceKind {
        PieceKind::Art {
            source,
            charset: Default::default(),
            color: Default::default(),
            crop: Default::default(),
            size: columns.map(|columns| ArtSize::new(columns, 12)),
            frame: None,
            widest: None,
        }
    }

    /// A picture `columns` wide, one plain text and `boxes` bordered boxes.
    fn pieces(columns: u16, boxes: usize) -> Vec<Piece> {
        let text = |border| {
            PieceKind::Text(TextBox {
                border,
                ..TextBox::default()
            })
        };
        let kinds = [
            picture(ArtSource::Theme, Some(columns)),
            text(LineStyle::None),
        ];
        let kinds = kinds
            .into_iter()
            .chain((0..boxes).map(|_| text(LineStyle::Thin)));
        kinds.enumerate().map(|(n, kind)| piece(n, kind)).collect()
    }

    fn tags(columns: u16, boxes: usize) -> String {
        of(pieces(columns, boxes))
    }

    fn of(pieces: Vec<Piece>) -> String {
        let template = Template::new(TemplateId::new("t"), "T", Layout::default(), pieces);
        Facts::of(&template, &Settings::default()).tags()
    }

    /// Bugs: a word of the name, note, picture or style is not searched, the order or capitals of
    /// the words matter, or one word that is there is enough.
    #[test]
    fn every_word_is_looked_for_in_the_name_note_pictures_and_style() {
        let art = library().first().expect("a picture");
        let kind = picture(ArtSource::Piece(art.id.clone()), Some(41));
        let mut template = Template::new(
            TemplateId::new("t"),
            "Harbour",
            Layout::default(),
            vec![piece(0, kind)],
        );
        template.note = "Gulls over the quay.".into();
        let facts = Facts::of(&template, &Settings::default());
        let takes = |find: &str| {
            let filter = Filter {
                find: find.into(),
                ..Filter::default()
            };
            filter.takes(&facts)
        };
        assert!(takes(""));
        assert!(takes(" QUAY harbour "));
        assert!(takes("big art gulls"));
        assert!(takes(&art.name));
        assert!(!takes("harbour zeppelin"));
    }

    /// Bugs: a border count or the width that makes art big is off by one, plain text counts as a
    /// box, or big art is still called minimal or cards.
    #[test]
    fn the_style_follows_the_boxes_and_the_widest_picture() {
        assert_eq!(tags(40, 0), "Minimal · Still");
        assert_eq!(tags(40, 1), "Cards · Still");
        assert_eq!(tags(40, 2), "Cards · Still");
        assert_eq!(tags(40, 3), "Filled · Still");
        assert_eq!(tags(41, 0), "Big art · Still");
        assert_eq!(tags(41, 2), "Big art · Still");
        assert_eq!(tags(41, 3), "Filled · Big art · Still");
    }

    /// Bugs: a built-in template is listed as yours or the other way round, or a choice widens
    /// what the words found.
    #[test]
    fn the_kind_narrows_what_the_words_found() {
        let own = Template::new(TemplateId::new("t"), "T", Layout::default(), Vec::new());
        let settings = Settings::default();
        let built_in = Facts::of(screen::current(&settings), &settings);
        let yours = Facts::of(&own, &settings);
        let chosen = |kind, find: &str| Filter {
            kind: Some(kind),
            find: find.into(),
            ..Filter::default()
        };
        assert!(chosen(Kind::Yours, "").takes(&yours));
        assert!(!chosen(Kind::Yours, "").takes(&built_in));
        assert!(chosen(Kind::BuiltIn, "").takes(&built_in));
        assert!(!chosen(Kind::BuiltIn, "").takes(&yours));
        assert!(!chosen(Kind::Yours, "zeppelin").takes(&yours));
    }

    /// Bug: the Style filter drops a template that is of two styles, or keeps one that is not of
    /// the chosen style.
    #[test]
    fn a_style_keeps_every_template_that_is_of_it() {
        let filled_and_big = Facts::of(
            &Template::new(TemplateId::new("t"), "T", Layout::default(), pieces(41, 3)),
            &Settings::default(),
        );
        let takes = |style| {
            let filter = Filter {
                style: Some(style),
                ..Filter::default()
            };
            filter.takes(&filled_and_big)
        };
        assert!(takes(Style::Filled));
        assert!(takes(Style::BigArt));
        assert!(!takes(Style::Minimal));
        assert!(!takes(Style::Cards));
    }

    /// Bugs: a template whose picture moves is listed as still, or the Motion filter keeps the
    /// wrong ones.
    #[test]
    fn motion_follows_the_pictures() {
        let found = |moves: bool| {
            let art = library().iter().find(|art| art.moves() == moves);
            let id: ArtId = art.expect("a picture").id.clone();
            let pieces = vec![piece(0, picture(ArtSource::Piece(id), None))];
            let template = Template::new(TemplateId::new("t"), "T", Layout::default(), pieces);
            Facts::of(&template, &Settings::default())
        };
        let takes = |motion, facts: &Facts| {
            let filter = Filter {
                motion: Some(motion),
                ..Filter::default()
            };
            filter.takes(facts)
        };
        assert!(takes(Motion::Moving, &found(true)));
        assert!(!takes(Motion::Still, &found(true)));
        assert!(takes(Motion::Still, &found(false)));
        assert!(!takes(Motion::Moving, &found(false)));
    }

    /// Bug: a picture with a border round it is called minimal, or a border of no line is
    /// counted.
    #[test]
    fn a_framed_picture_counts_as_a_bordered_box() {
        let framed = |border| {
            let mut kind = picture(ArtSource::Theme, Some(40));
            if let PieceKind::Art { frame, .. } = &mut kind {
                *frame = Some(ArtFrame {
                    border,
                    ..ArtFrame::default()
                });
            }
            of(vec![piece(0, kind)])
        };
        assert_eq!(framed(LineStyle::Thin), "Cards · Still");
        assert_eq!(framed(LineStyle::None), "Minimal · Still");
    }
}
