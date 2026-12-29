//! The user's pictures, each of which is one piece with its smaller versions.

use std::sync::Arc;

use tb_core::art;
use tb_core::change::Change;
use tb_core::clock::ManualClock;
use tb_core::id::ArtId;
use tb_store::Store;

/// Bugs: undo takes back one size of a picture and leaves the others; renaming or removing misses
/// the smaller versions.
#[test]
fn a_picture_is_added_renamed_and_removed_as_one() {
    let dir = tempfile::tempdir().unwrap();
    let clock = Arc::new(ManualClock::default());
    let (mut store, _) = Store::open(dir.path().join("settings.json"), clock);
    let piece = |id: &str, fallback: Option<&str>| {
        let mut piece = art::library()[0].clone();
        piece.id = ArtId::new(id);
        piece.fallback = fallback.map(ArtId::new);
        piece
    };
    let pieces = vec![
        piece("own-cat", None),
        piece("own-cat.large", Some("own-cat")),
    ];
    let names = |store: &Store| {
        let own = store.snapshot();
        own.own_art
            .iter()
            .map(|a| a.name.clone())
            .collect::<Vec<_>>()
    };

    store.apply(Change::AddPicture(pieces)).unwrap();
    store.undo().unwrap();
    assert!(names(&store).is_empty());
    store.redo().unwrap();

    let large = ArtId::new("own-cat.large");
    store
        .apply(Change::RenamePicture(large.clone(), " Tom ".into()))
        .unwrap();
    assert_eq!(names(&store), ["Tom", "Tom"]);

    store.apply(Change::RemovePicture(large)).unwrap();
    assert!(names(&store).is_empty());
    store.undo().unwrap();
    assert_eq!(names(&store), ["Tom", "Tom"]);
}
