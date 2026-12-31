#![expect(unsafe_code, reason = "Audio units are a C interface")]
//! Plays notes with the synthesizer of macOS, faster than real time.

use std::ffi::c_void;
use std::ptr::{self, NonNull};
use std::sync::{Mutex, PoisonError};

use objc2_audio_toolbox::{
    AudioComponentDescription, AudioComponentFindNext, AudioComponentInstanceNew, AudioUnit,
    AudioUnitInitialize, AudioUnitPropertyID, AudioUnitRender, AudioUnitReset, AudioUnitScope,
    AudioUnitSetProperty, MusicDeviceMIDIEvent, kAudioUnitManufacturer_Apple,
    kAudioUnitProperty_OfflineRender, kAudioUnitProperty_StreamFormat, kAudioUnitScope_Global,
    kAudioUnitScope_Output, kAudioUnitSubType_DLSSynth, kAudioUnitType_MusicDevice,
    kMusicDeviceProperty_UsesInternalReverb,
};
use objc2_core_audio_types::{
    AudioBuffer, AudioBufferList, AudioStreamBasicDescription, AudioTimeStamp, AudioTimeStampFlags,
    SMPTETime, kAudioFormatFlagIsFloat, kAudioFormatFlagIsNonInterleaved, kAudioFormatFlagIsPacked,
    kAudioFormatLinearPCM,
};

const BLOCK: usize = 512;
/// How long the last note may ring.
const TAIL_SECONDS: f64 = 1.5;
/// As loud as a well recorded instrument, so that a track doesn't jump when a
/// recording takes over.
const PEAK: f32 = 0.25;

/// A note, with its place in frames.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SynthNote {
    /// As a MIDI number.
    pub pitch: u8,
    /// Its first frame.
    pub start: usize,
    /// Where it's let go.
    pub end: usize,
    /// How hard it's played, from 1 to 127.
    pub velocity: u8,
}

/// Plays notes into a recording that starts at frame 0. `program` is the sound, as
/// a General MIDI number. Returns `None` if macOS has no synthesizer.
#[must_use]
pub fn render(program: u8, notes: &[SynthNote], sample_rate: f64) -> Option<Vec<f32>> {
    let last = notes.iter().map(|note| note.end).max()?;
    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "a short time")]
    let length = last + (TAIL_SECONDS * sample_rate) as usize;

    let mut events: Vec<(usize, [u32; 3])> = Vec::with_capacity(notes.len() * 2);
    for note in notes {
        let pitch = u32::from(note.pitch.min(127));
        let velocity = u32::from(note.velocity.clamp(1, 127));
        events.push((note.start, [0x90, pitch, velocity]));
        events.push((note.end.max(note.start + 1), [0x80, pitch, 0]));
    }
    // A note that ends has to end before the same one starts again.
    events.sort_by_key(|(frame, event)| (*frame, event[0]));

    let mut synths = SYNTHS.lock().unwrap_or_else(PoisonError::into_inner);
    let fits = |synth: &Synth| (synth.sample_rate - sample_rate).abs() < 1.0;
    let index = if let Some(index) = synths.iter().position(fits) {
        index
    } else {
        synths.push(Synth::new(sample_rate)?);
        synths.len() - 1
    };
    let mut out = synths[index].play(program, &events, length)?;
    drop(synths);
    out.truncate(length);

    let peak = out.iter().fold(0.0_f32, |peak, sample| peak.max(sample.abs()));
    if peak > 0.0 {
        for sample in &mut out {
            *sample *= PEAK / peak;
        }
    }
    Some(out)
}

/// The open synthesizers, one for each sample rate.
///
/// Whoever uses one holds the lock all the time. The synthesizer of macOS shares its
/// sounds between all instances and crashes if two threads use it at once, even with
/// an instance for each. They are never closed, because opening one takes a while.
static SYNTHS: Mutex<Vec<Synth>> = Mutex::new(Vec::new());

/// Quieter than anything you can hear.
const SILENCE: f32 = 1e-5;

struct Synth {
    unit: AudioUnit,
    sample_rate: f64,
    frame: f64,
    left: [f32; BLOCK],
    right: [f32; BLOCK],
}

/// Like `AudioBufferList`, but with room for two channels.
#[repr(C)]
struct StereoBuffers {
    count: u32,
    buffers: [AudioBuffer; 2],
}

