//! PTY session: shell in a portable-pty, output fed through alacritty_terminal.

use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use alacritty_terminal::event::{Event, EventListener};
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::term::{Config, Term};
use alacritty_terminal::vte::ansi::Processor;
use portable_pty::{native_pty_system, Child, CommandBuilder, MasterPty, PtySize};

pub const PROMPT: &str = "PROMPT>";

pub type Writer = Arc<Mutex<Box<dyn Write + Send>>>;
pub type Res<T> = Result<T, String>;

pub struct Candidate {
    pub name: String,
    pub program: String,
    pub args: Vec<String>,
}

pub struct Size {
    pub cols: usize,
    pub rows: usize,
}

impl Dimensions for Size {
    fn total_lines(&self) -> usize {
        self.rows
    }
    fn screen_lines(&self) -> usize {
        self.rows
    }
    fn columns(&self) -> usize {
        self.cols
    }
}

/// Answers the terminal's own replies (cursor position, device attributes).
/// ConPTY asks for a cursor position at start-up and waits for the answer.
#[derive(Clone)]
pub struct Listener {
    writer: Writer,
}

impl EventListener for Listener {
    fn send_event(&self, event: Event) {
        if let Event::PtyWrite(text) = event {
            if let Ok(mut w) = self.writer.lock() {
                let _ = w.write_all(text.as_bytes());
                let _ = w.flush();
            }
        }
    }
}

pub struct Session {
    pub term: Term<Listener>,
    pub parser: Processor,
    pub rx: Receiver<Vec<u8>>,
    pub writer: Writer,
    pub master: Box<dyn MasterPty + Send>,
    pub child: Box<dyn Child + Send + Sync>,
}

impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.child.kill();
    }
}

pub fn e<T: std::fmt::Display>(ctx: &str) -> impl FnOnce(T) -> String + '_ {
    move |err| format!("{ctx}: {err}")
}

pub fn spawn(cand: &Candidate, cwd: Option<&PathBuf>) -> Res<Session> {
    let pair = native_pty_system()
        .openpty(PtySize {
            rows: 24,
            cols: 80,
            pixel_width: 0,
            pixel_height: 0,
        })
        .map_err(e("openpty"))?;
    let mut cmd = CommandBuilder::new(&cand.program);
    cmd.args(&cand.args);
    cmd.env("PS1", format!("{PROMPT} "));
    cmd.env("TERM", "xterm-256color");
    if cfg!(target_os = "linux") {
        cmd.env("LANG", "C.UTF-8");
        cmd.env("LC_ALL", "C.UTF-8");
    } else if cfg!(target_os = "macos") {
        cmd.env("LANG", "en_US.UTF-8");
        cmd.env("LC_ALL", "en_US.UTF-8");
    }
    if let Some(dir) = cwd {
        cmd.cwd(dir);
    }
    let child = pair.slave.spawn_command(cmd).map_err(e("spawn"))?;
    drop(pair.slave);
    let mut reader = pair.master.try_clone_reader().map_err(e("clone reader"))?;
    let writer: Writer = Arc::new(Mutex::new(
        pair.master.take_writer().map_err(e("take writer"))?,
    ));
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut buf = [0u8; 8192];
        while let Ok(n) = reader.read(&mut buf) {
            if n == 0 || tx.send(buf[..n].to_vec()).is_err() {
                break;
            }
        }
    });
    let term = Term::new(
        Config::default(),
        &Size { cols: 80, rows: 24 },
        Listener {
            writer: Arc::clone(&writer),
        },
    );
    Ok(Session {
        term,
        parser: Processor::default(),
        rx,
        writer,
        master: pair.master,
        child,
    })
}

