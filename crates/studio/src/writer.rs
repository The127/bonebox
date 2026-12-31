use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread::JoinHandle;
use std::time::Duration;

use bonebox_engine::Tape;
use bonebox_project::{FolderError, RecordingFile};

use crate::Clock;

const WRITE_EVERY: Duration = Duration::from_millis(100);
/// How long to wait for the last notes. They only stay away if the audio
/// interface is gone.
const PATIENCE: u32 = 600;

/// Copies the tape to disk while you play, so that a crash costs a moment and
/// not the take.
pub(crate) struct Writer {
    first: u64,
    stop: Sender<u64>,
    thread: JoinHandle<Written>,
}

/// What ended up on disk.
pub(crate) struct Written {
    /// The tape frame of the first sample.
    pub(crate) first: u64,
    pub(crate) samples: Vec<f32>,
    /// Set if the disk refused. The samples before that are safe.
    pub(crate) problem: Option<FolderError>,
}

impl Writer {
    pub(crate) fn start(
        tape: Arc<Tape>,
        first: u64,
        file: RecordingFile,
        clock: impl Clock,
    ) -> Self {
        let (stop, stopped) = channel();
        let copy = Copy { tape, first, file, samples: Vec::new(), clock };
        Self { first, stop, thread: std::thread::spawn(move || copy.run(&stopped)) }
    }

    /// The tape frame of the first sample.
    pub(crate) fn first(&self) -> u64 {
        self.first
    }

    /// Writes everything before the tape frame `end` and closes the file.
    pub(crate) fn finish(self, end: u64) -> Written {
        // The thread only ends on its own if the disk refused.
        let _ = self.stop.send(end);
        self.thread.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic))
    }
}

struct Copy<C> {
    tape: Arc<Tape>,
    first: u64,
    file: RecordingFile,
    samples: Vec<f32>,
    clock: C,
}

impl<C: Clock> Copy<C> {
    fn run(mut self, stopped: &Receiver<u64>) -> Written {
        let problem = loop {
            let end = match stopped.recv_timeout(WRITE_EVERY) {
                Ok(end) => break self.finish(end).err(),
                Err(RecvTimeoutError::Timeout) => self.tape.end(),
                Err(RecvTimeoutError::Disconnected) => break None,
            };
            if let Err(problem) = self.copy_until(end) {
                break Some(problem);
            }
        };
        Written { first: self.first, samples: self.samples, problem }
    }

    fn finish(&mut self, end: u64) -> Result<(), FolderError> {
        for _ in 0..PATIENCE {
            if self.tape.end() >= end {
                break;
            }
            self.clock.sleep(Duration::from_millis(5));
        }
        self.copy_until(end.min(self.tape.end()))
    }

    fn copy_until(&mut self, end: u64) -> Result<(), FolderError> {
        let next = self.first + self.samples.len() as u64;
        let Some(frames) = end.checked_sub(next).filter(|frames| *frames > 0) else {
            return Ok(());
        };
        let mut new = vec![0.0; usize::try_from(frames).expect("the tape fits in memory")];
        // This only fails if the disk was stuck for minutes. The gap stays
        // silent, so that everything after it is still in time.
        if !self.tape.read(next, &mut new) {
            new.fill(0.0);
        }
        self.file.write(&new)?;
        self.samples.extend(new);
        Ok(())
    }
}
