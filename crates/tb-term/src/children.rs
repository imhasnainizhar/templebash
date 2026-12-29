//! Windows has no process group in front of a terminal, so a program that the shell runs is looked
//! for among the shell's child processes. It says so whatever the output claims.

use std::path::Path;

/// One process of the system's list.
pub(crate) struct Process {
    pub(crate) pid: u32,
    pub(crate) parent: Option<u32>,
    pub(crate) name: String,
    /// When it started, to tell a child from the orphan of an earlier process with the same id.
    /// Zero when the system does not say, as for some elevated programs.
    pub(crate) started: u64,
}

/// Whether the shell has started a program. `None` when the list does not hold the shell, so
/// nothing can be told.
///
/// A `wrapped` shell runs as a child of the same name of the process that was started.
fn has_child(shell: u32, wrapped: bool, processes: &[Process]) -> Option<bool> {
    let children = |of: &Process| {
        let (pid, started) = (of.pid, of.started);
        processes.iter().filter(move |p| {
            p.parent == Some(pid)
                && p.pid != pid
                && (p.started == 0 || p.started >= started)
                // The console's own host is not a program of the user.
                && !p.name.eq_ignore_ascii_case("conhost.exe")
        })
    };
    let mut shell = processes.iter().find(|p| p.pid == shell)?;
    if wrapped {
        shell = children(shell).find(|p| p.name.eq_ignore_ascii_case(&shell.name))?;
    }
    Some(children(shell).next().is_some())
}

/// Git for Windows' `bin\bash.exe` only starts `usr\bin\bash.exe`.
fn is_git_wrapper(program: &Path) -> bool {
    let bin = program.parent();
    let bash = program
        .file_stem()
        .is_some_and(|n| n.eq_ignore_ascii_case("bash"));
    bash && bin.is_some_and(|b| b.file_name().is_some_and(|n| n.eq_ignore_ascii_case("bin")))
        && bin
            .and_then(Path::parent)
            .is_some_and(|git| git.join("usr/bin/bash.exe").is_file())
}

/// The programs of WSL run in its own system, which Windows does not list.
fn is_wsl(program: &Path) -> bool {
    let stem = program.file_stem().unwrap_or_default();
    let in_system32 = program
        .to_string_lossy()
        .to_ascii_lowercase()
        .contains("system32");
    stem.eq_ignore_ascii_case("wsl") || stem.eq_ignore_ascii_case("bash") && in_system32
}

/// True when the shell has a child process, and also when that cannot be told: closing then asks,
/// and the shell counts as not at a prompt.
#[cfg(windows)]
pub(crate) fn program_runs(shell: Option<u32>, program: &Path) -> bool {
    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};

    let look = || {
        if is_wsl(program) {
            return None;
        }
        let mut system = System::new().ok()?;
        system.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing(),
        );
        let processes: Vec<Process> = system
            .processes()
            .values()
            .map(|p| Process {
                pid: p.pid().as_u32(),
                parent: p.parent().map(sysinfo::Pid::as_u32),
                name: p.name().to_string_lossy().into_owned(),
                started: p.start_time(),
            })
            .collect();
        has_child(shell?, is_git_wrapper(program), &processes)
    };
    look().unwrap_or(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn process(pid: u32, parent: u32, name: &str, started: u64) -> Process {
        Process {
            pid,
            parent: Some(parent),
            name: name.to_owned(),
            started,
        }
    }

    // Bugs: a program is closed without a question; the idle shell of Git for Windows, which is two
    // processes, always counts as busy; the orphan of an earlier process counts as a child.
    #[test]
    fn a_program_of_the_shell_is_told_from_the_shell_itself() {
        let idle = [
            process(10, 1, "bash.exe", 100),
            process(11, 10, "bash.exe", 100),
            process(12, 11, "conhost.exe", 100),
            process(13, 11, "old.exe", 50),
        ];
        assert_eq!(has_child(10, true, &idle), Some(false));
        assert_eq!(has_child(10, false, &idle), Some(true));

        let running = [
            process(10, 1, "bash.exe", 100),
            process(11, 10, "bash.exe", 100),
            process(14, 11, "ssh.exe", 200),
        ];
        assert_eq!(has_child(10, true, &running), Some(true));
        let elevated = [
            process(10, 1, "cmd.exe", 100),
            process(15, 10, "admin.exe", 0),
        ];
        assert_eq!(has_child(10, false, &elevated), Some(true));

        // Nothing can be told without the shell in the list.
        assert_eq!(has_child(99, false, &running), None);
        assert_eq!(has_child(14, true, &running), None);
    }

    // Bug: the wrong program is taken for Git's wrapper, or WSL for a shell with no programs.
    #[test]
    fn the_wrapper_and_wsl_are_known() {
        let git = tempfile::tempdir().unwrap();
        for file in ["bin/bash.exe", "usr/bin/bash.exe"] {
            let file = git.path().join(file);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, "").unwrap();
        }
        assert!(is_git_wrapper(&git.path().join("bin/bash.exe")));
        assert!(!is_git_wrapper(&git.path().join("usr/bin/bash.exe")));
        assert!(!is_git_wrapper(Path::new("cmd.exe")));

        assert!(is_wsl(Path::new("wsl.exe")));
        assert!(is_wsl(Path::new("C:/Windows/System32/bash.exe")));
        assert!(!is_wsl(&git.path().join("bin/bash.exe")));
    }
}
