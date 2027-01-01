use std::ffi::c_void;
use std::ptr::NonNull;
use std::slice;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

use objc2_core_audio::{
    AudioConvertHostTimeToNanos, AudioDeviceCreateIOProcID, AudioDeviceDestroyIOProcID,
    AudioDeviceIOProcID, AudioDeviceStart, AudioDeviceStop, AudioObjectID,
};
use objc2_core_audio_types::{AudioBuffer, AudioBufferList, AudioTimeStamp};

use super::error::{EngineError, check};
use crate::processor::Processor;

/// The running callback of a device. Dropping it stops the sound.
pub(super) struct RunningIo {
    device: AudioObjectID,
    callback: AudioDeviceIOProcID,
    /// Comes from `Box::into_raw` and belongs to the audio thread while it runs.
    context: NonNull<Context>,
}

// SAFETY: The audio thread owns the context's processor. Other threads only read
// its atomic counter, and the rest are plain handles.
unsafe impl Send for RunningIo {}

struct Context {
    processor: Processor,
    /// Without an interface there is nothing to listen to.
    has_input: bool,
    first_output_channel: usize,
    block_delay_nanos: AtomicU64,
}

impl RunningIo {
    pub(super) fn start(
        device: AudioObjectID,
        has_input: bool,
        first_output_channel: usize,
        processor: Processor,
    ) -> Result<Self, EngineError> {
        let context = NonNull::from(Box::leak(Box::new(Context {
            processor,
            has_input,
            first_output_channel,
            block_delay_nanos: AtomicU64::new(0),
        })));

        let mut callback: AudioDeviceIOProcID = None;
        // SAFETY: `on_block` has the signature Core Audio wants, and the context
        // lives until `drop` has removed the callback.
        let created = unsafe {
            AudioDeviceCreateIOProcID(
                device,
                Some(on_block),
                context.as_ptr().cast(),
                NonNull::from(&mut callback),
            )
        };
        // From here on, `drop` cleans up when a step fails.
        let io = Self { device, callback, context };
        check("connect to the audio devices", created)?;

        // SAFETY: The callback was just created for this device.
        check("start the audio devices", unsafe { AudioDeviceStart(device, callback) })?;
        Ok(io)
    }

    pub(super) fn block_delay_ms(&self) -> Option<f64> {
        // SAFETY: The context lives as long as `self`. This makes a reference to
        // the atomic only, never to the processor that the audio thread changes.
        let nanos = unsafe { (*self.context.as_ptr()).block_delay_nanos.load(Relaxed) };
        #[expect(clippy::cast_precision_loss, reason = "a delay is far below 2^52 ns")]
        let ms = nanos as f64 / 1_000_000.0;
        (nanos > 0).then_some(ms)
    }
}

impl Drop for RunningIo {
    fn drop(&mut self) {
        if self.callback.is_some() {
            // SAFETY: The callback belongs to this device. After both calls Core
            // Audio doesn't use the context any more.
            unsafe {
                AudioDeviceStop(self.device, self.callback);
                AudioDeviceDestroyIOProcID(self.device, self.callback);
            }
        }
        // SAFETY: The pointer comes from a leaked box, and nobody else has it now.
        drop(unsafe { Box::from_raw(self.context.as_ptr()) });
    }
}

unsafe extern "C-unwind" fn on_block(
    _device: AudioObjectID,
    now: NonNull<AudioTimeStamp>,
    input: NonNull<AudioBufferList>,
    input_time: NonNull<AudioTimeStamp>,
    output: NonNull<AudioBufferList>,
    output_time: NonNull<AudioTimeStamp>,
    context: *mut c_void,
) -> i32 {
    // SAFETY: Core Audio passes the context from `start`, calls this from one
    // thread at a time, and keeps all buffers valid until we return. The two
    // fields are borrowed on their own, because other threads read the counter.
    unsafe {
        let context = context.cast::<Context>();
        let processor = &mut (*context).processor;
        let block_delay = &(*context).block_delay_nanos;
        let first_output = (*context).first_output_channel;

        let has_input = (*context).has_input;
        // Without an input, macOS doesn't promise a time for it.
        let heard = if has_input { input_time } else { now }.as_ref().mHostTime;
        let played = output_time.as_ref().mHostTime;
        block_delay.store(AudioConvertHostTimeToNanos(played.saturating_sub(heard)), Relaxed);

        let input = Channels::new(input);
        let mut output = Channels::new(output);
        output.silence();
        processor.process(
            output.frames(),
            |frame, channel| if has_input { input.read(frame, channel) } else { 0.0 },
            |frame, sample| {
                output.write(frame, first_output, sample);
                output.write(frame, first_output + 1, sample);
            },
        );
    }
    0
}

