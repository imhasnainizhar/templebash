//! Which shell to run, and how bash and zsh learn to print prompt marks. The user's files are not
//! edited: a temporary startup file runs theirs first and then adds the marks.

use std::env;
#[cfg(any(windows, test))]
use std::ffi::OsStr;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use tb_core::settings::ShellChoice;
use tempfile::TempDir;

use crate::ShellCommand;

/// The user's files as bash reads them, then the marks around what they set.
const BASHRC: &str = r#"
if [ -n "${TB_LOGIN-}" ]; then
  unset TB_LOGIN
  if [ -r /etc/profile ]; then . /etc/profile; fi
  if [ -r ~/.bash_profile ]; then . ~/.bash_profile
  elif [ -r ~/.bash_login ]; then . ~/.bash_login
  elif [ -r ~/.profile ]; then . ~/.profile
  fi
elif [ -r ~/.bashrc ]; then
  . ~/.bashrc
fi

# The bundled tools come first, also where the files above reorder `PATH` (macOS `path_helper`).
if [ -n "${TB_PATH-}" ]; then
  PATH=$TB_PATH:$PATH
  unset TB_PATH
fi

__tb_status=0
__tb_precmd() {
  __tb_status=$?
  local dir=$PWD
  case $OSTYPE in
    msys* | cygwin*)
      if [ "$PWD" != "${__tb_pwd-}" ]; then __tb_pwd=$PWD; __tb_win=$(pwd -W); fi
      dir=/$__tb_win ;;
  esac
  dir=${dir//\%/%25}
  printf '\033]133;D;%s\007\033]7;file://%s\007\033]133;A\007' "$__tb_status" "${dir//[[:cntrl:]]/}"
  return "$__tb_status"
}
__tb_mark() {
  case ${PS1-} in
    *'133;B'*) ;;
    *) PS1="${PS1-}"'\[\033]133;B\007\]' ;;
  esac
  return "$__tb_status"
}
# A shell started from this one does not have these functions.
export -n PROMPT_COMMAND
case $(declare -p PROMPT_COMMAND 2>/dev/null) in
  'declare -a'*) PROMPT_COMMAND=(__tb_precmd "${PROMPT_COMMAND[@]}" __tb_mark) ;;
  *) PROMPT_COMMAND=$'__tb_precmd\n'"${PROMPT_COMMAND-}"$'\n__tb_mark' ;;
esac
PS0="${PS0-}"'\033]133;C\007'
"#;

const ZSHENV: &str = r#"
__tb_dir=$ZDOTDIR
ZDOTDIR=${TB_ZDOTDIR:-$HOME}
if [[ -r $ZDOTDIR/.zshenv ]]; then . $ZDOTDIR/.zshenv; fi
TB_ZDOTDIR=$ZDOTDIR
ZDOTDIR=$__tb_dir
"#;

const ZPROFILE: &str = r#"
ZDOTDIR=$TB_ZDOTDIR
if [[ -r $ZDOTDIR/.zprofile ]]; then . $ZDOTDIR/.zprofile; fi
TB_ZDOTDIR=$ZDOTDIR
ZDOTDIR=$__tb_dir
"#;

