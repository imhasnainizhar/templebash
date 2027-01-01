//! What pictures do in a wide window, as set on the Layout page (BH-start-49, 50).

use tb_core::change::{Change, SizeEdit, TemplateEdit};
use tb_core::id::{PieceId, TemplateId};
use tb_core::settings::Settings;
use tb_core::template::{
    ArtColor, ArtSource, Charset, Crop, Layout, LayoutMode, Piece, PieceKind, SizeClass, Template,
    WideArt,
};
use tb_settings::egui::accesskit::{Action, ActionRequest, TreeUpdate};
use tb_settings::egui::{self, Event, Pos2, RawInput, Rect, vec2};
use tb_settings::{History, Request, Section, SettingsUi};

struct Page {
    context: egui::Context,
    ui: SettingsUi,
    settings: Settings,
}

impl Page {
    fn new(layout: Layout) -> Self {
        let art = Piece {
            id: PieceId::new("picture"),
            visible: true,
            x: 0,
            y: 0,
            width: 34,
            height: 12,
            kind: PieceKind::Art {
                source: ArtSource::Theme,
                charset: Charset::Ascii,
                color: ArtColor::Theme,
                crop: Crop::default(),
                size: None,
                frame: None,
                widest: None,
            },
        };
        let template = Template::new(TemplateId::new("mine"), "Mine", layout, vec![art]);
        let settings = Settings {
            template: template.id.clone(),
            own_templates: vec![template],
            ..Settings::default()
        };
        let context = egui::Context::default();
        context.enable_accesskit();
        let mut ui = SettingsUi::default();
        ui.open(Section::Layout);
        let mut page = Self {
            context,
            ui,
            settings,
        };
        for _ in 0..3 {
            page.frame(Vec::new());
        }
        page
    }

    fn frame(&mut self, events: Vec<Event>) -> (TreeUpdate, Vec<(SizeClass, SizeEdit)>) {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1100.0, 3000.0))),
            events,
            ..Default::default()
        };
        let mut edits = Vec::new();
        let mut output = self.context.run_ui(input, |root| {
            for request in self.ui.show(root, &self.settings, History::default()) {
                if let Request::Apply(Change::EditTemplate(_, TemplateEdit::At(size, edit))) =
                    request
                {
                    edits.push((size, edit));
                }
            }
        });
        output.textures_delta.clear();
        let tree = output.platform_output.accesskit_update.expect("a tree");
        (tree, edits)
    }

    /// Clicks the control named `label`, and gives the edits it asks for.
    fn click(&mut self, label: &str) -> Vec<(SizeClass, SizeEdit)> {
        let (tree, _) = self.frame(Vec::new());
        let named = tree.nodes.iter().find(|(_, n)| n.label() == Some(label));
        let target_node = named.unwrap_or_else(|| panic!("no {label}")).0;
        let (_, mut edits) = self.frame(vec![Event::AccessKitActionRequest(ActionRequest {
            action: Action::Click,
            target_tree: tree.tree_id,
            target_node,
            data: None,
        })]);
        edits.extend(self.frame(Vec::new()).1);
        edits
    }
}

// Bug: the choice is not saved, or is saved for all sizes at once.
#[test]
fn never_crop_is_set_for_the_size_on_the_page() {
    let mut page = Page::new(Layout::default());
    page.click("Medium (76)");
    let edits = page.click("Never crop");
    let Some((SizeClass::Medium, SizeEdit::Layout(layout))) = edits.first() else {
        panic!("{edits:?}");
    };
    assert_eq!(layout.wide_art, WideArt::Whole);
}

// Bug: the choice can be changed where it does nothing.
#[test]
fn the_choice_is_off_with_a_maximum_width() {
    let mut page = Page::new(Layout {
        mode: LayoutMode::MaxWidth,
        ..Layout::default()
    });
    assert_eq!(page.click("Never crop"), []);
}

// Bug: picking a width by hand starts at another width than the picture has.
#[test]
fn a_width_by_hand_starts_at_that_of_the_picture() {
    let mut page = Page::new(Layout::default());
    let edits = page.click("Up to a width");
    let Some((_, SizeEdit::UpdatePiece(piece))) = edits.first() else {
        panic!("{edits:?}");
    };
    assert!(matches!(
        piece.kind,
        PieceKind::Art {
            widest: Some(34),
            ..
        }
    ));
}
