use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

use crate::amp::{Amp, AmpSettings, Voicing};
use crate::boneshaker::Boneshaker;
use crate::controls::AtomicF32;
use crate::dynamics::{Compressor, Gate};
use crate::pedals;

/// The most frames that a chain takes at once.
pub(crate) const BLOCK: usize = 64;
/// The most knobs that a device has.
pub const KNOBS: usize = 4;

const SMOOTHING_SECONDS: f64 = 0.02;
/// A new chain takes over in this time, because a sudden change cracks.
const HANDOVER_SECONDS: f64 = 0.02;
/// Some amps make a small thump when they are switched on. It's over before anybody hears
/// the chain.
const WARM_UP_SECONDS: f64 = 0.5;

/// Something that changes the sound. The knobs are in the order in which they are named here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeviceKind {
    /// A calculated amp. Gain.
    Amp(Voicing),
    /// An amp that was captured from a real one. Gain, bass, mid and treble.
    Boneshaker,
    /// Silences the hum in pauses. Threshold.
    Gate,
    /// Makes loud notes quieter. Amount and level.
    Compressor,
    /// A soft distortion that leaves the way you play. Drive, tone and level.
    Overdrive,
    /// A hard distortion. Drive, tone and level.
    Distortion,
    /// A second voice that is slightly out of tune. Rate, depth and mix.
    Chorus,
    /// Echoes. Time, feedback and mix.
    Delay,
    /// A room. Decay, tone and mix.
    Reverb,
}

/// How a device is set.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DeviceSettings {
    /// Tells two devices of the same kind apart.
    pub id: u32,
    /// What it does.
    pub kind: DeviceKind,
    /// Whether the sound goes through it.
    pub is_on: bool,
    /// From 0 to 1.
    pub knobs: [f32; KNOBS],
}

/// Everything that a sound goes through.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ChainSettings {
    /// In the order of the sound.
    pub devices: Vec<DeviceSettings>,
    /// The loudness at the end, from 0 to 1.
    pub volume: f32,
}

impl ChainSettings {
    /// Only an amp.
    #[must_use]
    pub fn amp(voicing: Voicing, gain: f32, volume: f32) -> Self {
        let kind = DeviceKind::Amp(voicing);
        let knobs = [gain, 0.5, 0.5, 0.5];
        Self { devices: vec![DeviceSettings { id: 0, kind, is_on: true, knobs }], volume }
    }

    /// Whether only knobs are different.
    pub(crate) fn has_the_same_devices(&self, other: &Self) -> bool {
        let shape = |chain: &Self| -> Vec<_> {
            chain.devices.iter().map(|device| (device.id, device.kind)).collect()
        };
        shape(self) == shape(other)
    }
}

/// What the audio thread and the deck share about a chain.
pub(crate) struct ChainControls {
    volume: AtomicF32,
    devices: Vec<DeviceControls>,
}

#[derive(Default)]
struct DeviceControls {
    is_on: AtomicBool,
    knobs: [AtomicF32; KNOBS],
}

impl ChainControls {
    fn new(settings: &ChainSettings) -> Self {
        let devices = settings.devices.iter().map(|_| DeviceControls::default()).collect();
        let controls = Self { volume: AtomicF32::default(), devices };
        controls.set(settings);
        controls
    }

    /// The devices have to be the same ones as before.
    pub(crate) fn set(&self, settings: &ChainSettings) {
        self.volume.set(settings.volume.clamp(0.0, 1.0));
        for (controls, settings) in self.devices.iter().zip(&settings.devices) {
            controls.is_on.store(settings.is_on, Relaxed);
            for (knob, value) in controls.knobs.iter().zip(settings.knobs) {
                knob.set(value.clamp(0.0, 1.0));
            }
        }
    }
}

/// Changes a block of sound in place, on the audio thread.
pub(crate) trait Device: Send {
    fn set(&mut self, knobs: [f32; KNOBS]);
    fn process(&mut self, block: &mut [f32]);
}

struct Slot {
    device: Box<dyn Device>,
    /// How much of the sound goes through it. It's between 0 and 1 only for a moment.
    presence: f32,
}

/// The devices of a track, one after the other.
pub(crate) struct Chain {
    slots: Vec<Slot>,
    controls: Arc<ChainControls>,
    volume: f32,
    smoothing: f32,
}

