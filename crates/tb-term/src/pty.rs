//! The pseudo terminal and the three threads of a view: read, write, and watch the shell.

use std::io::{Read, Write};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, SyncSender};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

use portable_pty::{Child, CommandBuilder, MasterPty, PtySize, native_pty_system};
use tb_core::geom::GridSize;

use crate::{ExitStatus, ShellCommand, TermError, Waker};

/// Output waiting to be drawn is at most this many reads of `READ_SIZE` bytes. A full queue stops
/// the reader, and with it the program (NF-scope-05).
const QUEUE: usize = 64;
const READ_SIZE: usize = 32 * 1024;
/// Replies to the program are dropped while this much input waits to be written.
const REPLY_LIMIT: usize = 1 << 20;
const TICK: Duration = Duration::from_millis(20);
/// How long the last output of an exited shell may take to arrive.
const LAST_OUTPUT: Duration = Duration::from_millis(200);
/// The longest a drop waits for the shell to die.
const KILL_WAIT: Duration = Duration::from_secs(1);

/// What the threads and the view both see.
pub(crate) struct Shared {
    waker: Waker,
    woken: AtomicBool,
    /// Set by the watcher once, when the shell ended on its own.
    pub(crate) exit: OnceLock<(ExitStatus, Instant)>,
    /// The view was dropped and the shell is gone.
    reaped: AtomicBool,
    /// When the grid must end a synchronized update that the program did not end.
    pub(crate) sync_deadline: Mutex<Option<Instant>>,
    /// When the view has a new size to draw.
    pub(crate) settle_deadline: Mutex<Option<Instant>>,
}

impl Shared {
    /// Calls the waker, once until the next `polled`.
    pub(crate) fn wake(&self) {
        if !self.woken.swap(true, Ordering::AcqRel) {
            (self.waker)();
        }
    }

    pub(crate) fn polled(&self) {
        self.woken.store(false, Ordering::Release);
    }
}

struct Stop {
    master: Option<Box<dyn MasterPty + Send>>,
    killed: Sender<()>,
}

pub(crate) struct Pty {
    pub(crate) shared: Arc<Shared>,
    /// `None` only while the view drops.
    output: Option<Receiver<Vec<u8>>>,
    input: Sender<Vec<u8>>,
    pending_input: Arc<AtomicUsize>,
    master: Option<Box<dyn MasterPty + Send>>,
    stop: Sender<Stop>,
    #[cfg_attr(not(any(unix, windows)), allow(dead_code))]
    pid: Option<u32>,
    #[cfg(windows)]
    program: std::path::PathBuf,
    /// The last look for the shell's children, which new input makes old.
    #[cfg(windows)]
    looked: std::cell::Cell<Option<(Instant, bool)>>,
}

fn pty_size(size: GridSize) -> PtySize {
    PtySize {
        rows: size.rows,
        cols: size.cols,
        pixel_width: 0,
        pixel_height: 0,
    }
}

fn pty_error(error: impl std::fmt::Display) -> TermError {
    TermError::Pty(error.to_string())
}

impl Pty {
    pub(crate) fn spawn(
        command: &ShellCommand,
        size: GridSize,
        waker: Waker,
    ) -> Result<Self, TermError> {
        let mut builder = CommandBuilder::new(&command.program);
        builder.args(&command.args);
        builder.env("TERM", "xterm-256color");
        builder.env("COLORTERM", "truecolor");
        builder.env("TERM_PROGRAM", "templebash");
        builder.env_remove("COLUMNS");
        builder.env_remove("LINES");
        for (key, value) in &command.env {
            builder.env(key, value);
        }
        if let Some(dir) = &command.cwd {
            builder.cwd(dir);
        }

        let pair = native_pty_system()
            .openpty(pty_size(size))
            .map_err(pty_error)?;
        // Before the shell starts, so that a failure here leaves nothing running.
        let reader = pair.master.try_clone_reader().map_err(pty_error)?;
        let writer = pair.master.take_writer().map_err(pty_error)?;
        let child = pair
            .slave
            .spawn_command(builder)
            .map_err(|e| TermError::Spawn {
                program: command.program.clone(),
                reason: format!("{e:#}"),
            })?;
        drop(pair.slave);

        let shared = Arc::new(Shared {
            waker,
            woken: AtomicBool::new(false),
            exit: OnceLock::new(),
            reaped: AtomicBool::new(false),
            sync_deadline: Mutex::new(None),
            settle_deadline: Mutex::new(None),
        });
        let pid = child.process_id();
        let (output_tx, output) = mpsc::sync_channel(QUEUE);
        let (input, input_rx) = mpsc::channel();
        let (stop, stop_rx) = mpsc::channel();
        let (eof_tx, eof) = mpsc::channel();
        let pending_input = Arc::new(AtomicUsize::new(0));

        let read_shared = Arc::clone(&shared);
        thread::spawn(move || {
            read(reader, output_tx, &read_shared);
            let _ = eof_tx.send(());
        });
        let written = Arc::clone(&pending_input);
        thread::spawn(move || write(writer, input_rx, &written));
        let watch_shared = Arc::clone(&shared);
        thread::spawn(move || watch(child, stop_rx, eof, &watch_shared));

        Ok(Self {
            shared,
            output: Some(output),
            input,
            pending_input,
            master: Some(pair.master),
            stop,
            pid,
            #[cfg(windows)]
            program: command.program.clone(),
            #[cfg(windows)]
            looked: Default::default(),
        })
    }

