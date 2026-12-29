//! First-run setup: when it shows, what it finds on this computer, and Anthropic's installer.

use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;

use tb_core::change::Change;
use tb_settings::{Claude, Found, Request};
use tb_store::Store;
use tb_term::ShellCommand;

use crate::platform;
use crate::window::Window;

/// Anthropic's page on installing Claude Code. The commands below are the ones it gives under
/// "Install Claude Code", read on 2026-12-29.
const INSTALL_PAGE: &str = "https://code.claude.com/docs/en/setup";
const INSTALL: &str = if cfg!(windows) {
    "irm https://claude.ai/install.ps1 | iex"
} else {
    "curl -fsSL https://claude.ai/install.sh | bash"
};

// BR-shell-09 waits on Anthropic's terms: setup runs the installer only with this build switch.
#[cfg(all(feature = "claude-installer", not(debug_assertions)))]
compile_error!("`claude-installer` must be off in release builds (BR-shell-09)");

/// The last line of a tab whose program has ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Report {
    done: &'static str,
    failed: &'static str,
}

impl Report {
    pub fn line(self, code: u32) -> &'static str {
        if code == 0 { self.done } else { self.failed }
    }
}

const REPORT: Report = Report {
    done: "Claude Code is installed. Press Enter to close.",
    failed: "Claude Code was not installed. To try again: /setup. Enter closes.",
};

/// True when nobody has used templebash here: there is no settings file. One that cannot be looked
/// at is taken to be there, so that an existing user is never interrupted.
pub fn is_first_start(settings_file: &Path) -> bool {
    matches!(settings_file.try_exists(), Ok(false))
}

/// Shows setup by itself, once: saving that it was shown makes the settings file.
pub fn first_start(store: &mut Store, window: &mut Window) {
    // Where nothing can be saved, setup shows again next time.
    let _ = store.apply(Change::SetSetupDone(true));
    window.open_setup();
}

/// What setup needs to know about this computer.
pub fn found() -> Found {
    let dirs = tb_plugins::search_dirs();
    let there = |names: &[&str]| {
        dirs.iter()
            .filter(|dir| dir.is_absolute())
            .flat_map(|dir| names.iter().map(move |name| dir.join(name)))
            .find(|path| path.is_file())
    };
    let claude: &[&str] = if cfg!(windows) {
        &["claude.exe", "claude.cmd"]
    } else {
        &["claude"]
    };
    let claude = if there(claude).is_some() {
        Claude::Installed
    } else if cfg!(feature = "claude-installer") {
        Claude::Offer(INSTALL)
    } else {
        Claude::Page(INSTALL_PAGE)
    };
    let git = if cfg!(windows) {
        None
    } else if cfg!(target_os = "macos") {
        // `/usr/bin/git` only asks for Apple's tools until they are there.
        let stub = there(&["git"]).is_none_or(|git| git == Path::new("/usr/bin/git"));
        (stub && !quietly("xcode-select", "-p"))
            .then_some("Git is not installed. To get it, run: xcode-select --install")
    } else {
        there(&["git"]).is_none().then_some(
            "Git is not installed. Get it from your package manager, for example: \
             sudo apt install git, or sudo dnf install git",
        )
    };
    Found { claude, git }
}

/// Anthropic's installer, unchanged. `pipefail` so that a download that fails, offline for one,
/// is a failure and not an empty script that succeeds.
fn installer() -> ShellCommand {
    let (program, args): (_, &[&str]) = if cfg!(windows) {
        ("powershell.exe", &["-NoProfile", "-Command", INSTALL])
    } else {
        ("bash", &["-o", "pipefail", "-c", INSTALL])
    };
    ShellCommand {
        program: program.into(),
        args: args.iter().map(Into::into).collect(),
        env: Vec::new(),
        cwd: platform::home(),
    }
}

