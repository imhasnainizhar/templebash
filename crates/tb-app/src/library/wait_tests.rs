//! What the screen shows while a change runs.

use std::time::{Duration, Instant};

use tb_core::geom::GridSize;
use tb_core::input::{Key, KeyEvent, Modifiers};
use tb_plugins::{Listing, Origin, Plugin, Tool};

use super::{Library, Page, Update};

const SIZE: GridSize = GridSize::new(80, 24);

fn enter(library: &mut Library) {
    library.key(&KeyEvent {
        key: Key::Enter,
        mods: Modifiers::empty(),
        text: None,
        repeat: false,
    });
    library.draw(SIZE);
}

fn shown(library: &mut Library) -> String {
    library.draw(SIZE).cells().iter().map(|c| c.ch).collect()
}

// Bug: a change that takes long looks the same from its first moment to its last, so it reads as
// hung.
#[test]
fn a_running_change_counts_its_seconds() {
    let mut library = Library::new(Page::Plugins, Some(Tool::Claude), vec![Tool::Claude]);
    let plugin = Plugin {
        tool: Tool::Claude,
        id: "alpha@shop".into(),
        name: "alpha".into(),
        version: None,
        enabled: true,
        origin: Origin::Local,
        description: None,
    };
    let listing = Listing::Plugins(vec![plugin]);
    library.update(Update::Installed(Tool::Claude, Ok(listing)));
    // Opens the plugin, then turns it off.
    enter(&mut library);
    enter(&mut library);

    let later = Instant::now() + Duration::from_secs(7);
    assert!(library.count_seconds(later), "nothing to draw again");
    let screen = shown(&mut library);
    // A slow machine may have counted more than the seven.
    let after = screen.split("Turning off alpha… ").nth(1);
    let seconds = after.and_then(|text| text.split(' ').next()?.parse::<u64>().ok());
    assert!(seconds.is_some_and(|n| n >= 7), "{screen}");
    assert!(
        !library.count_seconds(later),
        "the same second, drawn again"
    );
}