pub fn rows(term: &Term<Listener>) -> Vec<(i32, String)> {
    let grid = term.grid();
    let mut out = Vec::new();
    for l in grid.topmost_line().0..=grid.bottommost_line().0 {
        let row = &grid[Line(l)];
        let mut s = String::new();
        for c in 0..grid.columns() {
            let cell = &row[Column(c)];
            if cell
                .flags
                .intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER)
            {
                continue;
            }
            s.push(cell.c);
            if let Some(z) = cell.zerowidth() {
                s.extend(z);
            }
        }
        out.push((l, s.trim_end().to_string()));
    }
    out
}

pub fn count_row(term: &Term<Listener>, text: &str) -> usize {
    rows(term).iter().filter(|(_, r)| r == text).count()
}

pub fn has_row(term: &Term<Listener>, text: &str) -> bool {
    count_row(term, text) > 0
}

pub fn row_starting(term: &Term<Listener>, prefix: &str) -> Option<String> {
    rows(term)
        .into_iter()
        .map(|(_, r)| r)
        .find(|r| r.starts_with(prefix))
}

pub fn dump(term: &Term<Listener>) -> String {
    let all = rows(term);
    let tail: Vec<String> = all
        .into_iter()
        .map(|(_, r)| r)
        .filter(|r| !r.is_empty())
        .collect();
    let skip = tail.len().saturating_sub(8);
    format!("grid tail: {:?}", &tail[skip..])
}

impl Session {
    pub fn feed(&mut self, bytes: &[u8]) {
        self.parser.advance(&mut self.term, bytes);
    }

    pub fn send(&self, bytes: &[u8]) -> Res<()> {
        let mut w = self
            .writer
            .lock()
            .map_err(|_| "writer poisoned".to_string())?;
        w.write_all(bytes).map_err(e("write"))?;
        w.flush().map_err(e("flush"))
    }

    pub fn line(&self, cmd: &str) -> Res<()> {
        self.send(format!("{cmd}\r").as_bytes())
    }

    pub fn pump(&mut self, dur: Duration) {
        let end = Instant::now() + dur;
        while Instant::now() < end {
            match self.rx.recv_timeout(Duration::from_millis(20)) {
                Ok(b) => self.feed(&b),
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    std::thread::sleep(Duration::from_millis(20))
                }
            }
        }
    }

    /// Feed output until `cond` holds on the grid, or fail at the deadline.
    pub fn wait(
        &mut self,
        what: &str,
        timeout: Duration,
        cond: impl Fn(&Term<Listener>) -> bool,
    ) -> Res<()> {
        let end = Instant::now() + timeout;
        loop {
            while let Ok(b) = self.rx.try_recv() {
                self.feed(&b);
            }
            if cond(&self.term) {
                return Ok(());
            }
            if Instant::now() >= end {
                return Err(format!(
                    "timeout ({timeout:?}) waiting for {what}; {}",
                    dump(&self.term)
                ));
            }
            match self.rx.recv_timeout(Duration::from_millis(20)) {
                Ok(b) => self.feed(&b),
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    std::thread::sleep(Duration::from_millis(20))
                }
            }
        }
    }

    pub fn wait_row(&mut self, text: &str, secs: u64) -> Res<()> {
        let t = text.to_string();
        self.wait(
            &format!("row {text:?}"),
            Duration::from_secs(secs),
            move |g| has_row(g, &t),
        )
    }
}

/// Spawn and wait for the prompt. Returns whether the prompt came from the
/// PS1 environment variable alone (true) or needed a typed assignment (false).
pub fn start(cand: &Candidate, cwd: Option<&PathBuf>) -> Res<(Session, bool)> {
    let mut s = spawn(cand, cwd)?;
    if s.wait_row(PROMPT, 20).is_ok() {
        return Ok((s, true));
    }
    s.send(b"PS1='PROMPT> '\r")?;
    s.wait_row(PROMPT, 5)
        .map_err(|m| format!("no prompt even after typing PS1; {m}"))?;
    Ok((s, false))
}

pub fn start_ok(cand: &Candidate, cwd: Option<&PathBuf>) -> Res<Session> {
    start(cand, cwd).map(|(s, _)| s)
}
