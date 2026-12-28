//! Prompt marks (OSC 133) and the folder report (OSC 7), and what they say about the prompt.

use std::path::PathBuf;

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
}

/// Watches the output for marks, beside the grid's own parser.
#[derive(Default)]
pub(crate) struct Scanner {
    parser: vte::Parser,
    found: Found,
}

#[derive(Default)]
struct Found(Option<Mark>);

impl Scanner {
    /// Reads up to the end of the next mark. Returns how many bytes it read, so that the caller can
    /// bring the grid to the same point before it looks at the mark.
    pub(crate) fn next(&mut self, bytes: &[u8]) -> (usize, Option<Mark>) {
        let read = self.parser.advance_until_terminated(&mut self.found, bytes);
        (read, self.found.0.take())
    }
}

impl vte::Perform for Found {
    fn osc_dispatch(&mut self, params: &[&[u8]], _bell_terminated: bool) {
        self.0 = match params {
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
        self.0.is_some()
    }
}

/// The path of a `file://host/path` URL, percent decoded. The host is not checked.
fn folder(url: &[u8]) -> Option<PathBuf> {
    let rest = url.strip_prefix(b"file://")?;
    let mut rest = &rest[rest.iter().position(|&b| b == b'/')?..];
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
    native(path)
}

#[cfg(unix)]
fn native(path: Vec<u8>) -> Option<PathBuf> {
    use std::os::unix::ffi::OsStringExt;
    Some(std::ffi::OsString::from_vec(path).into())
}

#[cfg(windows)]
fn native(path: Vec<u8>) -> Option<PathBuf> {
    let path = String::from_utf8(path).ok()?;
    // `/C:/Users` is `C:/Users`.
    let drive = path.as_bytes().get(2) == Some(&b':');
    Some(if drive { path[1..].into() } else { path.into() })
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
            Mark::Cwd(_) => return,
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
