//! When a view counts its program as having shown something.

#![cfg(unix)]

use std::thread;
use std::time::{Duration, Instant};

use tb_core::geom::GridSize;
use tb_core::id::ViewId;
use tb_term::{ShellCommand, View, ViewEvent, ViewOptions};

fn run(script: &str) -> View {
    let options = ViewOptions {
        command: ShellCommand {
            program: "/bin/sh".into(),
            args: vec!["-c".into(), script.into()],
            env: Vec::new(),
            cwd: None,
        },
        size: GridSize::new(40, 10),
        scrollback_lines: 10,
    };
    View::spawn(ViewId(1), options, std::sync::Arc::new(|| {})).expect("a shell")
}

fn wait_for_title(view: &mut View) {
    let started = Instant::now();
    while !view
        .poll_events()
        .iter()
        .any(|e| matches!(e, ViewEvent::Title(_)))
    {
        assert!(started.elapsed() < Duration::from_secs(20), "no title");
        thread::sleep(Duration::from_millis(10));
    }
}

// Bug: a cleared screen, blanks or a title count as output, which a console sends before any
// prompt.
#[test]
fn only_something_to_see_counts_as_output() {
    let mut view = run("printf '\\033[2J\\033[H   \\r\\n\\033]0;blank\\007'; sleep 5");
    wait_for_title(&mut view);
    assert!(!view.has_program_output());

    let mut view = run("printf '$ \\033]0;prompt\\007'; sleep 5");
    wait_for_title(&mut view);
    assert!(view.has_program_output());
}
