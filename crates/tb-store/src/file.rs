//! Reading and writing the settings file.
//!
//! A save writes a new file beside the old one and renames it over, so a reader
//! sees the old settings or the new ones, never a mix.

use std::ffi::OsString;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use tb_core::settings::{SETTINGS_VERSION, Settings};
use tb_core::theme::Theme;

use crate::LoadProblem;
use crate::edit::State;
use crate::newer::Kept;

/// The key, beside those of `Settings`, that keeps what "reset theme" goes back to.
pub(crate) const ORIGINALS: &str = "theme_originals";

#[derive(Serialize)]
struct FileOut<'a> {
    #[serde(flatten)]
    settings: &'a Settings,
    theme_originals: Vec<&'a Theme>,
}

pub(crate) struct Loaded {
    pub state: State,
    /// What a newer version wrote that is written back unread.
    pub kept: Kept,
    /// The bytes of the file, to tell later whether someone else wrote it.
    pub seen: Option<Vec<u8>>,
    pub problem: Option<LoadProblem>,
    /// Why the file must not be written. It holds something that would be lost.
    pub keep_off: Option<&'static str>,
}

pub(crate) fn load(path: &Path) -> Loaded {
    let defaults = |problem, keep_off| Loaded {
        state: State::default(),
        kept: Kept::default(),
        seen: None,
        problem,
        keep_off,
    };
    let bytes = match read(path) {
        Ok(Some(bytes)) => bytes,
        Ok(None) => return defaults(None, None),
        Err(e) => {
            return defaults(
                Some(LoadProblem::Unreadable(e)),
                Some("the settings file could not be read, so it is not overwritten"),
            );
        }
    };
    match parse(&bytes) {
        Ok((state, kept)) => Loaded {
            state,
            kept,
            seen: Some(bytes),
            problem: None,
            keep_off: None,
        },
        // Left where it is: the newer templebash still needs it.
        Err(Refused::Newer(version)) => defaults(
            Some(LoadProblem::Newer { version }),
            Some("a newer templebash wrote the settings file, so it is not overwritten"),
        ),
        Err(Refused::Damaged(reason)) => match keep_aside(path, &bytes) {
            Ok(kept_as) => defaults(Some(LoadProblem::Damaged { kept_as, reason }), None),
            Err(e) => defaults(
                Some(LoadProblem::Damaged {
                    kept_as: path.to_owned(),
                    reason: format!("{reason}; it could not be renamed: {e}"),
                }),
                Some("the damaged settings file could not be renamed, so it is not overwritten"),
            ),
        },
    }
}

/// The bytes of the file, or `None` when there is none.
pub(crate) fn read(path: &Path) -> io::Result<Option<Vec<u8>>> {
    match patiently(|| fs::read(path)) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

pub(crate) enum Refused {
    Newer(u32),
    Damaged(String),
}

pub(crate) fn parse(bytes: &[u8]) -> Result<(State, Kept), Refused> {
    let damaged = |e: serde_json::Error| Refused::Damaged(e.to_string());
    // Some editors start a file with a byte order mark.
    let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    let mut value: Value = serde_json::from_slice(bytes).map_err(damaged)?;
    if !value.is_object() {
        return Err(Refused::Damaged("it does not hold settings".into()));
    }
    if let Some(version) = value.get("version").and_then(Value::as_u64)
        && version > u64::from(SETTINGS_VERSION)
    {
        let version = u32::try_from(version).unwrap_or(u32::MAX);
        return Err(Refused::Newer(version));
    }
    let kept = Kept::take(&mut value);
    let settings = Settings::deserialize(&value).map_err(damaged)?;
    let originals = match value.get(ORIGINALS) {
        Some(list) => Vec::<Theme>::deserialize(list).map_err(damaged)?,
        None => Vec::new(),
    };
    Ok((State::loaded(settings, originals), kept))
}

/// Moves a damaged file to a name that nothing else has, and returns that name.
fn keep_aside(path: &Path, bytes: &[u8]) -> io::Result<PathBuf> {
    // A link stays where it is; the file it leads to is moved.
    let path = &target(path)?;
    let base = path
        .file_name()
        .ok_or_else(|| io::Error::other("the path names no file"))?;
    let mut n = 1u32;
    let kept = loop {
        let mut name = OsString::from(base);
        name.push(if n == 1 {
            ".damaged".to_owned()
        } else {
            format!(".damaged-{n}")
        });
        let candidate = path.with_file_name(name);
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            // Only reserves the name; the handle closes at once, for Windows.
            Ok(_) => break candidate,
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => n += 1,
            Err(e) => return Err(e),
        }
    };
    // Renaming moves whatever is there now, so a file that another window just
    // saved is kept too, not deleted.
    match patiently(|| fs::rename(path, &kept)) {
        Ok(()) => Ok(kept),
        // Another window moved it first: keep the bytes that were read.
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            fs::write(&kept, bytes)?;
            Ok(kept)
        }
        Err(e) => {
            let _ = fs::remove_file(&kept);
            Err(e)
        }
    }
}

/// Replaces the file in one step and returns what it wrote. On an error the old file is as it was.
pub(crate) fn save(path: &Path, state: &State, kept: &Kept) -> io::Result<Vec<u8>> {
    let settings = &*state.settings;
    let file = FileOut {
        settings,
        theme_originals: state.originals.values().collect(),
    };
    let mut bytes = if kept.is_empty() {
        serde_json::to_vec_pretty(&file)?
    } else {
        let mut file = serde_json::to_value(&file)?;
        kept.put_back(&mut file);
        serde_json::to_vec_pretty(&file)?
    };
    bytes.push(b'\n');

    // Write through a symlink, so that a linked settings file stays linked.
    let target = target(path)?;
    let folder = match target.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    };
    fs::create_dir_all(folder)?;
    let mut new = tempfile::NamedTempFile::new_in(folder)?;
    new.write_all(&bytes)?;
    new.as_file().sync_all()?;

    let mut waiting = Some(new);
    patiently(|| {
        let new = waiting
            .take()
            .ok_or_else(|| io::Error::other("the new file is gone"))?;
        new.persist(&target).map(drop).map_err(|e| {
            waiting = Some(e.file);
            e.error
        })
    })?;
    Ok(bytes)
}

/// The file that `path` stands for: links are followed, also to a file that is not there yet.
pub(crate) fn target(path: &Path) -> io::Result<PathBuf> {
    let mut at = path.to_owned();
    for _ in 0..40 {
        if !fs::symlink_metadata(&at).is_ok_and(|m| m.is_symlink()) {
            return Ok(at);
        }
        let to = fs::read_link(&at)?;
        at = match at.parent() {
            Some(folder) => folder.join(to),
            None => to,
        };
    }
    Err(io::Error::other("the settings link leads in a circle"))
}

/// Windows refuses for a moment while another process replaces or scans a file.
fn patiently<T>(mut attempt: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    let mut tries = 1;
    loop {
        match attempt() {
            Err(e) if e.kind() == io::ErrorKind::PermissionDenied && tries < 5 => {
                thread::sleep(Duration::from_millis(10 * tries));
                tries += 1;
            }
            result => return result,
        }
    }
}