// SAFETY: The lock around it lets only one thread at a time use it, and it isn't bound
// to the thread that opened it.
unsafe impl Send for Synth {}

impl Synth {
    fn new(sample_rate: f64) -> Option<Self> {
        let mut wanted = AudioComponentDescription {
            componentType: kAudioUnitType_MusicDevice,
            componentSubType: kAudioUnitSubType_DLSSynth,
            componentManufacturer: kAudioUnitManufacturer_Apple,
            componentFlags: 0,
            componentFlagsMask: 0,
        };
        // SAFETY: The description outlives the call, and null means "from the start".
        let component =
            unsafe { AudioComponentFindNext(ptr::null_mut(), NonNull::from(&mut wanted)) };
        if component.is_null() {
            return None;
        }
        let mut unit: AudioUnit = ptr::null_mut();
        // SAFETY: The component was just found, and `unit` outlives the call.
        let status = unsafe { AudioComponentInstanceNew(component, NonNull::from(&mut unit)) };
        if status != 0 || unit.is_null() {
            return None;
        }
        let synth = Self { unit, sample_rate, frame: 0.0, left: [0.0; BLOCK], right: [0.0; BLOCK] };

        let format = AudioStreamBasicDescription {
            mSampleRate: sample_rate,
            mFormatID: kAudioFormatLinearPCM,
            mFormatFlags: kAudioFormatFlagIsFloat
                | kAudioFormatFlagIsPacked
                | kAudioFormatFlagIsNonInterleaved,
            mBytesPerPacket: 4,
            mFramesPerPacket: 1,
            mBytesPerFrame: 4,
            mChannelsPerFrame: 2,
            mBitsPerChannel: 32,
            mReserved: 0,
        };
        let is_set = synth.set(kAudioUnitProperty_StreamFormat, kAudioUnitScope_Output, &format)
            && synth.set(kAudioUnitProperty_OfflineRender, kAudioUnitScope_Global, &1_u32)
            && synth.set(kMusicDeviceProperty_UsesInternalReverb, kAudioUnitScope_Global, &0_u32);
        // SAFETY: The unit is alive as long as this program.
        (is_set && unsafe { AudioUnitInitialize(synth.unit) } == 0).then_some(synth)
    }

    fn play(
        &mut self,
        program: u8,
        events: &[(usize, [u32; 3])],
        length: usize,
    ) -> Option<Vec<f32>> {
        // The last track may still ring.
        // SAFETY: The unit is alive as long as this program.
        if unsafe { AudioUnitReset(self.unit, kAudioUnitScope_Global, 0) } != 0 {
            return None;
        }
        self.send([0xC0, u32::from(program.min(127)), 0], 0);

        let mut out = Vec::with_capacity(length + BLOCK);
        let mut next = events.iter().peekable();
        let mut held = 0_usize;
        while out.len() < length {
            let block_end = out.len() + BLOCK;
            while let Some((frame, event)) = next.next_if(|(frame, _)| *frame < block_end) {
                held = if event[0] == 0x90 { held + 1 } else { held.saturating_sub(1) };
                self.send(*event, frame - out.len());
            }
            let block_start = out.len();
            self.play_block(&mut out)?;

            let is_silent = out[block_start..].iter().all(|sample| sample.abs() < SILENCE);
            if held == 0 && is_silent {
                // Nothing rings any more, so there is nothing to calculate until the
                // next note.
                let until = next.peek().map_or(length, |(frame, _)| *frame);
                let rest = until.saturating_sub(out.len()) / BLOCK * BLOCK;
                out.resize(out.len() + rest, 0.0);
            }
        }
        Some(out)
    }

    fn set<T>(&self, property: AudioUnitPropertyID, scope: AudioUnitScope, value: &T) -> bool {
        let size = u32::try_from(size_of::<T>()).unwrap_or(0);
        let value = ptr::from_ref(value).cast::<c_void>();
        // SAFETY: Every caller passes the type that Apple documents for the
        // property, and the unit copies it during the call.
        unsafe { AudioUnitSetProperty(self.unit, property, scope, 0, value, size) == 0 }
    }

    fn send(&mut self, [status, first, second]: [u32; 3], offset: usize) {
        let offset = u32::try_from(offset).unwrap_or(0);
        // SAFETY: The unit is alive as long as this program. A lost event is only a lost note.
        unsafe { MusicDeviceMIDIEvent(self.unit, status, first, second, offset) };
    }

