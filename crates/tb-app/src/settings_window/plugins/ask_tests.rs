//! Closing while a stand-in `claude` changes something; the real one is never run.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::process::Command;
use std::sync::atomic::AtomicU64;

use tb_core::action::{Action, default_shortcuts};
use tb_core::geom::GridSize;
use tb_core::input::KeyEvent;
use tb_plugins::{Claude, Limits};

use super::*;
use crate::terminal::{Spawner, Terminal};

// Bug: closing the window, quitting or closing the last view kills a running plugin command unasked.
#[test]
fn closing_asks_while_a_plugin_is_being_changed() {
    let dir = std::env::temp_dir().join(format!("tb-app-{}-ask", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let (program, go) = (dir.join("claude"), dir.join("go"));
    let _ = fs::remove_file(&go);
    // The change takes until the test says so; the listing after it answers at once.
    let script = format!(
        "#!/bin/sh\nfor a; do [ \"$a\" = install ] && while [ ! -e '{}' ]; do sleep 0.05; done; done\n",
        go.display()
    );
    // Written by a child: running a file this process still holds open can fail on Linux.
    let written = Command::new("/bin/sh")
        .args(["-c", "printf %s \"$1\" > \"$2\"", "sh", &script])
        .arg(&program)
        .status()
        .unwrap();
    assert!(written.success());
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();

    let spawner = Spawner {
        command: ShellCommand {
            program: "/bin/sh".into(),
            args: Vec::new(),
            env: Vec::new(),
            cwd: None,
        },
        ids: Arc::new(AtomicU64::new(1)),
        wake: Arc::new(|_| {}),
        home: None,
    };
    let mut terminal = Terminal::new(spawner, GridSize::new(80, 24), default_shortcuts());
    let mut plugins = Plugins::default();
    let change = (PluginTool::Claude, PluginCommand::Add("notes@shop".into()));
    plugins.start_with(&mut SettingsUi::default(), Some(change), move || {
        let limits = Limits::default();
        vec![Box::new(Claude { program, limits }) as Box<dyn PluginAdapter>]
    });
    let screen = |terminal: &Terminal| -> String {
        let panes = terminal.panes(true);
        let cells = panes.iter().flat_map(|p| p.grid.cells());
        cells.map(|c| c.ch).collect()
    };

    let close_view = default_shortcuts()
        .into_iter()
        .find(|s| s.action == Action::CloseView)
        .expect("a default chord")
        .chord;
    for last_view in [false, true] {
        terminal.set_plugin_job(plugins.changing());
        let effects = if last_view {
            terminal.key(&KeyEvent {
                key: close_view.key,
                mods: close_view.mods,
                text: None,
                repeat: false,
            })
        } else {
            terminal.request_close()
        };
        assert!(effects.is_empty(), "{effects:?}");
        let seen = screen(&terminal);
        assert!(seen.contains("Claude: add notes@shop"), "{seen}");
    }

    // Once the change is made there is nothing to ask about, though Settings never looked.
    fs::write(&go, "").unwrap();
    let began = Instant::now();
    while plugins.changing().is_some() {
        assert!(began.elapsed() < Duration::from_secs(10), "still running");
        thread::sleep(Duration::from_millis(20));
    }
    terminal.set_plugin_job(None);
    assert!(!terminal.request_close().is_empty());
}