/// Leaves `ZDOTDIR` as the user had it, so zsh reads their `.zlogin` next.
const ZSHRC: &str = r#"
ZDOTDIR=$TB_ZDOTDIR
unset TB_ZDOTDIR
# The system's zshrc may have put the history file in the temporary folder.
if [[ $HISTFILE == $__tb_dir/* ]]; then HISTFILE=$ZDOTDIR/.zsh_history; fi
unset __tb_dir
if [[ $ZDOTDIR == $HOME ]]; then unset ZDOTDIR; fi
if [[ -r ${ZDOTDIR:-$HOME}/.zshrc ]]; then . ${ZDOTDIR:-$HOME}/.zshrc; fi

__tb_precmd() {
  local code=$? dir=${PWD//\%/%25}
  print -n "\e]133;D;$code\a"
  print -rn -- $'\e]7;file://'"${dir//[[:cntrl:]]/}"$'\a'
  print -n '\e]133;A\a'
  if [[ $PS1 != *'133;B'* ]]; then PS1+=$'%{\e]133;B\a%}'; fi
}
__tb_preexec() { print -n '\e]133;C\a' }
precmd_functions+=(__tb_precmd)
preexec_functions+=(__tb_preexec)
"#;

fn name(command: &ShellCommand) -> String {
    command
        .program
        .file_stem()
        .map(|s| s.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default()
}

/// The command with prompt marks added, and the folder that must live as long as the shell.
///
/// `None` leaves the command alone: another shell, one that runs a script, or no temporary folder.
/// The view then never reports an empty prompt.
pub(crate) fn inject(command: &ShellCommand) -> Option<(ShellCommand, TempDir)> {
    let interactive = |a: &OsString| a == "-i" || a == "-l" || a == "--login";
    if !command.args.iter().all(interactive) {
        return None;
    }
    let mut out = command.clone();
    let files: &[(&str, &str)] = match name(command).as_str() {
        // `System32\bash.exe` starts WSL, which cannot read a Windows path.
        "bash"
            if !command
                .program
                .to_string_lossy()
                .to_ascii_lowercase()
                .contains("system32") =>
        {
            &[("bashrc", BASHRC)]
        }
        "zsh" => &[
            (".zshenv", ZSHENV),
            (".zprofile", ZPROFILE),
            (".zshrc", ZSHRC),
        ],
        _ => return None,
    };
    let mut builder = tempfile::Builder::new();
    builder.prefix("templebash-");
    // The shell runs these files, so only their owner may reach them, whatever the umask says.
    #[cfg(unix)]
    builder.permissions(std::os::unix::fs::PermissionsExt::from_mode(0o700));
    let dir = builder.tempdir().ok()?;
    for (file, text) in files {
        fs::write(dir.path().join(file), text).ok()?;
    }

    if name(command) == "zsh" {
        let user = command
            .env
            .iter()
            .rev()
            .find(|(k, _)| k == "ZDOTDIR")
            .map(|(_, v)| v.clone())
            .or_else(|| std::env::var_os("ZDOTDIR"))
            .unwrap_or_default();
        out.env.push(("TB_ZDOTDIR".into(), user));
        out.env.push(("ZDOTDIR".into(), dir.path().into()));
    } else {
        // Bash ignores `--rcfile` in a login shell, so the startup file does the login part.
        if command.args.iter().any(|a| a != "-i") {
            out.env.push(("TB_LOGIN".into(), "1".into()));
        }
        let rc = dir.path().join("bashrc");
        let rc = if cfg!(windows) {
            rc.to_string_lossy().replace('\\', "/").into()
        } else {
            rc.into_os_string()
        };
        out.args = vec!["--rcfile".into(), rc, "-i".into()];
        // Git for Windows' `/etc/profile` changes to the home folder without this.
        out.env.push(("CHERE_INVOKING".into(), "1".into()));
    }
    Some((out, dir))
}

/// The systems that differ in which shell is the default.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Os {
    Linux,
    Mac,
    Windows,
}

impl Os {
    const CURRENT: Self = if cfg!(windows) {
        Self::Windows
    } else if cfg!(target_os = "macos") {
        Self::Mac
    } else {
        Self::Linux
    };
}

/// The bash and GNU tools that ship with templebash (BR-shell-02).
struct Bundle {
    os: Os,
    bash: PathBuf,
    /// The folders that go first on `PATH`.
    path: Vec<PathBuf>,
    /// The `cmd` folder of the user's own Git for Windows.
    users_git: Option<PathBuf>,
}

impl Bundle {
    /// The bundle of the program at `exe`: `sh` in the folder of `templebash.exe`, or
    /// `Resources/shell` inside `templebash.app`. Linux has none (BR-shell-01).
    fn beside(os: Os, exe: &Path) -> Option<Self> {
        let folder = exe.parent()?;
        let (bash, path) = match os {
            Os::Linux => return None,
            Os::Windows => {
                let root = folder.join("sh");
                let bin = root.join("usr").join("bin");
                let git = root.join("ucrt64").join("bin");
                (bin.join("bash.exe"), vec![bin, git])
            }
            Os::Mac => {
                let bin = folder.parent()?.join("Resources").join("shell").join("bin");
                (bin.join("bash"), vec![bin])
            }
        };
        bash.is_file().then_some(Self {
            os,
            bash,
            path,
            users_git: None,
        })
    }

    /// On Windows, the user's own Git, with its saved sign-ins, instead of the bundled one
    /// (BR-shell-05).
    fn with_users_git(mut self, var: impl Fn(&str) -> Option<OsString>) -> Self {
        if self.os == Os::Windows {
            self.users_git = users_git(var);
        }
        self
    }

    /// The bundle of the running program.
    fn installed() -> Option<Self> {
        let exe = env::current_exe().ok()?;
        // A link to the program, as in `/usr/local/bin` on macOS. Windows would answer with a
        // `\\?\` path.
        let exe = match Os::CURRENT {
            Os::Windows => exe,
            Os::Linux | Os::Mac => exe.canonicalize().unwrap_or(exe),
        };
        Self::beside(Os::CURRENT, &exe)
    }

    /// The bundled bash as a login shell. `var` reads the environment the shell inherits.
    fn command(&self, var: impl Fn(&str) -> Option<OsString>) -> ShellCommand {
        let inherited = var("PATH").unwrap_or_default();
        let mut first = self.path.clone();
        if let Some(git) = &self.users_git {
            // After `usr/bin`, before the folder of the bundled git.
            first.insert(1, git.clone());
        }
        let folders = first.into_iter().chain(env::split_paths(&inherited));
        // Joining fails only when a folder's name holds the separator.
        let path = env::join_paths(folders).unwrap_or(inherited);
        let mut vars: Vec<(OsString, OsString)> = vec![("PATH".into(), path)];
        // As the startup file sees it, after the login files.
        let inside = match self.os {
            // The bundle's own mounts: `/ucrt64/bin` holds git.
            Os::Windows => {
                let bundled = "/ucrt64/bin:/usr/bin";
                match &self.users_git {
                    Some(git) => format!("{}:{bundled}", msys_path(git)).into(),
                    None => bundled.into(),
                }
            }
            Os::Linux | Os::Mac => self.path.iter().fold(OsString::new(), |mut all, p| {
                if !all.is_empty() {
                    all.push(":");
                }
                all.push(p);
                all
            }),
        };
        vars.push(("TB_PATH".into(), inside));
        let args: &[&str] = match self.os {
            Os::Windows => {
                vars.push(("MSYSTEM".into(), "UCRT64".into()));
                &["--login", "-i"]
            }
            Os::Linux | Os::Mac => {
                // An app started from the Finder has no locale, and bash then reads bytes.
                if ["LC_ALL", "LC_CTYPE", "LANG"]
                    .iter()
                    .all(|v| var(v).is_none_or(|value| value.is_empty()))
                {
                    vars.push(("LC_CTYPE".into(), "UTF-8".into()));
                }
                &["-l"]
            }
        };
        ShellCommand {
            program: self.bash.clone(),
            args: args.iter().map(OsString::from).collect(),
            env: vars,
            cwd: None,
        }
    }
}

/// The `cmd` folder of the user's Git for Windows: from `PATH`, else where its installers put it.
/// `cmd` holds git and its relatives only, so the rest of their Git does not shadow the bundle.
fn users_git(var: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let on_path: Vec<PathBuf> = var("PATH")
        .map(|path| env::split_paths(&path).collect())
        .unwrap_or_default();
    let installed = [
        ("ProgramFiles", &["Git"][..]),
        ("ProgramFiles(x86)", &["Git"]),
        ("LOCALAPPDATA", &["Programs", "Git"]),
        ("SCOOP", &["apps", "git", "current"]),
        ("USERPROFILE", &["scoop", "apps", "git", "current"]),
    ]
    .into_iter()
    .filter_map(|(root, rest)| {
        let mut folder = PathBuf::from(var(root)?);
        folder.extend(rest);
        folder.push("cmd");
        Some(folder)
    });
    on_path
        .into_iter()
        .filter(|folder| {
            folder.is_absolute()
                && folder
                    .file_name()
                    .is_some_and(|name| name.eq_ignore_ascii_case("cmd"))
        })
        .chain(installed)
        .find(|folder| folder.join("git.exe").is_file())
}

/// A Windows folder as the bundled bash names it: `C:\Git` is `/c/Git`.
fn msys_path(folder: &Path) -> String {
    let folder = folder.to_string_lossy().replace('\\', "/");
    match folder.split_once(':') {
        Some((drive, rest)) if drive.len() == 1 => {
            format!("/{}{rest}", drive.to_ascii_lowercase())
        }
        _ => folder,
    }
}

/// `MSYS` with real symbolic links asked for, or `None` when the user already chose a kind.
#[cfg(any(windows, test))]
fn msys_with_links(user: Option<&OsStr>) -> Option<OsString> {
    const LINKS: &str = "winsymlinks:nativestrict";
    let Some(user) = user.filter(|u| !u.is_empty()) else {
        return Some(LINKS.into());
    };
    if user.to_string_lossy().contains("winsymlinks") {
        return None;
    }
    let mut all = user.to_owned();
    all.push(" ");
    all.push(LINKS);
    Some(all)
}

/// Windows lets this account make symbolic links (Developer Mode, or an administrator).
#[cfg(windows)]
fn can_symlink() -> bool {
    TempDir::with_prefix("templebash-").is_ok_and(|dir| {
        std::os::windows::fs::symlink_file(dir.path().join("to"), dir.path().join("link")).is_ok()
    })
}

/// The bundled bash, or what the system has when templebash ships without it.
pub(crate) fn system_default() -> ShellCommand {
    let Some(bundle) = Bundle::installed() else {
        return fallback();
    };
    #[cfg_attr(not(windows), expect(unused_mut))]
    let mut command = bundle
        .with_users_git(|name| env::var_os(name))
        .command(|name| env::var_os(name));
    // Without the right to make links `ln -s` would fail; as it is, it copies (rules/shell.md).
    #[cfg(windows)]
    if can_symlink()
        && let Some(msys) = msys_with_links(env::var_os("MSYS").as_deref())
    {
        command.env.push(("MSYS".into(), msys));
    }
    command
}

/// The user's shell: `$SHELL`, as a login shell on macOS like other terminals there.
#[cfg(unix)]
fn fallback() -> ShellCommand {
    let program = env::var_os("SHELL")
        .map(PathBuf::from)
        .filter(|p| p.is_file())
        .unwrap_or_else(|| {
            let bash = PathBuf::from("/bin/bash");
            if bash.is_file() {
                bash
            } else {
                "/bin/sh".into()
            }
        });
    let args = if cfg!(target_os = "macos") {
        vec!["-l".into()]
    } else {
        Vec::new()
    };
    ShellCommand {
        program,
        args,
        env: Vec::new(),
        cwd: None,
    }
}

/// Looks for Git for Windows in the folders its installers and Scoop use, then beside the `git.exe`
/// on the PATH.
#[cfg(windows)]
fn git_bash() -> Option<PathBuf> {
    [
        ("ProgramFiles", r"Git\bin\bash.exe"),
        ("ProgramFiles(x86)", r"Git\bin\bash.exe"),
        ("LOCALAPPDATA", r"Programs\Git\bin\bash.exe"),
        ("SCOOP", r"apps\git\current\bin\bash.exe"),
        ("USERPROFILE", r"scoop\apps\git\current\bin\bash.exe"),
    ]
    .into_iter()
    .filter_map(|(root, rest)| Some(PathBuf::from(env::var_os(root)?).join(rest)))
    .find(|p| p.is_file())
    .or_else(|| bash_beside_git(std::env::split_paths(&std::env::var_os("PATH")?)))
}

/// `bin\bash.exe` of the Git for Windows whose `cmd` or `bin` folder is on the PATH.
#[cfg(any(windows, test))]
fn bash_beside_git(path: impl Iterator<Item = PathBuf>) -> Option<PathBuf> {
    let named = |dir: &std::path::Path, name: &str| {
        dir.file_name()
            .is_some_and(|n| n.eq_ignore_ascii_case(name))
    };
    path.filter(|dir| dir.is_absolute() && (named(dir, "cmd") || named(dir, "bin")))
        .filter(|dir| dir.join("git.exe").is_file())
        .find_map(|dir| {
            // `Git\cmd` or `Git\mingw64\bin`.
            dir.ancestors()
                .skip(1)
                .take(2)
                .find(|root| root.join("usr/bin/bash.exe").is_file())
                .map(|root| root.join("bin").join("bash.exe"))
                .filter(|bash| bash.is_file())
        })
}

#[cfg(not(windows))]
pub(crate) fn is_command_prompt() -> bool {
    false
}

#[cfg(windows)]
pub(crate) fn is_command_prompt() -> bool {
    Bundle::installed().is_none() && git_bash().is_none()
}

/// Git for Windows' bash if it is installed, else the command prompt.
#[cfg(windows)]
fn fallback() -> ShellCommand {
    let (program, args) = match git_bash() {
        Some(bash) => (bash, vec!["--login".into(), "-i".into()]),
        None => (
            env::var_os("ComSpec").map_or_else(|| "cmd.exe".into(), PathBuf::from),
            Vec::new(),
        ),
    };
    ShellCommand {
        program,
        args,
        env: Vec::new(),
        cwd: None,
    }
}

/// A shell on this machine that the user can make the default (BR-shell-07).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstalledShell {
    pub name: String,
    pub choice: ShellChoice,
}

/// The shells to offer: templebash's own first, then those installed on this machine, then on
/// Windows one profile for each WSL distribution (BR-shell-06). Runs a program on Windows, so call
/// it off the UI thread.
pub fn installed_shells() -> Vec<InstalledShell> {
    let programs = programs();
    shell_list(programs, &wsl_distributions())
}

fn shell_list(programs: Vec<(String, PathBuf)>, wsl: &[String]) -> Vec<InstalledShell> {
    let default = InstalledShell {
        name: "Default".into(),
        choice: ShellChoice::Default,
    };
    let programs = programs.into_iter().map(|(name, path)| InstalledShell {
        name,
        choice: ShellChoice::Program(path),
    });
    let wsl = wsl.iter().map(|d| InstalledShell {
        name: format!("{d} (WSL)"),
        choice: ShellChoice::Wsl(d.clone()),
    });
    std::iter::once(default)
        .chain(programs)
        .chain(wsl)
        .collect()
}

/// The shells that `/etc/shells` names and that exist.
#[cfg(unix)]
fn programs() -> Vec<(String, PathBuf)> {
    fs::read_to_string("/etc/shells")
        .unwrap_or_default()
        .lines()
        .map(str::trim)
        .filter(|line| line.starts_with('/') && Path::new(line).is_file())
        .map(|line| (line.to_owned(), line.into()))
        .collect()
}

#[cfg(windows)]
fn programs() -> Vec<(String, PathBuf)> {
    let under = |root: &str, rest: &str| Some(PathBuf::from(env::var_os(root)?).join(rest));
    [
        ("Git Bash", git_bash()),
        ("Command Prompt", env::var_os("ComSpec").map(PathBuf::from)),
        (
            "Windows PowerShell",
            under(
                "SystemRoot",
                r"System32\WindowsPowerShell\v1.0\powershell.exe",
            ),
        ),
        (
            "PowerShell",
            under("ProgramFiles", r"PowerShell\7\pwsh.exe"),
        ),
    ]
    .into_iter()
    .filter_map(|(name, path)| Some((name.to_owned(), path.filter(|p| p.is_file())?)))
    .collect()
}

#[cfg(not(windows))]
fn wsl_distributions() -> Vec<String> {
    Vec::new()
}

/// The registry, not `wsl.exe`: Windows has a `wsl.exe` also where WSL is not installed.
#[cfg(windows)]
fn wsl_distributions() -> Vec<String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let installed = env::var_os("SystemRoot")
        .is_some_and(|root| Path::new(&root).join(r"System32\wsl.exe").is_file());
    if !installed {
        return Vec::new();
    }
    std::process::Command::new("reg")
        .args([
            "query",
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\Lxss",
            "/s",
            "/v",
            "DistributionName",
        ])
        .stdin(std::process::Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map(|out| registered_distributions(&String::from_utf8_lossy(&out.stdout)))
        .unwrap_or_default()
}

/// The names in the output of `reg query`, without Docker's own distributions.
#[cfg(any(windows, test))]
fn registered_distributions(query: &str) -> Vec<String> {
    query
        .lines()
        .filter_map(|line| {
            line.trim()
                .strip_prefix("DistributionName")?
                .trim()
                .strip_prefix("REG_SZ")
        })
        .map(|name| name.trim().to_owned())
        .filter(|name| !name.is_empty() && !name.starts_with("docker-desktop"))
        .collect()
}

#[cfg(test)]
#[path = "integration/tests.rs"]
mod bundle_tests;

#[cfg(test)]
mod tests {
    use super::*;

    // Bug: with a loose umask another user rewrites the startup file before bash reads it.
    #[cfg(unix)]
    #[test]
    fn the_startup_files_are_for_their_owner_only() {
        use std::os::unix::fs::PermissionsExt;
        let bash = ShellCommand {
            program: "/bin/bash".into(),
            args: Vec::new(),
            env: Vec::new(),
            cwd: None,
        };
        let (_, dir) = inject(&bash).unwrap();
        let mode = fs::metadata(dir.path()).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o700);
    }

    // Bug: Git installed elsewhere is not found, and the shell has no Linux commands (BR-shell-05).
    #[test]
    fn git_is_found_through_the_path() {
        let root = tempfile::tempdir().unwrap();
        for file in [
            "cmd/git.exe",
            "mingw64/bin/git.exe",
            "bin/bash.exe",
            "usr/bin/bash.exe",
        ] {
            let file = root.path().join(file);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, "").unwrap();
        }
        let bash = root.path().join("bin").join("bash.exe");
        for dir in ["cmd", "mingw64/bin"] {
            let path = [root.path().join("empty"), root.path().join(dir)];
            assert_eq!(
                bash_beside_git(path.into_iter()),
                Some(bash.clone()),
                "{dir}"
            );
        }
        assert_eq!(bash_beside_git([root.path().join("usr")].into_iter()), None);
    }
}
