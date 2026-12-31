use std::fs::File;
use std::io::BufWriter;
use std::path::Path;

use hound::{SampleFormat, WavReader, WavSpec, WavWriter};

use crate::FolderError;

/// A recording that is being written to disk.
pub struct RecordingFile {
    writer: WavWriter<BufWriter<File>>,
}

impl RecordingFile {
    pub(crate) fn create(path: &Path, sample_rate: f64) -> Result<Self, FolderError> {
        #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "in range")]
        let sample_rate = sample_rate.round() as u32;
        let spec = WavSpec {
            channels: 1,
            sample_rate,
            bits_per_sample: 32,
            sample_format: SampleFormat::Float,
        };
        Ok(Self { writer: WavWriter::create(path, spec)? })
    }

    /// Adds samples and makes sure that they survive a crash of the app.
    ///
    /// # Errors
    ///
    /// Fails if the disk is full or gone.
    pub fn write(&mut self, samples: &[f32]) -> Result<(), FolderError> {
        for &sample in samples {
            self.writer.write_sample(sample)?;
        }
        Ok(self.writer.flush()?)
    }
}

pub(crate) fn read(path: &Path) -> Result<Vec<f32>, FolderError> {
    let reader = WavReader::open(path)?;
    Ok(reader.into_samples::<f32>().collect::<Result<_, _>>()?)
}
