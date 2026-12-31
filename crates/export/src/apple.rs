#![expect(unsafe_code, reason = "Audio files are a C interface")]

use std::ffi::c_void;
use std::path::Path;
use std::ptr::{self, NonNull};

use objc2_audio_toolbox::{
    AudioConverterRef, AudioConverterSetProperty, AudioFileTypeID, ExtAudioFileCreateWithURL,
    ExtAudioFileDispose, ExtAudioFileGetProperty, ExtAudioFileRef, ExtAudioFileSetProperty,
    ExtAudioFileWrite, kAudioConverterEncodeBitRate, kAudioFileFLACType, kAudioFileM4AType,
    kExtAudioFileProperty_AudioConverter, kExtAudioFileProperty_ClientDataFormat,
    kExtAudioFileProperty_ConverterConfig,
};
use objc2_core_audio_types::{
    AudioBuffer, AudioBufferList, AudioStreamBasicDescription, kAudioFormatFLAC,
    kAudioFormatFlagIsFloat, kAudioFormatFlagIsPacked, kAudioFormatLinearPCM, kAudioFormatMPEG4AAC,
};
use objc2_core_foundation::CFURL;

use crate::{ExportError, Format};

const BLOCK: usize = 8_192;
/// What `kAppleLosslessFormatFlag_24BitSourceData` stands for. FLAC uses it too.
const FLAC_24_BIT: u32 = 3;
const OVERWRITE: u32 = 1;
const AAC_BITS_PER_SECOND: u32 = 256_000;

/// Writes the formats that macOS knows how to make.
pub(crate) fn write(
    path: &Path,
    format: Format,
    samples: &[f32],
    sample_rate: f64,
) -> Result<(), ExportError> {
    let file = File::create(path, format, sample_rate)?;
    for block in samples.chunks(BLOCK) {
        file.write(block)?;
    }
    file.close()
}

struct File(ExtAudioFileRef);

impl File {
    fn create(path: &Path, format: Format, sample_rate: f64) -> Result<Self, ExportError> {
        let url = CFURL::from_file_path(path)
            .ok_or_else(|| ExportError::Encoder("the file name isn't possible".to_owned()))?;
        let (kind, encoded): (AudioFileTypeID, _) = if format == Format::Flac {
            (kAudioFileFLACType, description(kAudioFormatFLAC, FLAC_24_BIT, sample_rate, 4_096))
        } else {
            (kAudioFileM4AType, description(kAudioFormatMPEG4AAC, 0, sample_rate, 1_024))
        };
        let mut file: ExtAudioFileRef = ptr::null_mut();
        // SAFETY: All pointers outlive the call, and no channel layout is needed for
        // stereo.
        let status = unsafe {
            ExtAudioFileCreateWithURL(
                &url,
                kind,
                NonNull::from(&encoded),
                ptr::null(),
                OVERWRITE,
                NonNull::from(&mut file),
            )
        };
        check(status)?;
        // From here on, `drop` closes the file.
        let file = Self(file);

        let ours = AudioStreamBasicDescription {
            mFormatFlags: kAudioFormatFlagIsFloat | kAudioFormatFlagIsPacked,
            mBytesPerPacket: 8,
            mFramesPerPacket: 1,
            mBytesPerFrame: 8,
            mBitsPerChannel: 32,
            ..description(kAudioFormatLinearPCM, 0, sample_rate, 1)
        };
        #[expect(clippy::cast_possible_truncation, reason = "a description is small")]
        let size = size_of::<AudioStreamBasicDescription>() as u32;
        // SAFETY: The property is this type, and the file copies it during the call.
        let status = unsafe {
            ExtAudioFileSetProperty(
                file.0,
                kExtAudioFileProperty_ClientDataFormat,
                size,
                NonNull::from(&ours).cast(),
            )
        };
        check(status)?;
        if format == Format::M4a {
            file.set_bits_per_second(AAC_BITS_PER_SECOND)?;
        }
        Ok(file)
    }

    fn set_bits_per_second(&self, mut bits: u32) -> Result<(), ExportError> {
        let mut converter: AudioConverterRef = ptr::null_mut();
        #[expect(clippy::cast_possible_truncation, reason = "a pointer is small")]
        let mut size = size_of::<AudioConverterRef>() as u32;
        // SAFETY: The property is a converter, which belongs to the file, and both
        // pointers outlive the call.
        check(unsafe {
            ExtAudioFileGetProperty(
                self.0,
                kExtAudioFileProperty_AudioConverter,
                NonNull::from(&mut size),
                NonNull::from(&mut converter).cast(),
            )
        })?;
        // SAFETY: The converter was just read from the open file, and the property is a
        // u32.
        check(unsafe {
            AudioConverterSetProperty(
                converter,
                kAudioConverterEncodeBitRate,
                4,
                NonNull::from(&mut bits).cast(),
            )
        })?;
        // The file only notices the change if it's told to look at the converter again.
        let mut config: *const c_void = ptr::null();
        // SAFETY: Null is the documented value for this, and it outlives the call.
        check(unsafe {
            ExtAudioFileSetProperty(
                self.0,
                kExtAudioFileProperty_ConverterConfig,
                size,
                NonNull::from(&mut config).cast(),
            )
        })
    }

    fn write(&self, block: &[f32]) -> Result<(), ExportError> {
        let mut both: Vec<f32> = block.iter().flat_map(|sample| [*sample, *sample]).collect();
        #[expect(clippy::cast_possible_truncation, reason = "a block is small")]
        let (frames, bytes) = (block.len() as u32, size_of_val(both.as_slice()) as u32);
        let buffer = AudioBuffer {
            mNumberChannels: 2,
            mDataByteSize: bytes,
            mData: both.as_mut_ptr().cast(),
        };
        let mut buffers = AudioBufferList { mNumberBuffers: 1, mBuffers: [buffer] };
        // SAFETY: The buffer holds `frames` frames in the format that `create` set, and
        // it outlives the call.
        check(unsafe { ExtAudioFileWrite(self.0, frames, NonNull::from(&mut buffers)) })
    }

    /// Writes what is left. Unlike `drop`, it tells if that failed.
    fn close(self) -> Result<(), ExportError> {
        let file = self.0;
        std::mem::forget(self);
        // SAFETY: The file is open, and nobody uses it afterwards.
        check(unsafe { ExtAudioFileDispose(file) })
    }
}

impl Drop for File {
    fn drop(&mut self) {
        // SAFETY: The file is open, and nobody uses it afterwards.
        unsafe { ExtAudioFileDispose(self.0) };
    }
}

fn description(
    format: u32,
    flags: u32,
    sample_rate: f64,
    frames_per_packet: u32,
) -> AudioStreamBasicDescription {
    AudioStreamBasicDescription {
        mSampleRate: sample_rate,
        mFormatID: format,
        mFormatFlags: flags,
        mBytesPerPacket: 0,
        mFramesPerPacket: frames_per_packet,
        mBytesPerFrame: 0,
        mChannelsPerFrame: 2,
        mBitsPerChannel: 0,
        mReserved: 0,
    }
}

fn check(status: i32) -> Result<(), ExportError> {
    if status == 0 {
        Ok(())
    } else {
        Err(ExportError::Encoder(format!("macOS refused with the code {status}")))
    }
}