impl Chain {
    /// Takes memory and a moment, so never call it on the audio thread.
    pub(crate) fn new(settings: &ChainSettings, sample_rate: f64) -> Self {
        let slots = settings.devices.iter().map(|settings| Slot {
            device: build(settings.kind, sample_rate),
            presence: if settings.is_on { 1.0 } else { 0.0 },
        });
        let mut chain = Self {
            slots: slots.collect(),
            controls: Arc::new(ChainControls::new(settings)),
            volume: loudness(settings.volume.clamp(0.0, 1.0)),
            smoothing: per_frame(SMOOTHING_SECONDS, sample_rate),
        };
        #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "a moment")]
        let blocks = (WARM_UP_SECONDS * sample_rate) as usize / BLOCK;
        for _ in 0..blocks {
            chain.process(&mut [0.0; BLOCK]);
        }
        chain
    }

    pub(crate) fn controls(&self) -> Arc<ChainControls> {
        Arc::clone(&self.controls)
    }

    /// Takes at most [`BLOCK`] frames.
    pub(crate) fn process(&mut self, block: &mut [f32]) {
        for (slot, controls) in self.slots.iter_mut().zip(&self.controls.devices) {
            slot.device.set(std::array::from_fn(|knob| controls.knobs[knob].get()));
            slot.process(block, controls.is_on.load(Relaxed), self.smoothing);
        }
        let target = loudness(self.controls.volume.get());
        for sample in block {
            self.volume += (target - self.volume) * self.smoothing;
            *sample *= self.volume;
        }
    }
}

impl Slot {
    fn process(&mut self, block: &mut [f32], is_on: bool, smoothing: f32) {
        const ALMOST: f32 = 0.001;
        let target = if is_on { 1.0 } else { 0.0 };
        if (self.presence - target).abs() < ALMOST {
            self.presence = target;
            if is_on {
                return self.device.process(block);
            }
        }
        // A device that is off gets silence. Its echoes die away, and don't come back when
        // it's switched on again.
        let mut wet = [0.0; BLOCK];
        let wet = &mut wet[..block.len()];
        for (wet, dry) in wet.iter_mut().zip(&*block) {
            *wet = dry * self.presence;
        }
        self.device.process(wet);
        for (sample, wet) in block.iter_mut().zip(wet) {
            self.presence += (target - self.presence) * smoothing;
            *sample += (*wet - *sample) * self.presence;
        }
    }
}

/// Where a chain is in use. A new one takes over without a break.
pub(crate) struct Place {
    chain: Box<Chain>,
    leaving: Option<Box<Chain>>,
    /// How much of the sound comes from the new chain.
    handover: f32,
    step: f32,
}

impl Place {
    pub(crate) fn new(sample_rate: f64) -> Self {
        #[expect(clippy::cast_possible_truncation, reason = "audio")]
        let step = (1.0 / (HANDOVER_SECONDS * sample_rate)) as f32;
        let silence = Chain::new(&ChainSettings::default(), sample_rate);
        Self { chain: Box::new(silence), leaving: None, handover: 1.0, step }
    }

    /// Returns a chain that isn't needed any more.
    pub(crate) fn put(&mut self, chain: Box<Chain>) -> Option<Box<Chain>> {
        self.handover = 0.0;
        let old = std::mem::replace(&mut self.chain, chain);
        self.leaving.replace(old)
    }

    /// Returns the old chain once the new one has taken over.
    pub(crate) fn process(&mut self, block: &mut [f32]) -> Option<Box<Chain>> {
        let Some(leaving) = &mut self.leaving else {
            self.chain.process(block);
            return None;
        };
        let mut old = [0.0; BLOCK];
        let old = &mut old[..block.len()];
        old.copy_from_slice(block);
        leaving.process(old);
        self.chain.process(block);
        for (sample, old) in block.iter_mut().zip(old) {
            self.handover = (self.handover + self.step).min(1.0);
            *sample = *old + (*sample - *old) * self.handover;
        }
        if self.handover < 1.0 { None } else { self.leaving.take() }
    }
}

struct CalculatedAmp {
    amp: Amp,
    voicing: Voicing,
}

