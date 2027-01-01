//! Edits addressed to one size of a template.

use std::fs;
use std::path::Path;
use std::sync::Arc;

use serde_json::Value;
use tb_core::art;
use tb_core::builtin;
use tb_core::change::{Change, SizeEdit, TemplateEdit};
use tb_core::clock::ManualClock;
use tb_core::id::{ArtId, PieceId, TemplateId};
use tb_core::layout;
use tb_core::template::{Anchor, ArtSource, Layout, LayoutMode, PieceKind, SizeClass, Template};
use tb_store::{Store, StoreError};

fn open(path: &Path) -> Store {
    Store::open(path.to_owned(), Arc::new(ManualClock::default())).0
}

/// A copy whose medium and small sizes are automatic; a built-in template arranges both itself.
fn copy(store: &mut Store, of: &str) -> TemplateId {
    let change = Change::DuplicateTemplate(TemplateId::new(of));
    let id = store.apply(change).unwrap().new_template.unwrap();
    for size in [SizeClass::Medium, SizeClass::Small] {
        edit(store, &id, TemplateEdit::ResetSize(size));
    }
    id
}

fn mine(store: &Store) -> Template {
    store.snapshot().own_templates[0].clone()
}

fn edit(store: &mut Store, id: &TemplateId, edit: TemplateEdit) {
    let change = Change::EditTemplate(id.clone(), edit);
    store.apply(change).unwrap();
}

/// An edit that shows nothing: a hidden piece more.
fn harmless(template: &Template, size: SizeClass) -> TemplateEdit {
    let mut piece = template.at(size).pieces[0].clone();
    piece.id = PieceId::new("unseen");
    piece.visible = false;
    TemplateEdit::At(size, SizeEdit::AddPiece(piece))
}

/// Bug: the first edit of an automatic size moved or resized what it showed at its design width.
#[test]
fn a_size_does_not_jump_when_it_becomes_own() {
    let widths = [(SizeClass::Medium, 76), (SizeClass::Small, 44)];
    for builtin in builtin::templates() {
        for mode in [LayoutMode::Responsive, LayoutMode::MaxWidth] {
            let dir = tempfile::tempdir().unwrap();
            let mut store = open(&dir.path().join("settings.json"));
            let id = copy(&mut store, builtin.id.as_str());
            let narrow = Layout {
                mode,
                max_width_px: 600,
                ..builtin.layout
            };
            let narrow = SizeEdit::Layout(narrow);
            edit(&mut store, &id, TemplateEdit::At(SizeClass::Wide, narrow));
            for (size, columns) in widths {
                let before = mine(&store);
                edit(&mut store, &id, harmless(&before, size));
                let after = mine(&store);
                assert!(!after.at(size).automatic);
                // Pieces never overlap, so the order they are painted in does not show.
                let drawn = |t: &Template| {
                    let mut placed = layout::arrange(t, columns);
                    placed.sort_by(|a, b| a.piece.as_str().cmp(b.piece.as_str()));
                    placed
                };
                assert_eq!(drawn(&after), drawn(&before), "{id:?} {mode:?} {size:?}");
            }
        }
    }
}

/// Bugs: an edit of one size changed another edited size; two sizes were one undo step.
#[test]
fn every_size_is_edited_and_undone_alone() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir.path().join("settings.json"));
    let id = copy(&mut store, "boxed");
    let piece = mine(&store).pieces[1].id.clone();
    let remove = |size| TemplateEdit::At(size, SizeEdit::RemovePiece(piece.clone()));
    let reorder = |size| TemplateEdit::At(size, SizeEdit::ReorderPiece(piece.clone(), 0));

    edit(&mut store, &id, reorder(SizeClass::Medium));
    let medium = mine(&store).medium;
    edit(&mut store, &id, reorder(SizeClass::Small));
    let small = mine(&store).small;
    edit(&mut store, &id, remove(SizeClass::Wide));
    assert_eq!((mine(&store).medium, mine(&store).small), (medium, small));
    assert_eq!(mine(&store).pieces.len(), 1);

    store.undo().unwrap();
    store.undo().unwrap();
    assert!(mine(&store).small.is_none());
    assert!(mine(&store).medium.is_some());
}

