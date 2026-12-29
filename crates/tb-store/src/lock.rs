//! One writer of the settings file at a time, across processes: a system lock on a file beside it.
//! The system frees the lock of a process that ends, so a lock file left behind stops nobody.

use std::fs::{self, File, OpenOptions, TryLockError};
use std::io;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use crate::file;

/// How long a save waits for a lock that is not let go.
const WAIT: Duration = Duration::from_secs(1);
const PAUSE: Duration = Duration::from_millis(5);

pub(crate) struct Lock {
    path: PathBuf,
    file: Option<File>,
}

/// Locks the settings file at `settings` until the result is dropped. `None` when that cannot be
/// done, or someone has held the lock for `WAIT`: the save then goes on without it.
pub(crate) fn hold(settings: &Path) -> Option<Lock> {
    let target = file::target(settings).ok()?;
    let mut name = target.into_os_string();
    name.push(".lock");
    let path = PathBuf::from(name);
    // A folder that cannot be made is reported by the save.
    if let Some(folder) = path.parent() {
        let _ = fs::create_dir_all(folder);
    }

    let since = Instant::now();
    let (mut busy, mut denied) = (0u32, 0u32);
    loop {
        match open(&path) {
            Ok(file) => match file.try_lock() {
                Ok(()) if still_there(&file, &path) => {
                    let file = Some(file);
                    return Some(Lock { path, file });
                }
                Ok(()) => {}
                Err(TryLockError::WouldBlock) => busy += 1,
                Err(TryLockError::Error(e)) => {
                    eprintln!("PROBE unlocked: try_lock {:?} os={:?} {e}", e.kind(), e.raw_os_error());
                    return None;
                }
            },
            // Windows, while the last holder's delete goes through.
            Err(e) if cfg!(windows) && e.kind() == io::ErrorKind::PermissionDenied => denied += 1,
            Err(e) => {
                eprintln!("PROBE unlocked: open {:?} os={:?} after {:?} {e}", e.kind(), e.raw_os_error(), since.elapsed());
                return None;
            }
        }
        if since.elapsed() >= WAIT {
            eprintln!("PROBE unlocked: timeout {:?} busy={busy} denied={denied}", since.elapsed());
            return None;
        }
        thread::sleep(PAUSE);
    }
}

fn open(path: &Path) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.write(true).create(true).truncate(false);
    // Others may read and write, not delete, so that the file cannot go while anyone has it open.
    #[cfg(windows)]
    std::os::windows::fs::OpenOptionsExt::share_mode(&mut options, 0x1 | 0x2);
    options.open(path)
}

/// False when the holder before removed the file that was just locked.
#[cfg(unix)]
fn still_there(file: &File, path: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    match (file.metadata(), fs::metadata(path)) {
        (Ok(a), Ok(b)) => (a.dev(), a.ino()) == (b.dev(), b.ino()),
        _ => false,
    }
}

#[cfg(not(unix))]
fn still_there(_: &File, _: &Path) -> bool {
    true
}

impl Drop for Lock {
    /// Removes the file, so that none is left beside the settings.
    fn drop(&mut self) {
        // Unix: removed while still locked, and a waiter sees that its file is gone. Windows: it
        // can only be removed once closed, and not while anyone else has it open.
        if cfg!(unix) {
            let _ = fs::remove_file(&self.path);
            self.file = None;
        } else {
            self.file = None;
            let _ = fs::remove_file(&self.path);
        }
    }
}