    /// The next output of the program, if any waits.
    pub(crate) fn read_output(&self) -> Option<Vec<u8>> {
        self.output.as_ref()?.try_recv().ok()
    }

    /// Queues input. Never blocks, however slowly the program reads.
    pub(crate) fn write(&self, bytes: Vec<u8>) -> Result<(), TermError> {
        if self.shared.exit.get().is_some() {
            return Err(TermError::Exited);
        }
        #[cfg(windows)]
        self.looked.set(None);
        self.pending_input.fetch_add(bytes.len(), Ordering::AcqRel);
        self.input.send(bytes).map_err(|_| TermError::Exited)
    }

    /// An answer to a question from the program.
    pub(crate) fn reply(&self, text: String) {
        if self.pending_input.load(Ordering::Acquire) < REPLY_LIMIT {
            let _ = self.write(text.into_bytes());
        }
    }

    pub(crate) fn resize(&self, size: GridSize) -> Result<(), TermError> {
        match &self.master {
            Some(master) => master.resize(pty_size(size)).map_err(pty_error),
            None => Err(TermError::Exited),
        }
    }

    /// The process group in front of the terminal. Only Unix has them.
    pub(crate) fn front(&self) -> Option<u32> {
        #[cfg(unix)]
        {
            let front = self.master.as_ref().and_then(|m| m.process_group_leader());
            front.and_then(|f| u32::try_from(f).ok())
        }
        #[cfg(not(unix))]
        {
            None
        }
    }

    /// True when the terminal belongs to a program that the shell started.
    #[cfg(not(windows))]
    pub(crate) fn other_program_in_front(&self) -> bool {
        self.front()
            .is_some_and(|f| self.pid.is_some_and(|p| f != p))
    }

    /// True when the shell has a child process, or that cannot be told.
    #[cfg(windows)]
    pub(crate) fn other_program_in_front(&self) -> bool {
        // The app may ask many times while its menu is open.
        const FRESH: Duration = Duration::from_millis(200);
        if let Some((at, runs)) = self.looked.get()
            && at.elapsed() < FRESH
        {
            return runs;
        }
        let runs = crate::children::program_runs(self.pid, &self.program);
        self.looked.set(Some((Instant::now(), runs)));
        runs
    }
}

impl Drop for Pty {
    fn drop(&mut self) {
        // Unblocks the reader, which now reads and discards: on macOS a shell cannot finish
        // exiting while its output waits, and ConPTY cannot close.
        self.output = None;
        let (killed, done) = mpsc::channel();
        let stop = Stop {
            master: self.master.take(),
            killed,
        };
        // The input channel closes after this, when the shell is gone: the writer's last act sends
        // a line break and end of file, which must not run a half typed command.
        if self.stop.send(stop).is_ok() {
            let _ = done.recv_timeout(KILL_WAIT);
        }
    }
}

fn read(mut reader: Box<dyn Read + Send>, output: SyncSender<Vec<u8>>, shared: &Shared) {
    let mut buf = vec![0; READ_SIZE];
    let mut open = true;
    loop {
        match reader.read(&mut buf) {
            Ok(0) => break,
            Ok(n) if open => {
                open = output.send(buf[..n].to_vec()).is_ok();
                if open {
                    shared.wake();
                }
            }
            // Once the shell is gone, closing our end hangs up whatever still writes to the
            // terminal. ConPTY ends the output by itself.
            Ok(_) if !cfg!(windows) && shared.reaped.load(Ordering::Acquire) => break,
            Ok(_) => {}
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(_) => break,
        }
    }
}

fn write(mut writer: Box<dyn Write + Send>, input: Receiver<Vec<u8>>, pending: &AtomicUsize) {
    let mut broken = false;
    // The writer stays until the view drops the channel: dropping it writes to the terminal.
    for bytes in input {
        if !broken {
            broken = writer
                .write_all(&bytes)
                .and_then(|()| writer.flush())
                .is_err();
        }
        pending.fetch_sub(bytes.len(), Ordering::AcqRel);
    }
}

fn watch(
    mut child: Box<dyn Child + Send + Sync>,
    stop: Receiver<Stop>,
    eof: Receiver<()>,
    shared: &Shared,
) {
    let status = loop {
        match stop.recv_timeout(TICK) {
            Ok(stop) => {
                // Unix asks with SIGHUP and then kills.
                let _ = child.kill();
                let _ = child.wait();
                shared.reaped.store(true, Ordering::Release);
                let _ = stop.killed.send(());
                // Closing ConPTY can block, so it happens after the answer.
                drop(stop.master);
                return;
            }
            Err(RecvTimeoutError::Disconnected) => return,
            Err(RecvTimeoutError::Timeout) => {}
        }
        // ConPTY gives no end of output while it is open, so ask the process.
        if let Ok(Some(status)) = child.try_wait() {
            break ExitStatus {
                code: status.exit_code(),
            };
        }
        let due = |deadline: &Mutex<Option<Instant>>| {
            deadline
                .lock()
                .is_ok_and(|mut d| d.take_if(|at| *at <= Instant::now()).is_some())
        };
        // Both are asked, so that neither is left behind.
        if due(&shared.sync_deadline) | due(&shared.settle_deadline) {
            shared.wake();
        }
    };
    let _ = eof.recv_timeout(LAST_OUTPUT);
    let _ = shared.exit.set((status, Instant::now()));
    shared.wake();
    if let Ok(stop) = stop.recv() {
        shared.reaped.store(true, Ordering::Release);
        let _ = stop.killed.send(());
        drop(stop.master);
    }
}
