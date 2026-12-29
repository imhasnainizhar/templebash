//! Against a fake tool; the JSON is what Codex 0.180.0 prints.

use std::fs;
use std::path::Path;
use std::process::Command;

use tb_plugins::{Catalog, Codex, Limits, MarketplaceAction, PluginAdapter, PluginError};
use tempfile::TempDir;

fn fake() -> (TempDir, Codex) {
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let program = dir
        .path()
        .join(format!("codex{}", std::env::consts::EXE_SUFFIX));
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/support/fake_catalog.rs");
    let built = Command::new("rustc")
        .args(["--edition", "2024", "-o"])
        .arg(&program)
        .arg(source)
        .status()
        .unwrap();
    assert!(built.success());
    let codex = Codex {
        config: dir.path().join("config.toml"),
        program,
        limits: Limits::default(),
    };
    (dir, codex)
}

#[test]
fn what_codex_will_not_install_is_not_offered() {
    let (dir, codex) = fake();
    let entry = |name: &str, policy: &str| {
        format!(
            r#"{{"pluginId": "{name}@tmk", "name": "{name}", "marketplaceName": "tmk",
            "version": null, "source": {{"source": "local", "path": "/x"}},
            "installPolicy": "{policy}"}}"#
        )
    };
    let list = format!(
        r#"{{"installed": [], "available": [{}, {}]}}"#,
        entry("yes", "AVAILABLE"),
        entry("no", "NOT_AVAILABLE")
    );
    fs::write(dir.path().join("plugin-list---available"), list).unwrap();
    let Catalog::Plugins(offered) = codex.available().unwrap() else {
        panic!("unknown format")
    };
    let ids: Vec<_> = offered.iter().map(|p| p.id.as_str()).collect();
    assert_eq!(ids, ["yes@tmk"]);
}

#[test]
fn a_marketplace_is_added_only_when_the_list_can_be_read_and_shows_it() {
    let (dir, codex) = fake();
    let set = |name: &str, text: &str| fs::write(dir.path().join(name), text).unwrap();
    let ran = || fs::read_to_string(dir.path().join("calls")).unwrap();
    let add = MarketplaceAction::Add("repo".into());
    let failed = || matches!(codex.run_marketplace(&add), Err(PluginError::Failed(_)));

    set("plugin-marketplace-list", "new format");
    assert!(failed());
    assert!(!ran().contains("marketplace add"));

    // The tool says it added it, and the list does not show it.
    set("plugin-marketplace-list", r#"{"marketplaces": []}"#);
    set(
        "plugin-marketplace-add-repo",
        r#"{"marketplaceName": "tmk"}"#,
    );
    assert!(failed());
}
