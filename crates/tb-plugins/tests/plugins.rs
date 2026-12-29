//! Against a fake tool; the JSON is what Claude Code 2.1.358 and Codex 0.180.0 print.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;
use std::time::{Duration, Instant};
use std::{fs, thread};

use tb_plugins::{
    Claude, Codex, Limits, Listing, Origin, PluginAction, PluginAdapter, PluginError, Tool,
    installed_in,
};
use tempfile::TempDir;

/// `account@cloud` is the only entry not recorded: it needs a signed-in account.
const CLAUDE_LIST: &str = r#"[
  {"id": "demo@tmk", "version": "1.0.0", "scope": "user", "enabled": true,
   "installPath": "/x/demo", "projectEnabled": false},
  {"id": "cc-plugin-verbs@builtin", "version": "unknown", "scope": "user", "enabled": true,
   "displayName": "Spinner verbs", "defaultEnabled": true},
  {"id": "account@cloud", "scope": "synced", "enabled": true, "somethingNew": {"a": 1}}
]"#;

fn codex_list(enabled: bool) -> String {
    format!(
        r#"{{"installed": [{{"pluginId": "demo@tmk", "name": "demo", "marketplaceName": "tmk",
        "version": "1.0.0", "installed": true, "enabled": {enabled},
        "source": {{"source": "local", "path": "/x"}}, "authPolicy": "ON_INSTALL"}}],
        "available": []}}"#
    )
}

/// A folder with the fake tool in it under `name`.
struct Fake {
    dir: TempDir,
    name: &'static str,
}

impl Fake {
    fn new(name: &'static str, list: &str) -> Self {
        static BUILT: OnceLock<PathBuf> = OnceLock::new();
        let built = BUILT.get_or_init(|| {
            let out = Path::new(env!("CARGO_TARGET_TMPDIR"))
                .join(format!("fake-tool-{}", std::process::id()));
            let out = out.with_extension(std::env::consts::EXE_EXTENSION);
            let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/support/fake_tool.rs");
            let status = Command::new("rustc")
                .args(["--edition", "2024", "-o"])
                .arg(&out)
                .arg(source)
                .status()
                .unwrap();
            assert!(status.success());
            out
        });
        let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
        let fake = Self { dir, name };
        // A link, not a copy: running a file just written can fail on Linux.
        fs::hard_link(built, fake.program()).unwrap();
        fake.set("list", list);
        fake
    }

    fn program(&self) -> PathBuf {
        let file = format!("{}{}", self.name, std::env::consts::EXE_SUFFIX);
        self.dir.path().join(file)
    }

    fn file(&self, ext: &str) -> PathBuf {
        self.dir.path().join(format!("{}.{ext}", self.name))
    }

    fn set(&self, ext: &str, text: &str) {
        fs::write(self.file(ext), text).unwrap();
    }

    /// The commands run, without the listings.
    fn changes(&self) -> Vec<String> {
        fs::read_to_string(self.file("calls"))
            .unwrap_or_default()
            .lines()
            .filter(|line| !line.starts_with("plugin list"))
            .map(str::to_owned)
            .collect()
    }

    fn claude(&self) -> Claude {
        Claude {
            program: self.program(),
            limits: Limits::default(),
        }
    }

    fn codex(&self) -> Codex {
        Codex {
            program: self.program(),
            config: self.dir.path().join("config.toml"),
            limits: Limits::default(),
        }
    }
}

fn failed_text(result: Result<(), PluginError>) -> String {
    match result {
        Err(PluginError::Failed(text)) => text,
        other => panic!("expected a failure, got {other:?}"),
    }
}

#[test]
fn claude_list_marks_account_plugins_and_survives_new_fields() {
    let fake = Fake::new("claude", CLAUDE_LIST);
    let Listing::Plugins(plugins) = fake.claude().list().unwrap() else {
        panic!("unknown format")
    };
    let seen: Vec<_> = plugins
        .iter()
        .map(|p| (p.name.as_str(), p.version.as_deref(), p.origin))
        .collect();
    assert_eq!(
        seen,
        [
            ("demo", Some("1.0.0"), Origin::Local),
            ("Spinner verbs", None, Origin::Local),
            ("account", None, Origin::Account),
        ]
    );
}