/// Does what only the window can, and leaves the rest of `requests` for Settings.
pub fn carry_out(window: &mut Window, requests: &mut Vec<Request>) {
    requests.retain(|request| match request {
        Request::RunSetup => {
            window.open_setup();
            false
        }
        Request::InstallClaude => {
            // Nothing runs it in a build without the switch, whatever asked.
            if cfg!(feature = "claude-installer") {
                let intro = format!("$ {INSTALL}\r\n");
                window.terminal.run_in_new_tab(installer(), &intro, REPORT);
            }
            false
        }
        Request::OpenInstallPage => {
            let opener = if cfg!(windows) {
                "explorer"
            } else if cfg!(target_os = "macos") {
                "open"
            } else {
                "xdg-open"
            };
            // The address is on screen too, for when nothing can open it.
            thread::spawn(move || quietly(opener, INSTALL_PAGE));
            false
        }
        _ => true,
    });
}

/// Runs a program of the system with nothing shown. True when it succeeded.
fn quietly(program: &str, argument: &str) -> bool {
    Command::new(program)
        .arg(argument)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

#[cfg(all(test, unix))]
mod tests {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::sync::Arc;
    use std::sync::atomic::AtomicU64;
    use std::sync::mpsc::{self, Receiver};
    use std::time::{Duration, Instant};

    use tb_core::action::default_shortcuts;
    use tb_core::geom::GridSize;
    use tb_core::id::ViewId;

    use super::*;
    use crate::terminal::{Spawner, Terminal};

    fn screen(terminal: &Terminal) -> String {
        let panes = terminal.panes(true);
        let cells = panes.iter().flat_map(|p| p.grid.cells());
        cells.map(|c| c.ch).collect()
    }

    /// Runs the installer in a tab, with a `curl` of the test's own that does `curl_does`.
    fn run(name: &str, curl_does: &str) -> (Terminal, Receiver<ViewId>) {
        let dir = std::env::temp_dir().join(format!("tb-app-{}-{name}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let curl = dir.join("curl");
        fs::write(&curl, format!("#!/bin/sh\n{curl_does}\n")).unwrap();
        fs::set_permissions(&curl, fs::Permissions::from_mode(0o755)).unwrap();

        let (sender, woken) = mpsc::channel();
        let spawner = Spawner {
            command: ShellCommand {
                program: "/bin/sh".into(),
                args: Vec::new(),
                env: Vec::new(),
                cwd: None,
            },
            ids: Arc::new(AtomicU64::new(1)),
            wake: Arc::new(move |id| {
                let _ = sender.send(id);
            }),
            home: None,
        };
        let mut terminal = Terminal::new(spawner, GridSize::new(80, 24), default_shortcuts());
        let mut command = installer();
        let path = format!("{}:/usr/bin:/bin", dir.display());
        command.env.push(("PATH".into(), path.into()));
        command.cwd = Some(dir);
        terminal.run_in_new_tab(command, "", REPORT);
        (terminal, woken)
    }

    fn wait(terminal: &mut Terminal, woken: &Receiver<ViewId>, text: &str) {
        let started = Instant::now();
        while !screen(terminal).contains(text) {
            let seen = screen(terminal);
            assert!(started.elapsed() < Duration::from_secs(20), "{seen}");
            if let Ok(id) = woken.recv_timeout(Duration::from_millis(20)) {
                terminal.poll(id);
            }
        }
    }

    // Bug: offline, `curl | bash` runs an empty script and reports success.
    #[test]
    fn a_download_that_fails_is_said() {
        let (mut terminal, woken) = run("offline", "echo no network >&2; exit 6");
        wait(&mut terminal, &woken, "was not installed");
        assert!(screen(&terminal).contains("no network"));
    }

    // Bugs: closing the window kills a running installer unasked; the tab goes away with the
    // installer and nobody sees what it said.
    #[test]
    fn the_installer_is_guarded_while_it_runs_and_stays_when_done() {
        // The stand-in installer: what this `curl` prints is what `bash` runs.
        let (mut terminal, woken) = run("standin", "echo 'sleep 3; echo stand-in ran'");
        assert!(terminal.request_close().is_empty());
        wait(&mut terminal, &woken, "Claude Code is installed");
        assert!(screen(&terminal).contains("stand-in ran"));
    }
}