/// Bug: a reset size stayed own, so an older templebash still could not read the template; or the
/// reset could not be undone.
#[test]
fn a_reset_size_is_automatic_again_until_undone() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    let mode = || {
        let file: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        file["own_templates"][0]["layout"]["mode"].clone()
    };
    let mut store = open(&path);
    let id = copy(&mut store, "boxed");
    // An anchor alone keeps a template from an older templebash.
    let spread = Layout {
        anchor: Anchor::Spread,
        ..mine(&store).layout
    };
    let spread = TemplateEdit::At(SizeClass::Wide, SizeEdit::Layout(spread));
    assert_eq!(mode(), "anchored");
    edit(&mut store, &id, spread);
    let before = mine(&store);
    edit(&mut store, &id, harmless(&before, SizeClass::Medium));
    assert_eq!(mode(), "by_size");

    edit(&mut store, &id, TemplateEdit::ResetSize(SizeClass::Medium));
    assert_eq!(mine(&store), before);
    assert_eq!(mode(), "responsive");
    store.undo().unwrap();
    assert!(mine(&store).medium.is_some());

    let wide = Change::EditTemplate(id, TemplateEdit::ResetSize(SizeClass::Wide));
    let refused = store.apply(wide);
    assert!(
        matches!(refused, Err(StoreError::Invalid(_))),
        "{refused:?}"
    );
}

/// Bug: a removed picture stayed named by an own size, and out-of-range values of an own size were
/// kept from the file.
#[test]
fn removing_a_picture_and_repairing_reach_every_size() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    let mut store = open(&path);
    let mut cat = art::library()[0].clone();
    cat.id = ArtId::new("own-cat");
    store.apply(Change::AddArt(cat.clone())).unwrap();
    let id = copy(&mut store, "boxed");
    let mut piece = mine(&store).pieces[0].clone();
    let PieceKind::Art { source, .. } = &mut piece.kind else {
        panic!("the first piece of `boxed` is art");
    };
    *source = ArtSource::Piece(cat.id.clone());
    piece.x = 999;
    for size in [SizeClass::Medium, SizeClass::Small] {
        let update = SizeEdit::UpdatePiece(piece.clone());
        edit(&mut store, &id, TemplateEdit::At(size, update));
    }
    let art_of = |t: &Template, size| match &t.at(size).pieces[0].kind {
        PieceKind::Art { source, .. } => (source.clone(), t.at(size).pieces[0].x),
        PieceKind::Text(_) => panic!("not art"),
    };

    store.apply(Change::RemoveArt(cat.id)).unwrap();
    for size in [SizeClass::Medium, SizeClass::Small] {
        assert_eq!(art_of(&mine(&store), size), (ArtSource::Theme, 200));
    }
}

/// Bug: a template that is put at the left keeps the room before its pieces, so nothing moves; or
/// one that is spread out again jumps.
#[test]
fn the_pieces_go_where_the_layout_is_put() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = open(&dir.path().join("settings.json"));
    let id = copy(&mut store, "twin-cards");
    let mut put = |anchor| {
        let next = Layout {
            anchor,
            ..mine(&store).layout
        };
        let next = SizeEdit::Layout(next);
        edit(&mut store, &id, TemplateEdit::At(SizeClass::Wide, next));
        mine(&store).pieces.iter().map(|p| p.x).collect::<Vec<_>>()
    };
    // 76 of 112 columns are taken.
    assert_eq!(put(Anchor::Center), [18, 18, 57]);
    assert_eq!(put(Anchor::Spread), [18, 18, 57]);
    assert_eq!(put(Anchor::Left), [0, 0, 39]);
}