#[test]
fn an_unknown_format_is_shown_and_nothing_is_changed() {
    let fake = Fake::new("claude", r#"{"plugins": "soon"}"#);
    let claude = fake.claude();
    assert_eq!(
        claude.list().unwrap(),
        Listing::Unknown(r#"{"plugins": "soon"}"#.to_owned())
    );
    failed_text(claude.run(&PluginAction::Remove("demo@tmk".into())));
    assert_eq!(fake.changes(), Vec::<String>::new());
}

#[test]
fn names_that_are_options_or_more_than_one_word_never_reach_the_tool() {
    let fake = Fake::new("claude", CLAUDE_LIST);
    for id in [
        "-y@tmk",
        "a@tmk --yes",
        "a&calc@tmk",
        "a@-x",
        "nomarketplace",
    ] {
        failed_text(fake.claude().run(&PluginAction::Add(id.into())));
    }
    failed_text(fake.claude().run(&PluginAction::Remove("gone@tmk".into())));
    assert_eq!(fake.changes(), Vec::<String>::new());
}

#[test]
fn account_plugins_are_not_changed_from_here() {
    let fake = Fake::new("claude", CLAUDE_LIST);
    let result = fake
        .claude()
        .run(&PluginAction::Disable("account@cloud".into()));
    assert!(matches!(
        result,
        Err(PluginError::Unsupported(Tool::Claude))
    ));
    assert_eq!(fake.changes(), Vec::<String>::new());
}

#[test]
fn a_change_is_done_only_when_the_list_shows_it() {
    let fake = Fake::new("claude", CLAUDE_LIST);
    let remove = PluginAction::Remove("demo@tmk".into());
    // The tool says all is well and changes nothing.
    failed_text(fake.claude().run(&remove));

    fake.set("next", "[]");
    fake.claude().run(&remove).unwrap();
    assert_eq!(fake.changes(), ["plugin uninstall demo@tmk"; 2]);
}

#[test]
fn a_failed_change_carries_the_tools_own_text() {
    let fake = Fake::new("claude", CLAUDE_LIST);
    fake.set("fail", "Failed to install plugin \"nope@tmk\": not found");
    let text = failed_text(fake.claude().run(&PluginAction::Add("nope@tmk".into())));
    assert_eq!(text, "Failed to install plugin \"nope@tmk\": not found");
}

#[test]
fn codex_on_and_off_keeps_the_rest_of_the_config() {
    let fake = Fake::new("codex", &codex_list(true));
    fake.set("off", &codex_list(false));
    let config = fake.dir.path().join("config.toml");
    let before = "# mine\nmodel = \"x\"  # keep\n\n[plugins.\"demo@tmk\"]\nenabled = true # why\nother = 1\n\n[mcp_servers.a]\ncommand = \"a\"\n";
    fs::write(&config, before).unwrap();

    fake.codex()
        .run(&PluginAction::Disable("demo@tmk".into()))
        .unwrap();
    let off = before.replace("enabled = true #", "enabled = false #");
    assert_eq!(fs::read_to_string(&config).unwrap(), off);

    fake.codex()
        .run(&PluginAction::Enable("demo@tmk".into()))
        .unwrap();
    assert_eq!(fs::read_to_string(&config).unwrap(), before);
}

#[test]
fn codex_config_without_an_entry_gets_one() {
    let fake = Fake::new("codex", &codex_list(true));
    fake.set("off", &codex_list(false));
    let config = fake.dir.path().join("config.toml");
    fs::write(&config, "model = \"x\"\n").unwrap();

    fake.codex()
        .run(&PluginAction::Disable("demo@tmk".into()))
        .unwrap();
    assert_eq!(
        fs::read_to_string(&config).unwrap(),
        "model = \"x\"\n\n[plugins.\"demo@tmk\"]\nenabled = false\n"
    );
}

#[test]
fn a_config_that_cannot_be_read_is_left_alone_and_not_quoted() {
    let fake = Fake::new("codex", &codex_list(true));
    let config = fake.dir.path().join("config.toml");
    let broken = "model = \"x\"\ntoken = \"sk-secret\n";
    fs::write(&config, broken).unwrap();

    let text = failed_text(fake.codex().run(&PluginAction::Disable("demo@tmk".into())));
    assert!(text.contains("line 2"), "{text}");
    assert!(!text.contains("sk-secret"), "{text}");
    assert_eq!(fs::read_to_string(&config).unwrap(), broken);
}

#[test]
fn codex_is_listed_only_when_installed_and_claude_says_it_is_missing() {
    let empty = tempfile::tempdir().unwrap();
    let dirs = [empty.path().to_owned()];
    let adapters = installed_in(&dirs, PathBuf::new());
    assert_eq!(adapters.len(), 1);
    assert!(matches!(
        adapters[0].list(),
        Err(PluginError::NotInstalled(Tool::Claude))
    ));

    let fake = Fake::new("codex", &codex_list(true));
    let dirs = [fake.dir.path().to_owned()];
    let tools: Vec<Tool> = installed_in(&dirs, PathBuf::new())
        .iter()
        .map(|a| a.tool())
        .collect();
    assert_eq!(tools, [Tool::Claude, Tool::Codex]);
}

/// npm installs `claude.cmd` on Windows, beside a Unix script of the same name.
#[cfg(windows)]
#[test]
fn the_cmd_launcher_is_found_and_run() {
    let fake = Fake::new("claude", "[]");
    let npm = fake.dir.path().join("npm dir");
    fs::create_dir(&npm).unwrap();
    fs::write(npm.join("claude"), "#!/bin/sh\n").unwrap();
    let launcher = format!("@\"{}\" %*\r\n", fake.program().display());
    fs::write(npm.join("claude.cmd"), launcher).unwrap();

    let adapters = installed_in(&[npm], PathBuf::new());
    assert_eq!(adapters[0].list().unwrap(), Listing::Plugins(Vec::new()));
}

#[test]
fn a_slow_tool_is_stopped_with_its_children() {
    let fake = Fake::new("claude", "[]");
    fake.set("slow", "");
    let mut claude = fake.claude();
    claude.limits.timeout = Duration::from_millis(500);

    let start = Instant::now();
    assert!(matches!(claude.list(), Err(PluginError::TimedOut(_))));
    assert!(start.elapsed() < Duration::from_millis(2900));
    thread::sleep(Duration::from_secs(4));
    assert!(!fake.file("survived").exists(), "the child carried on");
}

#[test]
fn a_call_can_be_cancelled_from_another_thread() {
    let fake = Fake::new("claude", "[]");
    fake.set("slow", "");
    let claude = fake.claude();
    let cancel = claude.canceller();

    let start = Instant::now();
    let worker = thread::spawn(move || claude.list());
    thread::sleep(Duration::from_millis(300));
    cancel.cancel();
    assert!(matches!(
        worker.join().unwrap(),
        Err(PluginError::Cancelled)
    ));
    assert!(start.elapsed() < Duration::from_millis(2900));
}