impl Device for CalculatedAmp {
    fn set(&mut self, [gain, ..]: [f32; KNOBS]) {
        self.amp.set(AmpSettings { voicing: self.voicing, gain, volume: 1.0 });
    }

    fn process(&mut self, block: &mut [f32]) {
        for sample in block {
            *sample = self.amp.process(*sample);
        }
    }
}

fn build(kind: DeviceKind, sample_rate: f64) -> Box<dyn Device> {
    match kind {
        DeviceKind::Amp(voicing) => Box::new(CalculatedAmp { amp: Amp::new(sample_rate), voicing }),
        DeviceKind::Boneshaker => Box::new(Boneshaker::new(sample_rate)),
        DeviceKind::Gate => Box::new(Gate::new(sample_rate)),
        DeviceKind::Compressor => Box::new(Compressor::new(sample_rate)),
        DeviceKind::Overdrive => Box::new(pedals::overdrive(sample_rate)),
        DeviceKind::Distortion => Box::new(pedals::distortion(sample_rate)),
        DeviceKind::Chorus => Box::new(pedals::chorus(sample_rate)),
        DeviceKind::Delay => Box::new(pedals::delay(sample_rate)),
        DeviceKind::Reverb => Box::new(pedals::reverb(sample_rate)),
    }
}

/// Ears hear steps in loudness like this one as even.
fn loudness(volume: f32) -> f32 {
    volume.powf(1.5)
}

