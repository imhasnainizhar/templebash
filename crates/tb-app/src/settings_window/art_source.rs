//! Draws the user's sized pictures again from the pictures kept of them (BR-start-27), on a thread
//! of its own. Until a sharp drawing is ready, the start screen shows one resized from characters.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::thread;

use tb_core::art::{self, TextArt};
use tb_core::id::ArtId;
use tb_core::settings::Settings;
use tb_core::template::{ArtSize, ArtSource, PieceKind, SizeClass};
use tb_image::{Options, Source};
use tb_store::{keep_picture, kept_picture, picture_key};

/// A picture and the size it is wanted at.
type Wanted = (TextArt, ArtSize);

#[derive(Default)]
pub struct Pictures {
    /// The settings file, beside which the pictures are kept.
    settings: Option<PathBuf>,
    /// Pictures that are converted and not yet added: the file and its note, by key.
    converted: HashMap<String, (Vec<u8>, String)>,
    /// The thread that draws, started with the first size that wants it.
    worker: Option<(Sender<Vec<Wanted>>, Receiver<()>)>,
    asked: Vec<Wanted>,
    /// Lists sent and not yet answered.
    waiting: usize,
}

/// The sizes of the user's pictures that the template in use shows, and `dragged`.
fn wanted(settings: &Settings, dragged: Option<(&ArtSource, ArtSize)>) -> Vec<Wanted> {
    let template = settings.find_template(&settings.template);
    let sizes = [
        SizeClass::Large,
        SizeClass::Wide,
        SizeClass::Medium,
        SizeClass::Small,
    ];
    let arranged = sizes
        .into_iter()
        .filter_map(|size| template.map(|t| t.at(size).pieces))
        .flatten();
    let saved = arranged.filter_map(|piece| match &piece.kind {
        PieceKind::Art { source, size, .. } => Some((source, (*size)?)),
        PieceKind::Text(_) => None,
    });
    let theme = settings.find_theme(&settings.theme).map(|t| &t.art);
    let own = |id: &ArtId| settings.own_art.iter().find(|a| &a.id == id);
    let mut all: Vec<Wanted> = Vec::new();
    for (source, size) in dragged.into_iter().chain(saved) {
        let id = match source {
            ArtSource::Theme => theme,
            ArtSource::Piece(id) => Some(id),
        };
        let Some(whole) = id.and_then(own) else {
            continue;
        };
        // At its own size the piece itself is shown.
        if size.cells() == whole.cells() {
            continue;
        }
        let largest = art::largest(whole, &settings.own_art);
        if !all.iter().any(|(a, s)| a == largest && *s == size) {
            all.push((largest.clone(), size));
        }
    }
    all
}

/// Draws one wanted size and offers it, keeping the picture it decoded for the next one.
fn draw(settings: &std::path::Path, open: &mut Option<(String, Source, Options)>, one: &Wanted) {
    let (of, size) = one;
    if art::offered(of, *size) {
        return;
    }
    let key = picture_key(of);
    if open.as_ref().is_none_or(|(k, ..)| *k != key) {
        *open = kept_picture(settings, &key).and_then(|(png, note)| {
            Some((
                key.clone(),
                Source::open(&png).ok()?,
                Options::from_note(&note)?,
            ))
        });
    }
    let Some((_, source, options)) = open else {
        return;
    };
    let mut sharp = source.draw(options, size.columns, size.rows);
    sharp.id = of.id.clone();
    sharp.name.clone_from(&of.name);
    art::offer(of, sharp);
}

impl Pictures {
    pub fn new(settings: Option<PathBuf>) -> Self {
        Self {
            settings,
            ..Self::default()
        }
    }

    /// Takes note of the picture behind the piece `main`, which may be added.
    pub fn converted(&mut self, main: &TextArt, png: Vec<u8>, note: String) {
        self.converted.insert(picture_key(main), (png, note));
    }

    /// Writes the pictures of pieces that the settings now hold.
    pub fn keep(&mut self, settings: &Settings) -> Result<(), String> {
        let Some(path) = &self.settings else {
            return Ok(());
        };
        for art in &settings.own_art {
            let key = picture_key(art);
            if let Some((png, note)) = self.converted.get(&key) {
                keep_picture(path, &key, png, note)
                    .map_err(|e| format!("Cannot keep the picture of {}: {e}.", art.name))?;
                self.converted.remove(&key);
            }
        }
        Ok(())
    }

    /// Draws what is wanted before it returns: for the first screen of a window, which is drawn
    /// once.
    pub fn draw_now(&mut self, settings: &Settings) {
        let Some(path) = &self.settings else {
            return;
        };
        let mut open = None;
        for one in wanted(settings, None) {
            draw(path, &mut open, &one);
        }
    }

    /// Asks the thread for what is wanted and not yet drawn. True while it works.
    pub fn poll(
        &mut self,
        settings: &Settings,
        dragged: Option<(&ArtSource, ArtSize)>,
    ) -> Result<bool, String> {
        if let Some((_, done)) = &self.worker {
            loop {
                match done.try_recv() {
                    Ok(()) => self.waiting = self.waiting.saturating_sub(1),
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        self.worker = None;
                        self.waiting = 0;
                        break;
                    }
                }
            }
        }
        let mut wanted = wanted(settings, dragged);
        wanted.retain(|(of, size)| !art::offered(of, *size));
        if !wanted.is_empty() && wanted != self.asked {
            let Some(path) = self.settings.clone() else {
                return Ok(false);
            };
            if self.worker.is_none() {
                let (ask, jobs) = mpsc::channel::<Vec<Wanted>>();
                let (answer, done) = mpsc::channel();
                thread::Builder::new()
                    .name("sharp art".into())
                    .spawn(move || {
                        let mut open = None;
                        while let Ok(mut list) = jobs.recv() {
                            // Only the newest list is wanted.
                            let mut lists = 1;
                            while let Ok(newer) = jobs.try_recv() {
                                (list, lists) = (newer, lists + 1);
                            }
                            for one in &list {
                                draw(&path, &mut open, one);
                            }
                            if (0..lists).any(|_| answer.send(()).is_err()) {
                                return;
                            }
                        }
                    })
                    .map_err(|e| format!("Cannot draw the pictures: {e}."))?;
                self.worker = Some((ask, done));
            }
            if let Some((ask, _)) = &self.worker
                && ask.send(wanted.clone()).is_ok()
            {
                self.waiting += 1;
            }
            self.asked = wanted;
        }
        Ok(self.waiting > 0)
    }
}