    fn play_block(&mut self, out: &mut Vec<f32>) -> Option<()> {
        #[expect(clippy::cast_possible_truncation, reason = "a block is small")]
        let (frames, bytes) = (BLOCK as u32, (BLOCK * size_of::<f32>()) as u32);
        let buffer = |samples: &mut [f32; BLOCK]| AudioBuffer {
            mNumberChannels: 1,
            mDataByteSize: bytes,
            mData: samples.as_mut_ptr().cast(),
        };
        let mut buffers =
            StereoBuffers { count: 2, buffers: [buffer(&mut self.left), buffer(&mut self.right)] };
        let time = AudioTimeStamp {
            mSampleTime: self.frame,
            mHostTime: 0,
            mRateScalar: 0.0,
            mWordClockTime: 0,
            // SAFETY: It's plain numbers, and zero is valid for all of them.
            mSMPTETime: unsafe { std::mem::zeroed::<SMPTETime>() },
            mFlags: AudioTimeStampFlags::SampleTimeValid,
            mReserved: 0,
        };
        // SAFETY: Both channels have room for a block, and everything outlives the
        // call. `StereoBuffers` starts like the list that it stands for.
        let status = unsafe {
            AudioUnitRender(
                self.unit,
                ptr::null_mut(),
                NonNull::from(&time),
                0,
                frames,
                NonNull::from(&mut buffers).cast::<AudioBufferList>(),
            )
        };
        if status != 0 {
            return None;
        }
        self.frame += f64::from(frames);
        out.extend(self.left.iter().zip(&self.right).map(|(left, right)| (left + right) / 2.0));
        Some(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f64 = 44_100.0;

    fn note(pitch: u8, start: usize, end: usize) -> SynthNote {
        SynthNote { pitch, start, end, velocity: 100 }
    }

    fn loudness(samples: &[f32]) -> f32 {
        samples.iter().fold(0.0, |peak, sample| peak.max(sample.abs()))
    }

    #[test]
    fn a_note_sounds_at_its_place() {
        // act
        let sound = render(0, &[note(60, 44_100, 66_150)], RATE).unwrap();

        // assert
        assert!(loudness(&sound[..44_000]) < 0.001);
        assert!(loudness(&sound[44_100..48_000]) > 0.05);
        assert!((loudness(&sound) - PEAK).abs() < 0.001);
    }

    #[test]
    fn a_note_has_the_right_pitch() {
        // act
        let sound = render(27, &[note(57, 0, 44_100)], RATE).unwrap();

        // assert
        // An A with 220 Hz repeats every 200 frames, but not every 100.
        let steady = &sound[8_000..20_000];
        let alike = |shift: usize| {
            let pairs = steady.iter().zip(&steady[shift..]);
            pairs.map(|(a, b)| a * b).sum::<f32>()
        };
        assert!(alike(200) > alike(100) * 1.05, "{} {}", alike(200), alike(100));
        assert!(alike(200) > alike(180) * 1.05, "{} {}", alike(200), alike(180));
    }

    #[test]
    fn a_used_synthesizer_sounds_like_a_new_one() {
        // act
        let first = render(0, &[note(60, 0, 22_050)], RATE).unwrap();
        let _ = render(19, &[note(48, 0, 441_000)], RATE).unwrap();
        let again = render(0, &[note(60, 0, 22_050)], RATE).unwrap();

        // assert
        let difference = first.iter().zip(&again).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
        assert!(difference < 0.02, "{difference}");
    }

    /// The synthesizer of macOS used to crash here.
    #[test]
    fn many_tracks_can_be_played_at_the_same_time() {
        // act
        let all_sound = std::thread::scope(|scope| {
            let play = |program: u8| {
                (0..5).all(|_| render(program, &[note(60, 0, 4_410)], RATE).is_some())
            };
            let threads: Vec<_> =
                (0..16).map(|program| scope.spawn(move || play(program))).collect();
            threads.into_iter().all(|thread| thread.join().unwrap())
        });

        // assert
        assert!(all_sound);
    }

    #[test]
    fn no_notes_make_no_sound() {
        // act
        let sound = render(0, &[], RATE);

        // assert
        assert_eq!(sound, None);
    }
}
