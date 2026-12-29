//! Prompt marks (OSC 133) and the folder report (OSC 7), and what they say about the prompt.

use std::path::PathBuf;
use std::sync::OnceLock;

use alacritty_terminal::vte;

#[derive(Debug)]
pub(crate) enum Mark {
    /// 133;A: the prompt starts.
    Prompt,
    /// 133;B: the prompt ends and the command line starts.
    Input,
    /// 133;C: the command runs.
    Running,
    /// 133;D: the command is over.
    Done,
    /// 7: the shell's folder.
    Cwd(PathBuf),
    /// The program turned bracketed paste on.
    BracketedPaste,
}

/// The longest folder that is kept, in bytes.
const FOLDER_MAX: usize = 1024;

/// Watches the output for marks, beside the grid's own parser.
#[derive(Default)]
pub(crate) struct Scanner {
    parser: vte::Parser,
    found: Found,
}

#[derive(Default)]
struct Found {
    mark: Option<Mark>,
    /// Something other than blanks and control sequences has been printed.
    printed: bool,
}

impl Scanner {
    /// Reads up to the end of the next mark. Returns how many bytes it read, so that the caller can
    /// bring the grid to the same point before it looks at the mark.
    pub(crate) fn next(&mut self, bytes: &[u8]) -> (usize, Option<Mark>) {
        let read = self.parser.advance_until_terminated(&mut self.found, bytes);
        (read, self.found.mark.take())
    }

    /// The program has printed something to see.
    pub(crate) fn printed(&self) -> bool {
        self.found.printed
    }
}

impl vte::Perform for Found {
    fn print(&mut self, c: char) {
        self.printed |= c != ' ';
    }

    fn csi_dispatch(&mut self, params: &vte::Params, inter: &[u8], ignore: bool, action: char) {
        if action == 'h' && inter == b"?" && !ignore && params.iter().any(|p| p == [2004]) {
            self.mark = Some(Mark::BracketedPaste);
        }
    }

    fn osc_dispatch(&mut self, params: &[&[u8]], _bell_terminated: bool) {
        self.mark = match params {
            [b"133", kind, ..] => match kind.first() {
                Some(b'A') => Some(Mark::Prompt),
                Some(b'B') => Some(Mark::Input),
                Some(b'C') => Some(Mark::Running),
                Some(b'D') => Some(Mark::Done),
                _ => None,
            },
            // A `;` in a folder name splits the parameters.
            [b"7", rest @ ..] => folder(&rest.join(&b';')).map(Mark::Cwd),
            _ => None,
        };
    }

    fn terminated(&self) -> bool {
        self.mark.is_some()
    }
}

/// The path of a `file://host/path` URL, percent decoded. Any output can hold one, so only a
/// folder of this machine is kept.
fn folder(url: &[u8]) -> Option<PathBuf> {
    let rest = url.strip_prefix(b"file://")?;
    let (host, mut rest) = rest.split_at(rest.iter().position(|&b| b == b'/')?);
    if !this_machine(host) {
        return None;
    }
    let mut path = Vec::with_capacity(rest.len());
    while let Some((&byte, tail)) = rest.split_first() {
        let escaped = tail
            .get(..2)
            .filter(|_| byte == b'%')
            .and_then(|hex| std::str::from_utf8(hex).ok())
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        match escaped {
            Some(value) => {
                path.push(value);
                rest = &tail[2..];
            }
            None => {
                path.push(byte);
                rest = tail;
            }
        }
    }
    let separator = |b: &u8| matches!(b, b'/' | b'\\');
    // Two of them start the name of another machine, which opening the folder would connect to.
    if path.len() > FOLDER_MAX
        || path.iter().take_while(|b| separator(b)).count() > 1
        || String::from_utf8_lossy(&path).chars().any(char::is_control)
        || automounted(&path)
    {
        return None;
    }
    native(path)
}

