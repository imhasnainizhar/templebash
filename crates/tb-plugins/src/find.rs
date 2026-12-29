//! Where the tools are installed.

use std::env;
use std::path::{Path, PathBuf};

/// The folders searched for `claude` and `codex`: `PATH`, then the usual install places.
pub fn search_dirs() -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = env::var_os("PATH")
        .map(|path| env::split_paths(&path).collect())
        .unwrap_or_default();
    if let Some(home) = env::home_dir() {
        for place in [".local/bin", ".claude/local", ".npm-global/bin"] {
            dirs.push(home.join(place));
        }
    }
    if cfg!(windows) {
        dirs.extend(env::var_os("APPDATA").map(|d| PathBuf::from(d).join("npm")));
    } else {
        // An app started from the desktop may not have these on its PATH.
        dirs.extend(["/usr/local/bin", "/opt/homebrew/bin"].map(PathBuf::from));
    }
    dirs
}

/// Claude Code's program, for running its own sign-in.
pub fn claude_program() -> Option<PathBuf> {
    find("claude", &search_dirs())
}

/// Codex's `config.toml`.
pub fn codex_config() -> PathBuf {
    env::var_os("CODEX_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| env::home_dir().unwrap_or_default().join(".codex"))
        .join("config.toml")
}

pub(crate) fn find(name: &str, dirs: &[PathBuf]) -> Option<PathBuf> {
    // On Windows the file without an extension that npm installs is a Unix script.
    let endings: &[&str] = if cfg!(windows) {
        &[".exe", ".cmd"]
    } else {
        &[""]
    };
    dirs.iter()
        // A relative entry would run whatever sits in the current folder.
        .filter(|dir| dir.is_absolute())
        .flat_map(|dir| {
            endings
                .iter()
                .map(move |end| dir.join(format!("{name}{end}")))
        })
        .find(|path| runnable(path))
}

fn runnable(path: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        path.metadata()
            .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    }
    #[cfg(not(unix))]
    path.is_file()
}