/// How far to go in each frame, to be mostly there after this time.
pub(crate) fn per_frame(seconds: f64, sample_rate: f64) -> f32 {
    #[expect(clippy::cast_possible_truncation, reason = "audio")]
    let step = (1.0 - (-1.0 / (seconds * sample_rate)).exp()) as f32;
    step
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    const SAMPLE_RATE: f64 = 48_000.0;
    const PEDALS: [DeviceKind; 7] = [
        DeviceKind::Gate,
        DeviceKind::Compressor,
        DeviceKind::Overdrive,
        DeviceKind::Distortion,
        DeviceKind::Chorus,
        DeviceKind::Delay,
        DeviceKind::Reverb,
    ];

    fn device(kind: DeviceKind, knobs: [f32; KNOBS]) -> DeviceSettings {
        DeviceSettings { id: 1, kind, is_on: true, knobs }
    }

    fn only(kind: DeviceKind, knobs: [f32; KNOBS]) -> ChainSettings {
        ChainSettings { devices: vec![device(kind, knobs)], volume: 1.0 }
    }

    pub(crate) fn every_device() -> ChainSettings {
        let kinds = PEDALS.into_iter().chain([DeviceKind::Boneshaker]);
        let devices = kinds.map(|kind| device(kind, [0.5; KNOBS])).collect();
        ChainSettings { devices, volume: 0.5 }
    }

    fn tone(sample_rate: f64, level: f64, seconds: f64) -> Vec<f32> {
        #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "test")]
        let frames = (sample_rate * seconds) as u32;
        let wave = |n| (std::f64::consts::TAU * 220.0 * f64::from(n) / sample_rate).sin() * level;
        #[expect(clippy::cast_possible_truncation, reason = "test signal")]
        (0..frames).map(|n| wave(n) as f32).collect()
    }

    fn play(chain: &mut Chain, mut sound: Vec<f32>) -> Vec<f32> {
        sound.chunks_mut(BLOCK).for_each(|block| chain.process(block));
        sound
    }

    fn peak(sound: &[f32]) -> f32 {
        sound.iter().fold(0.0, |peak, sample| sample.abs().max(peak))
    }

    /// How strong a frequency is in the second half.
    fn strength(sound: &[f32], frequency: f64, sample_rate: f64) -> f64 {
        let settled = &sound[sound.len() / 2..];
        let (mut re, mut im, mut n) = (0.0, 0.0, 0.0);
        for sample in settled {
            let phase = std::f64::consts::TAU * frequency * n / sample_rate;
            re += f64::from(*sample) * phase.cos();
            im += f64::from(*sample) * phase.sin();
            n += 1.0;
        }
        2.0 * re.hypot(im) / n
    }

    #[test]
    fn knobs_and_volume_stay_in_range() {
        // arrange
        let settings = ChainSettings { volume: -1.0, ..only(DeviceKind::Gate, [7.0; KNOBS]) };

        // act
        let controls = ChainControls::new(&settings);

        // assert
        assert_eq!((controls.volume.get(), controls.devices[0].knobs[0].get()), (0.0, 1.0));
    }

    #[test]
    fn a_device_that_is_off_changes_nothing() {
        // arrange
        let mut settings = every_device();
        settings.volume = 1.0;
        settings.devices.iter_mut().for_each(|device| device.is_on = false);
        let sound = tone(SAMPLE_RATE, 0.3, 0.2);

        // act
        let output = play(&mut Chain::new(&settings, SAMPLE_RATE), sound.clone());

        // assert
        let difference = sound.iter().zip(&output).map(|(a, b)| (a - b).abs());
        assert!(difference.fold(0.0, f32::max) < 1e-5);
    }

    #[test]
    fn the_order_of_the_devices_matters() {
        // arrange
        let (boost, dirt) = (
            device(DeviceKind::Compressor, [0.0, 1.0, 0.0, 0.0]),
            device(DeviceKind::Distortion, [0.0, 0.5, 0.5, 0.0]),
        );
        let loudness = |devices| {
            let settings = ChainSettings { devices, volume: 1.0 };
            peak(&play(&mut Chain::new(&settings, SAMPLE_RATE), tone(SAMPLE_RATE, 0.25, 0.3)))
        };

        // act
        let boost_first = loudness(vec![boost, dirt]);
        let dirt_first = loudness(vec![dirt, boost]);

        // assert
        assert!(dirt_first > boost_first * 1.5, "{dirt_first} and {boost_first}");
    }

    #[test]
    fn no_pedal_gets_painfully_loud() {
        for kind in PEDALS {
            for knob in [0.0, 0.5, 1.0] {
                // arrange
                let settings = only(kind, [knob, knob, 0.5, 0.5]);
                let settings = match kind {
                    DeviceKind::Compressor => only(kind, [knob, 0.5, 0.5, 0.5]),
                    _ => settings,
                };

                // act
                let output =
                    play(&mut Chain::new(&settings, SAMPLE_RATE), tone(SAMPLE_RATE, 0.25, 4.0));

                // assert
                let loudest = peak(&output);
                assert!((0.02..0.8).contains(&loudest), "{kind:?} at {knob}: {loudest}");
            }
        }
    }

    #[test]
    fn the_gate_silences_hum_and_lets_notes_pass() {
        // arrange
        let settings = only(DeviceKind::Gate, [0.6; KNOBS]);

        // act
        let hum = play(&mut Chain::new(&settings, SAMPLE_RATE), tone(SAMPLE_RATE, 0.001, 0.5));
        let note = play(&mut Chain::new(&settings, SAMPLE_RATE), tone(SAMPLE_RATE, 0.2, 0.5));

        // assert
        assert!(peak(&hum[12_000..]) < 0.0001, "{}", peak(&hum[12_000..]));
        assert!(peak(&note[12_000..]) > 0.19, "{}", peak(&note[12_000..]));
    }

    #[test]
    fn an_echo_comes_back_after_the_time_of_the_delay() {
        // arrange
        let mut sound = tone(SAMPLE_RATE, 0.5, 0.01);
        sound.resize(24_000, 0.0);
        // The start of the knob is 50 ms.
        let settings = only(DeviceKind::Delay, [0.0, 0.0, 1.0, 0.0]);

        // act
        let output = play(&mut Chain::new(&settings, SAMPLE_RATE), sound);

        // assert
        assert!(peak(&output[600..2_300]) < 0.001, "it's silent before the echo");
        assert!(peak(&output[2_400..3_000]) > 0.3);
        assert!(peak(&output[4_000..]) < 0.01, "without feedback there is only one");
    }

    #[test]
    fn a_room_rings_after_the_note_and_then_gets_silent() {
        // arrange
        let mut sound = tone(SAMPLE_RATE, 0.5, 0.2);
        sound.resize(5 * 48_000, 0.0);
        let settings = only(DeviceKind::Reverb, [0.5, 0.5, 0.5, 0.0]);

        // act
        let output = play(&mut Chain::new(&settings, SAMPLE_RATE), sound);

        // assert
        assert!(peak(&output[14_400..24_000]) > 0.005);
        assert!(peak(&output[4 * 48_000..]) < 0.0005);
    }

    #[test]
    fn the_boneshaker_goes_from_clean_to_dirty_and_stays_equally_loud() {
        // arrange
        // Everything that isn't the note itself, compared to the whole sound.
        let overtones = |sound: &[f32]| {
            let settled = sound[sound.len() / 2..].iter();
            let power: f64 = settled.map(|sample| f64::from(*sample).powi(2)).sum();
            let note = strength(sound, 220.0, SAMPLE_RATE).powi(2) / 2.0;
            #[expect(clippy::cast_precision_loss, reason = "a short sound")]
            let frames = (sound.len() / 2) as f64;
            (1.0 - note * frames / power).max(0.0).sqrt()
        };
        let play_with = |gain| {
            let settings = only(DeviceKind::Boneshaker, [gain, 0.5, 0.5, 0.5]);
            play(&mut Chain::new(&settings, SAMPLE_RATE), tone(SAMPLE_RATE, 0.1, 0.5))
        };

        // act
        let (clean, dirty) = (play_with(0.0), play_with(1.0));

        // assert
        assert!(overtones(&clean) < 0.1, "clean: {}", overtones(&clean));
        assert!(overtones(&dirty) > 0.15, "dirty: {}", overtones(&dirty));
        let louder = peak(&dirty[12_000..]) / peak(&clean[12_000..]);
        assert!((0.3..3.0).contains(&louder), "{louder}");
    }

    #[test]
    fn the_boneshaker_sounds_the_same_at_every_sample_rate() {
        // arrange
        let play_at = |sample_rate| {
            let settings = only(DeviceKind::Boneshaker, [0.5; KNOBS]);
            let sound = tone(sample_rate, 0.1, 0.5);
            let output = play(&mut Chain::new(&settings, sample_rate), sound);
            [220.0, 660.0].map(|frequency| strength(&output, frequency, sample_rate))
        };

        // act
        let [usual, others @ ..] = [48_000.0, 44_100.0, 96_000.0].map(play_at);

        // assert
        for other in others {
            for (usual, other) in usual.iter().zip(other) {
                assert!((other / usual - 1.0).abs() < 0.05, "{other} instead of {usual}");
            }
        }
    }

    #[test]
    fn the_boneshaker_wakes_up_after_a_long_silence_as_if_it_never_slept() {
        // arrange
        let settings = only(DeviceKind::Boneshaker, [0.5; KNOBS]);
        let mut slept = Chain::new(&settings, SAMPLE_RATE);
        let mut fresh = Chain::new(&settings, SAMPLE_RATE);
        play(&mut slept, tone(SAMPLE_RATE, 0.2, 0.1));
        let silence = play(&mut slept, vec![0.0; 48_000]);

        // act
        let after_sleep = play(&mut slept, tone(SAMPLE_RATE, 0.2, 0.1));
        let first = play(&mut fresh, tone(SAMPLE_RATE, 0.2, 0.1));

        // assert
        assert!(peak(&silence[24_000..]) < 0.001);
        let difference = after_sleep.iter().zip(&first).map(|(a, b)| (a - b).abs());
        assert!(difference.fold(0.0, f32::max) < 0.001);
    }

    #[test]
    fn a_new_chain_takes_over_without_a_crack() {
        // arrange
        let chain = |volume| {
            let settings = ChainSettings { devices: Vec::new(), volume };
            Box::new(Chain::new(&settings, SAMPLE_RATE))
        };
        let mut place = Place::new(SAMPLE_RATE);
        place.put(chain(1.0));
        let mut sound = tone(SAMPLE_RATE, 0.5, 0.2);
        let (before, after) = sound.split_at_mut(4_800);
        before.chunks_mut(BLOCK).for_each(|block| drop(place.process(block)));

        // act
        let nothing = place.put(chain(0.0));
        let returned = after.chunks_mut(BLOCK).filter_map(|block| place.process(block)).count();

        // assert
        assert!(nothing.is_none());
        assert_eq!(returned, 1, "the old chain goes back once");
        let steps = sound[4_000..].windows(2).map(|pair| (pair[1] - pair[0]).abs());
        assert!(steps.fold(0.0, f32::max) < 0.02);
        assert!(peak(&sound[8_000..]) < 0.0001);
    }
}