/// True when `path` leads through a folder where looking at a name connects to that machine
/// (BR-scope-01). Read from the text alone: the disk is not touched.
fn automounted(path: &[u8]) -> bool {
    // Names that differ only in letter case are one folder on macOS.
    let is = |name: &[u8], folder: &str| {
        if cfg!(target_os = "macos") {
            String::from_utf8_lossy(name).to_lowercase() == folder.to_lowercase()
        } else {
            name == folder.as_bytes()
        }
    };
    let mut at: Vec<&[u8]> = Vec::new();
    path.split(|&b| b == b'/').any(|part| {
        match part {
            b"" | b"." => {}
            b".." => {
                at.pop();
            }
            name => at.push(name),
        }
        // macOS holds the same folders under its data volume too.
        let folders = match at[..] {
            [system, volumes, data, ..]
                if is(system, "System") && is(volumes, "Volumes") && is(data, "Data") =>
            {
                &at[3..]
            }
            _ => &at[..],
        };
        matches!(folders, [first, _, ..] if is(first, "net") || is(first, "Network"))
    })
}

fn this_machine(host: &[u8]) -> bool {
    static NAME: OnceLock<Option<String>> = OnceLock::new();
    host.is_empty()
        || host.eq_ignore_ascii_case(b"localhost")
        || NAME
            .get_or_init(machine_name)
            .as_ref()
            .is_some_and(|name| host.eq_ignore_ascii_case(name.as_bytes()))
}

fn machine_name() -> Option<String> {
    let name = if cfg!(windows) {
        std::env::var("COMPUTERNAME").ok()?
    } else if cfg!(target_os = "linux") {
        std::fs::read_to_string("/proc/sys/kernel/hostname").ok()?
    } else {
        let output = std::process::Command::new("/bin/hostname").output().ok()?;
        String::from_utf8(output.stdout).ok()?
    };
    Some(name.trim().to_owned()).filter(|name| !name.is_empty())
}

#[cfg(unix)]
fn native(path: Vec<u8>) -> Option<PathBuf> {
    use std::os::unix::ffi::OsStringExt;
    Some(std::ffi::OsString::from_vec(path).into())
}

#[cfg(windows)]
fn native(path: Vec<u8>) -> Option<PathBuf> {
    let path = String::from_utf8(path).ok()?;
    drive_path(&path).map(PathBuf::from)
}

/// `C:/Users` from `/C:/Users`. Windows takes no folder without a drive letter.
#[cfg(any(windows, test))]
fn drive_path(path: &str) -> Option<&str> {
    let path = path.strip_prefix('/')?;
    match path.as_bytes() {
        [drive, b':', b'/' | b'\\', ..] if drive.is_ascii_alphabetic() => Some(path),
        _ => None,
    }
}

/// The longest OSC sequence that the parsers are given. A clipboard copy is the longest real one.
const OSC_MAX: usize = 4 << 20;
/// For titles, which the grid's title stack keeps thousands of, and links, which every cell keeps.
const OSC_SHORT_MAX: usize = 8 << 10;

/// Follows the OSC sequences in the output. Both parsers keep such a sequence whole, so one that
/// goes on for ever must be cut.
#[derive(Default)]
pub(crate) enum OscLimit {
    #[default]
    Outside,
    Escape,
    Inside {
        len: usize,
        head: [u8; 2],
    },
}

