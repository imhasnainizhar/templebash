//! Cancel pressed after a stand-in `claude` has made the change; the real one is never run.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::process::Command;

use tb_core::settings::Settings;
use tb_plugins::{Claude, Limits};
use tb_settings::History;
use tb_settings::egui::{self, Pos2, RawInput, Rect, vec2};

use super::*;

/// Every text the Settings window shows.
fn texts(ui: &mut SettingsUi) -> Vec<String> {
    let context = egui::Context::default();
    context.enable_accesskit();
    let settings = Settings::default();
    let mut frame = || {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 700.0))),
            ..Default::default()
        };
        let mut output = context.run_ui(input, |root| {
            ui.show(root, &settings, History::default());
        });
        output.textures_delta.clear();
        output.platform_output.accesskit_update.expect("a tree")
    };
    frame();
    let tree = frame();
    let nodes = tree.nodes.iter();
    nodes
        .filter_map(|(_, n)| n.label().or_else(|| n.value()))
        .map(str::to_owned)
        .collect()
}

// Bug: the plugin is installed and the page says that the change was cancelled.
#[test]
fn a_change_made_before_cancel_is_shown_as_made() {
    let dir = std::env::temp_dir().join(format!("tb-app-{}-late", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let (program, installed) = (dir.join("claude"), dir.join("installed"));
    let _ = fs::remove_file(&installed);
    // The install succeeds and leaves a child behind, which holds the pipes.
    let script = format!(
        r#"#!/bin/sh
if [ "$2" = install ]; then : > '{0}'; sleep 3 & exit 0; fi
if [ -e '{0}' ]; then echo '[{{"id":"notes@shop","enabled":true}}]'; else echo '[]'; fi
"#,
        installed.display()
    );
    // Written by a child: running a file this process still holds open can fail on Linux.
    let written = Command::new("/bin/sh")
        .args(["-c", "printf %s \"$1\" > \"$2\"", "sh", &script])
        .arg(&program)
        .status()
        .unwrap();
    assert!(written.success());
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();

    let mut ui = SettingsUi::default();
    ui.open_plugins(None);
    let mut plugins = Plugins::default();
    // The list read after Cancel must not look for the real tools.
    plugins.find = Some(Vec::new);
    let change = (PluginTool::Claude, PluginCommand::Add("notes@shop".into()));
    plugins.start_with(&mut ui, Some(change), move || {
        let limits = Limits::default();
        vec![Box::new(Claude { program, limits }) as Box<dyn PluginAdapter>]
    });
    let began = Instant::now();
    while !installed.exists() {
        assert!(began.elapsed() < Duration::from_secs(10), "never installed");
        thread::sleep(Duration::from_millis(5));
    }
    thread::sleep(Duration::from_millis(200));

    plugins.take(&mut ui, &mut vec![Request::Plugins(PluginRequest::Cancel)]);
    while plugins.job.is_some() {
        assert!(began.elapsed() < Duration::from_secs(10), "still running");
        plugins.poll(&mut ui, &mut None);
        thread::sleep(Duration::from_millis(20));
    }

    let shown = texts(&mut ui);
    assert!(
        shown.iter().any(|t| t == "Done: added notes@shop."),
        "{shown:?}"
    );
}
