//! Against a fake tool; the JSON is what Codex 0.180.0 prints.

use std::fs;
use std::path::Path;
use std::process::Command;

use tb_plugins::{Catalog, Codex, Limits, PluginAdapter};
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
