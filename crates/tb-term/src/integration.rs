//! Which shell to run, and how bash and zsh learn to print prompt marks. The user's files are not
//! edited: a temporary startup file runs theirs first and then adds the marks.

use std::ffi::OsString;
use std::fs;
use std::path::PathBuf;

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

/// The user's shell: `$SHELL`, as a login shell on macOS like other terminals there.
#[cfg(unix)]
pub(crate) fn system_default() -> ShellCommand {
    let program = std::env::var_os("SHELL")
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

/// Looks for Git for Windows in the folders its installers use.
#[cfg(windows)]
fn git_bash() -> Option<PathBuf> {
    [
        ("ProgramFiles", r"Git\bin\bash.exe"),
        ("ProgramFiles(x86)", r"Git\bin\bash.exe"),
        ("LOCALAPPDATA", r"Programs\Git\bin\bash.exe"),
    ]
    .into_iter()
    .filter_map(|(root, rest)| Some(PathBuf::from(std::env::var_os(root)?).join(rest)))
    .find(|p| p.is_file())
}

#[cfg(not(windows))]
pub(crate) fn is_command_prompt() -> bool {
    false
}

#[cfg(windows)]
pub(crate) fn is_command_prompt() -> bool {
    git_bash().is_none()
}

/// Git for Windows' bash if it is installed, else the command prompt.
#[cfg(windows)]
pub(crate) fn system_default() -> ShellCommand {
    let (program, args) = match git_bash() {
        Some(bash) => (bash, vec!["--login".into(), "-i".into()]),
        None => (
            std::env::var_os("ComSpec").map_or_else(|| "cmd.exe".into(), PathBuf::from),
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

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    // Bug: with a loose umask another user rewrites the startup file before bash reads it.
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
}
