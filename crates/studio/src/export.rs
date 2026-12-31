use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, Mutex, PoisonError};

use bonebox_engine::{ChainSettings, DeviceKind, Part, play_through};
use bonebox_export::{Format, write};

use crate::{ExportStatus, ExportWhat, Refused};

/// The highest peak of a file, which is -1 dB. MP3 and AAC change the wave a little,
/// and need some room for that.
const PEAK: f32 = 0.891;
/// Quieter than this counts as the end, which is -66 dB.
const SILENCE: f32 = 0.0005;
/// Amps go on for a moment after the last sound.
const TAIL_SECONDS: f64 = 1.0;
/// Echoes and rooms go on for longer. What is silent at the end gets cut off.
const LONG_TAIL_SECONDS: f64 = 20.0;

/// A track with everything that makes its sound.
pub(crate) struct Source {
    pub(crate) id: u32,
    pub(crate) name: String,
    pub(crate) parts: Vec<Part>,
    pub(crate) chain: ChainSettings,
    /// Whether you hear it in the song, because it's neither muted nor next to a solo.
    pub(crate) is_in_song: bool,
}

/// An export in the background. Dropping it stops the work.
pub(crate) struct Export {
    shared: Arc<Shared>,
}

struct Shared {
    steps: usize,
    done: AtomicUsize,
    stop: AtomicBool,
    result: Mutex<Option<Result<PathBuf, String>>>,
}

/// A file that will be written.
struct Sound {
    path: PathBuf,
    title: String,
    samples: Vec<f32>,
}

impl Export {
    pub(crate) fn start(
        song: String,
        mut sources: Vec<Source>,
        sample_rate: f64,
        what: ExportWhat,
        format: Format,
        path: PathBuf,
    ) -> Result<Self, Refused> {
        sources.retain(|source| {
            let is_wanted = match what {
                ExportWhat::Mixdown => source.is_in_song,
                ExportWhat::Stems => true,
                ExportWhat::Track { id } => source.id == id,
            };
            is_wanted && end_of(source) > 0
        });
        if sources.is_empty() {
            return Err(Refused("There is nothing to export yet.".into()));
        }
        let files = if what == ExportWhat::Stems { sources.len() + 1 } else { 1 };
        let shared = Arc::new(Shared {
            steps: sources.len() + files,
            done: AtomicUsize::new(0),
            stop: AtomicBool::new(false),
            result: Mutex::new(None),
        });
        let work = Work { song, sources, sample_rate, what, format, path };
        let for_thread = Arc::clone(&shared);
        std::thread::spawn(move || {
            // Nobody waits for the result of an export that was stopped.
            if let Some(result) = work.run(&for_thread) {
                *for_thread.result.lock().unwrap_or_else(PoisonError::into_inner) = Some(result);
            }
        });
        Ok(Self { shared })
    }

    pub(crate) fn is_running(&self) -> bool {
        matches!(self.status(), ExportStatus::Running { .. })
    }

    pub(crate) fn status(&self) -> ExportStatus {
        let result = self.shared.result.lock().unwrap_or_else(PoisonError::into_inner);
        match &*result {
            Some(Ok(path)) => ExportStatus::Done { path: path.clone() },
            Some(Err(reason)) => ExportStatus::Failed { reason: reason.clone() },
            None => {
                #[expect(clippy::cast_precision_loss, reason = "there are few steps")]
                let progress =
                    self.shared.done.load(Relaxed) as f64 / self.shared.steps.max(1) as f64;
                ExportStatus::Running { progress }
            }
        }
    }
}

impl Drop for Export {
    fn drop(&mut self) {
        self.shared.stop.store(true, Relaxed);
    }
}

struct Work {
    song: String,
    sources: Vec<Source>,
    sample_rate: f64,
    what: ExportWhat,
    format: Format,
    path: PathBuf,
}

impl Work {
    /// Returns `None` if it was stopped.
    fn run(self, shared: &Shared) -> Option<Result<PathBuf, String>> {
        let tracks = self.play(shared)?;
        match self.what {
            ExportWhat::Stems => self.write_folder(tracks, shared),
            ExportWhat::Mixdown | ExportWhat::Track { .. } => {
                let mut samples = sum(tracks.iter());
                drop(tracks);
                let gain = PEAK / peak_of(&samples).max(f32::MIN_POSITIVE);
                samples.truncate(end_of_sound(&samples, self.sample_rate));
                amplify(&mut samples, gain);
                let title = match self.what {
                    ExportWhat::Track { .. } => format!("{} {}", self.song, self.sources[0].name),
                    _ => self.song.clone(),
                };
                let sound = Sound { path: self.path.clone(), title, samples };
                let written = self.write(&sound, shared)?;
                Some(written.map(|()| self.path.clone()))
            }
        }
    }

    fn tail_seconds(&self) -> f64 {
        let mut devices = self.sources.iter().flat_map(|source| &source.chain.devices);
        let rings = devices.any(|device| {
            device.is_on && matches!(device.kind, DeviceKind::Delay | DeviceKind::Reverb)
        });
        if rings { LONG_TAIL_SECONDS } else { TAIL_SECONDS }
    }

