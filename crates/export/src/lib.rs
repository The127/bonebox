//! Writes sound files that other programs can play.

mod apple;
mod mp3;

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::{fmt, fs, io};

use hound::{SampleFormat, WavSpec, WavWriter};
use serde::{Deserialize, Serialize};

/// The kind of a sound file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Format {
    /// Plays everywhere. 320 kbit/s, the best that there is.
    Mp3,
    /// Every program for music reads it. 24 bit, and nothing gets lost.
    Wav,
    /// Nothing gets lost either, but it's about half as big.
    Flac,
    /// For Apple devices. 256 kbit/s AAC.
    M4a,
}

impl Format {
    /// The end of the file name, without the dot.
    #[must_use]
    pub fn extension(self) -> &'static str {
        match self {
            Self::Mp3 => "mp3",
            Self::Wav => "wav",
            Self::Flac => "flac",
            Self::M4a => "m4a",
        }
    }
}

/// Why a file couldn't be written.
#[derive(Debug)]
pub enum ExportError {
    /// The disk refused.
    Disk(io::Error),
    /// The program that makes the format refused.
    Encoder(String),
}

impl fmt::Display for ExportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Disk(error) => write!(f, "The file can't be written: {error}."),
            Self::Encoder(problem) => write!(f, "The sound can't be written: {problem}."),
        }
    }
}

impl std::error::Error for ExportError {}

impl From<io::Error> for ExportError {
    fn from(error: io::Error) -> Self {
        Self::Disk(error)
    }
}

impl From<hound::Error> for ExportError {
    fn from(error: hound::Error) -> Self {
        match error {
            hound::Error::IoError(error) => Self::Disk(error),
            other => Self::Encoder(other.to_string()),
        }
    }
}

/// Writes a sound with one channel. It plays on both speakers.
///
/// The file only gets its name once it's complete, so nobody ever finds half of one.
///
/// # Errors
///
/// Fails if the disk is full or gone, or if the format can't hold the sample rate.
pub fn write(
    path: &Path,
    format: Format,
    title: &str,
    samples: &[f32],
    sample_rate: f64,
) -> Result<(), ExportError> {
    let unfinished = unfinished(path);
    let written = match format {
        Format::Mp3 => mp3::write(&unfinished, title, samples, sample_rate),
        Format::Wav => write_wav(&unfinished, samples, sample_rate),
        Format::Flac | Format::M4a => apple::write(&unfinished, format, samples, sample_rate),
    };
    let finished = written.and_then(|()| Ok(fs::rename(&unfinished, path)?));
    if finished.is_err() {
        // It's our own file, and there may not even be one.
        let _ = fs::remove_file(&unfinished);
    }
    finished
}

/// Next to the real one, because a file can't be renamed to another disk.
fn unfinished(path: &Path) -> PathBuf {
    let mut name = OsString::from(".unfinished ");
    name.push(path.file_name().unwrap_or_default());
    path.with_file_name(name)
}

fn write_wav(path: &Path, samples: &[f32], sample_rate: f64) -> Result<(), ExportError> {
    let spec = WavSpec {
        channels: 2,
        sample_rate: whole(sample_rate),
        bits_per_sample: 24,
        sample_format: SampleFormat::Int,
    };
    let mut writer = WavWriter::create(path, spec)?;
    for sample in samples {
        #[expect(clippy::cast_possible_truncation, reason = "it's within 24 bits")]
        let sample = (f64::from(sample.clamp(-1.0, 1.0)) * 8_388_607.0).round() as i32;
        writer.write_sample(sample)?;
        writer.write_sample(sample)?;
    }
    Ok(writer.finalize()?)
}

fn whole(sample_rate: f64) -> u32 {
    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "in range")]
    let whole = sample_rate.round() as u32;
    whole
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f64 = 44_100.0;

    /// Two seconds of an A.
    #[expect(clippy::cast_possible_truncation, reason = "test signal")]
    fn tone() -> Vec<f32> {
        (0_u32..88_200)
            .map(|n| ((f64::from(n) * 440.0 * std::f64::consts::TAU / RATE).sin() * 0.5) as f32)
            .collect()
    }

    #[test]
    fn every_format_says_what_it_is() {
        // arrange
        let folder = tempfile::tempdir().unwrap();
        let starts: [(Format, usize, &[u8]); 4] = [
            (Format::Mp3, 0, b"ID3"),
            (Format::Wav, 0, b"RIFF"),
            (Format::Flac, 0, b"fLaC"),
            (Format::M4a, 4, b"ftyp"),
        ];

        for (format, place, start) in starts {
            // act
            let path = folder.path().join("Let Go").with_extension(format.extension());
            write(&path, format, "Let Go", &tone(), RATE).unwrap();

            // assert
            let file = fs::read(&path).unwrap();
            assert_eq!(&file[place..place + start.len()], start, "{format:?}");
            assert!(file.len() > 10_000, "{format:?} has {} bytes", file.len());
        }
        assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 4, "nothing else is left");
    }

    #[test]
    fn a_wav_file_has_every_sample() {
        // arrange
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("a.wav");

        // act
        write(&path, Format::Wav, "", &[0.5, -1.0, 2.0], RATE).unwrap();

        // assert
        let mut reader = hound::WavReader::open(path).unwrap();
        let samples: Vec<i32> = reader.samples().map(Result::unwrap).collect();
        let (half, full) = (4_194_304, 8_388_607);
        assert_eq!(samples, [half, half, -full, -full, full, full]);
    }

    #[test]
    fn a_failed_export_leaves_the_old_file_alone() {
        // arrange
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("song.mp3");
        fs::write(&path, "the old one").unwrap();

        // act
        let result = write(&path, Format::Mp3, "", &tone(), 12_345.0);

        // assert
        assert!(result.is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "the old one");
        assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 1);
    }
}