/// The channels of all buffers in a list, counted through. Each device of a
/// combined device has its own buffers, with its channels interleaved.
struct Channels<'a> {
    buffers: &'a [AudioBuffer],
}

impl Channels<'_> {
    /// # Safety
    ///
    /// The list and its buffers must stay valid and hold 32 bit floats, and
    /// nothing else may use the buffers in the meantime.
    unsafe fn new(list: NonNull<AudioBufferList>) -> Self {
        // SAFETY: The list has `mNumberBuffers` entries behind each other, also
        // when that is more than the one the C type declares.
        let buffers = unsafe {
            let count = (*list.as_ptr()).mNumberBuffers as usize;
            let first = (&raw const (*list.as_ptr()).mBuffers).cast::<AudioBuffer>();
            slice::from_raw_parts(first, count)
        };
        Self { buffers }
    }

    fn frames(&self) -> usize {
        self.buffers.iter().map(frames_of).max().unwrap_or(0)
    }

    fn silence(&mut self) {
        for buffer in self.buffers.iter().filter(|buffer| !buffer.mData.is_null()) {
            // SAFETY: `new` requires a valid buffer of this size.
            unsafe { buffer.mData.write_bytes(0, buffer.mDataByteSize as usize) };
        }
    }

    fn read(&self, frame: usize, channel: usize) -> f32 {
        // SAFETY: `find` only returns places inside of a valid buffer.
        self.find(frame, channel).map_or(0.0, |sample| unsafe { sample.read() })
    }

    fn write(&mut self, frame: usize, channel: usize, value: f32) {
        if let Some(sample) = self.find(frame, channel) {
            // SAFETY: `find` only returns places inside of a valid buffer.
            unsafe { sample.write(value) };
        }
    }

    fn find(&self, frame: usize, mut channel: usize) -> Option<*mut f32> {
        for buffer in self.buffers {
            let channels = buffer.mNumberChannels as usize;
            if channel < channels {
                let inside = frame < frames_of(buffer) && !buffer.mData.is_null();
                // SAFETY: The place is inside of the buffer.
                return inside.then(|| unsafe {
                    buffer.mData.cast::<f32>().add(frame * channels + channel)
                });
            }
            channel -= channels;
        }
        None
    }
}

fn frames_of(buffer: &AudioBuffer) -> usize {
    let frame_bytes = buffer.mNumberChannels as usize * size_of::<f32>();
    (buffer.mDataByteSize as usize).checked_div(frame_bytes).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[repr(C)]
    struct TwoBuffers {
        count: u32,
        buffers: [AudioBuffer; 2],
    }

    fn buffer(samples: &mut [f32], channels: u32) -> AudioBuffer {
        AudioBuffer {
            mNumberChannels: channels,
            mDataByteSize: u32::try_from(size_of_val(samples)).unwrap(),
            mData: samples.as_mut_ptr().cast(),
        }
    }

    #[test]
    fn counts_channels_across_the_buffers_of_both_devices() {
        // arrange
        let mut interface = [1.0, 2.0, 3.0, 4.0];
        let mut speakers = [5.0, 6.0, 7.0, 8.0];
        let mut list =
            TwoBuffers { count: 2, buffers: [buffer(&mut interface, 2), buffer(&mut speakers, 2)] };

        // act
        // SAFETY: The list and both arrays live until the end of the test.
        let mut channels = unsafe { Channels::new(NonNull::from(&mut list).cast()) };
        channels.write(1, 2, 9.0);

        // assert
        assert_eq!(channels.frames(), 2);
        assert_eq!((channels.read(1, 1), channels.read(0, 3)), (4.0, 6.0));
        assert_eq!(channels.read(1, 2), 9.0);
        assert_eq!((channels.read(2, 0), channels.read(0, 4)), (0.0, 0.0));
    }
}