    /// Plays all tracks through their chains, each on a processor of its own.
    fn play(&self, shared: &Shared) -> Option<Vec<Vec<f32>>> {
        #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "a second")]
        let tail = (self.tail_seconds() * self.sample_rate) as usize;
        let frames = self.sources.iter().map(end_of).max().unwrap_or(0) + tail;
        let tracks = std::thread::scope(|scope| {
            let play = |source: &Source| {
                if shared.stop.load(Relaxed) {
                    return Vec::new();
                }
                let parts = source.parts.clone();
                let sound = play_through(parts, &source.chain, self.sample_rate, frames);
                shared.done.fetch_add(1, Relaxed);
                sound
            };
            let threads: Vec<_> =
                self.sources.iter().map(|source| scope.spawn(move || play(source))).collect();
            let join = |thread: std::thread::ScopedJoinHandle<'_, _>| {
                thread.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic))
            };
            threads.into_iter().map(join).collect()
        });
        (!shared.stop.load(Relaxed)).then_some(tracks)
    }

    /// Everything gets the same change in loudness and the same length. Then the files
    /// make the same song again in any other program.
    fn write_folder(
        &self,
        mut tracks: Vec<Vec<f32>>,
        shared: &Shared,
    ) -> Option<Result<PathBuf, String>> {
        let in_song = tracks.iter().zip(&self.sources).filter(|(_, source)| source.is_in_song);
        let song = sum(in_song.map(|(track, _)| track));
        let loudest = tracks.iter().chain([&song]).map(|track| peak_of(track)).fold(0.0, f32::max);
        let gain = PEAK / loudest.max(f32::MIN_POSITIVE);
        let ends = tracks.iter().chain([&song]);
        let length = ends.map(|track| end_of_sound(track, self.sample_rate)).max().unwrap_or(0);

        let folder = free_folder(&self.path, &format!("{} tracks", file_name(&self.song)));
        if let Err(error) = std::fs::create_dir(&folder) {
            return Some(Err(format!("The folder can't be made: {error}.")));
        }
        let names = self.sources.iter().map(|source| source.name.as_str());
        let titles = std::iter::once(self.song.as_str()).chain(names);
        let sounds = std::iter::once(song).chain(tracks.drain(..));
        for (number, (title, mut samples)) in titles.zip(sounds).enumerate() {
            samples.truncate(length);
            amplify(&mut samples, gain);
            let name = format!("{number:02} {}.{}", file_name(title), self.format.extension());
            let sound = Sound { path: folder.join(name), title: title.to_owned(), samples };
            match self.write(&sound, shared) {
                Some(Ok(())) => {}
                failed => {
                    // We made this folder just now, so nothing else is in it.
                    let _ = std::fs::remove_dir_all(&folder);
                    return failed.map(|failed| failed.map(|()| folder.clone()));
                }
            }
        }
        Some(Ok(folder))
    }

    fn write(&self, sound: &Sound, shared: &Shared) -> Option<Result<(), String>> {
        if shared.stop.load(Relaxed) {
            return None;
        }
        let Sound { path, title, samples } = sound;
        let written = write(path, self.format, title, samples, self.sample_rate);
        shared.done.fetch_add(1, Relaxed);
        Some(written.map_err(|error| error.to_string()))
    }
}

fn end_of(source: &Source) -> usize {
    let end = |part: &Part| usize::try_from(part.start).unwrap_or(0) + part.frames.len();
    source.parts.iter().filter(|part| !part.frames.is_empty()).map(end).max().unwrap_or(0)
}

fn sum<'a>(mut tracks: impl Iterator<Item = &'a Vec<f32>>) -> Vec<f32> {
    let mut song = tracks.next().cloned().unwrap_or_default();
    for track in tracks {
        for (sum, sample) in song.iter_mut().zip(track) {
            *sum += sample;
        }
    }
    song
}

fn peak_of(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0, |peak, sample| peak.max(sample.abs()))
}

fn amplify(samples: &mut [f32], gain: f32) {
    for sample in samples {
        *sample *= gain;
    }
}

/// A quarter of a second after the last thing that you can hear.
fn end_of_sound(samples: &[f32], sample_rate: f64) -> usize {
    let threshold = peak_of(samples) * SILENCE;
    let last = samples.iter().rposition(|sample| sample.abs() > threshold).unwrap_or(0);
    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "a moment")]
    let rest = (sample_rate / 4.0) as usize;
    (last + rest).min(samples.len())
}

fn free_folder(parent: &Path, name: &str) -> PathBuf {
    let mut folder = parent.join(name);
    let mut number = 2;
    while folder.exists() {
        folder = parent.join(format!("{name} {number}"));
        number += 1;
    }
    folder
}

fn file_name(name: &str) -> String {
    name.replace(['/', ':'], "-")
}
