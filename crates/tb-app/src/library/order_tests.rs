//! The two lists read after a change can answer in either order.

use tb_core::geom::GridSize;
use tb_core::input::{Key, KeyEvent, Modifiers};
use tb_plugins::{AvailablePlugin, Catalog, Listing, Origin, Plugin, Tool};

use super::{ChangeName, Library, Page, Update};

const SIZE: GridSize = GridSize::new(80, 24);

fn press(library: &mut Library, key: Key) {
    library.key(&KeyEvent {
        key,
        mods: Modifiers::empty(),
        text: None,
        repeat: false,
    });
    library.draw(SIZE);
}

fn installed(plugins: Vec<Plugin>) -> Update {
    Update::Installed(Tool::Claude, Ok(Listing::Plugins(plugins)))
}

fn offers(offers: Vec<AvailablePlugin>) -> Update {
    Update::Catalog(Tool::Claude, Ok(Catalog::Plugins(offers)))
}

// Bug: the page of a plugin just added closes by itself when the offers answer first.
#[test]
fn the_page_of_an_added_plugin_stays_in_either_order() {
    let offer = AvailablePlugin {
        tool: Tool::Claude,
        id: "aaa@shop".into(),
        name: "aaa".into(),
        description: None,
        version: None,
        marketplace: "shop".into(),
    };
    let plugin = Plugin {
        tool: Tool::Claude,
        id: "aaa@shop".into(),
        name: "aaa".into(),
        version: None,
        enabled: true,
        origin: Origin::Local,
        description: None,
    };
    for offers_first in [true, false] {
        let mut library = Library::new(Page::Plugins, Some(Tool::Claude), vec![Tool::Claude]);
        library.update(installed(Vec::new()));
        library.update(offers(vec![offer.clone()]));
        // Discover, the plugin's page, Add, and the one agent, which is ticked already.
        for key in [Key::Tab, Key::Enter, Key::Enter, Key::Enter] {
            press(&mut library, key);
        }
        library.update(Update::Done {
            change: ChangeName::Plugin,
            results: vec![(Tool::Claude, Ok(()))],
        });
        let mut answers = [offers(Vec::new()), installed(vec![plugin.clone()])];
        if !offers_first {
            answers.reverse();
        }
        for answer in answers {
            library.update(answer);
        }
        let cells = library.draw(SIZE);
        let screen: String = cells.cells().iter().map(|c| c.ch).collect();
        assert!(
            screen.contains("Turn off"),
            "offers first: {offers_first}: {screen}"
        );
    }
}