impl OscLimit {
    /// Returns how many of `bytes` the parsers may have, and whether to then cut the sequence.
    pub(crate) fn take(&mut self, bytes: &[u8]) -> (usize, bool) {
        let mut at = 0;
        while at < bytes.len() {
            match self {
                Self::Outside => match bytes[at..].iter().position(|&b| b == 0x1b) {
                    Some(escape) => {
                        at += escape;
                        *self = Self::Escape;
                    }
                    None => break,
                },
                Self::Escape => match bytes[at] {
                    b']' => {
                        *self = Self::Inside {
                            len: 0,
                            head: [0; 2],
                        }
                    }
                    0x18 | 0x1a | 0x20..=0x7e => *self = Self::Outside,
                    _ => {}
                },
                Self::Inside { len, head } => match bytes[at] {
                    0x07 | 0x18 | 0x1a => *self = Self::Outside,
                    0x1b => *self = Self::Escape,
                    // The parsers drop the other control characters.
                    0x00..=0x1f => {}
                    byte => {
                        if let Some(first) = head.get_mut(*len) {
                            *first = byte;
                        }
                        *len += 1;
                        let short = matches!(head, [b'0' | b'2' | b'8', b';']);
                        if *len > if short { OSC_SHORT_MAX } else { OSC_MAX } {
                            *self = Self::Outside;
                            return (at, true);
                        }
                    }
                },
            }
            at += 1;
        }
        (bytes.len(), false)
    }
}

/// Where the shell is in its prompt cycle.
#[derive(Debug, Default, PartialEq, Eq, Clone, Copy)]
pub(crate) enum Phase {
    /// No marks seen: the shell has no integration.
    #[default]
    Unknown,
    Prompt,
    Input,
    Running,
    Done,
}

#[derive(Debug, Default)]
pub(crate) struct Prompt {
    pub(crate) phase: Phase,
    /// The cursor where the command line starts: line counted from the top of history, and column.
    pub(crate) start: (usize, usize),
    /// Input went to the shell and no output has answered it yet.
    pub(crate) unanswered: bool,
    /// Nothing was sent since the command line started.
    pub(crate) untouched: bool,
}

impl Prompt {
    pub(crate) fn mark(&mut self, mark: &Mark, cursor: (usize, usize)) {
        self.phase = match mark {
            Mark::Prompt => Phase::Prompt,
            Mark::Input => {
                self.start = cursor;
                self.untouched = true;
                Phase::Input
            }
            Mark::Running => Phase::Running,
            Mark::Done => Phase::Done,
            Mark::Cwd(_) | Mark::BracketedPaste => return,
        };
    }

    /// Call after a batch of output. ConPTY can pass a mark on before the text that the shell wrote
    /// ahead of it, so on Windows the command line starts where the cursor comes to rest.
    pub(crate) fn settle(&mut self, cursor: (usize, usize)) {
        self.unanswered = false;
        if cfg!(windows) && self.phase == Phase::Input && self.untouched {
            self.start = cursor;
        }
    }

    pub(crate) fn sent(&mut self) {
        self.unanswered = true;
        self.untouched = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Bug: on Windows a folder without a drive letter can name another machine.
    #[test]
    fn windows_takes_only_a_folder_with_a_drive_letter() {
        assert_eq!(drive_path("/C:/Users"), Some("C:/Users"));
        for path in ["/tmp", "/??/UNC/host/share", "/C:", "/C:Users", "/::/x"] {
            assert_eq!(drive_path(path), None, "{path}");
        }
    }

    // Bug: opening a tab in such a folder mounts, and so connects to, a machine the output named.
    #[cfg(unix)]
    #[test]
    fn a_folder_under_an_automount_root_is_not_kept() {
        for path in [
            "/net/host/x",
            "/Network/Servers/host",
            "/.//net//host",
            "/tmp/..//net/host",
            "/net/host/..",
            "/%6Eet/host",
            "/System/Volumes/Data/net/host",
        ] {
            assert_eq!(folder(format!("file://{path}").as_bytes()), None, "{path}");
        }
        for path in [
            "/net",
            "/tmp/net/x",
            "/netx/y",
            "/net/../tmp",
            "/System/Volumes/Data/net",
            "/System/Volumes/Data/tmp/x",
        ] {
            assert!(
                folder(format!("file://{path}").as_bytes()).is_some(),
                "{path}"
            );
        }
        for url in ["file:///NET/host", "file:///system/volumes/data/net/host"] {
            let ignored = folder(url.as_bytes()).is_none();
            assert_eq!(ignored, cfg!(target_os = "macos"), "{url}");
        }
    }
}
