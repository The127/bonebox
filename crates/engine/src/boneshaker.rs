//! An amp that was captured from a real one with Neural Amp Modeler.

use std::sync::OnceLock;

use nam_rs::{Model, NamModel};

use crate::amp::{Biquad, EVEN_LOUDNESS, between};
use crate::chain::{BLOCK, Device, KNOBS, per_frame};
use crate::dynamics::from_decibels;
use crate::resampler::Resampler;

static CAPTURE: &[u8] = include_bytes!("../captures/boneshaker.nam");
/// The capture only sounds right at this rate.
const CAPTURE_RATE: f64 = 48_000.0;
/// The capture forgets everything that is older than this.
const MEMORY_SECONDS: f64 = 0.2;
/// How loud a well recorded guitar goes in, in dB. The capture is so hot that it still
/// distorts at -30 dB.
const QUIETEST_INPUT_DB: f32 = -42.0;
const LOUDEST_INPUT_DB: f32 = 6.0;
/// How loud it comes out, in LUFS, from the start of the gain knob to its end.
/// Like in the calculated amps, it's the middle between two ways of playing.
const LOUDNESS: [f64; 11] =
    [-45.5, -41.6, -38.4, -35.6, -33.0, -30.6, -28.7, -27.2, -26.1, -25.5, -25.2];
/// How far bass, mid and treble go up and down.
const TONE_DB: f64 = 12.0;

pub(crate) struct Boneshaker {
    /// Missing only if the capture in the app is broken. Then the sound passes unchanged.
    model: Option<Model>,
    sample_rate: f64,
    /// To the rate of the capture and back. Most interfaces need none of it.
    rates: Option<(Resampler, Resampler)>,
    at_capture_rate: Vec<f32>,
    knobs: [f32; KNOBS],
    input: Smooth,
    output: Smooth,
    tone: [Biquad; 3],
    cabinet: [Biquad; 3],
    silent_frames: usize,
    memory_frames: usize,
    /// What the capture gives for silence.
    rest: f32,
}

struct Smooth {
    value: f32,
    target: f32,
    step: f32,
}

impl Smooth {
    fn next(&mut self) -> f32 {
        self.value += (self.target - self.value) * self.step;
        self.value
    }
}

impl Boneshaker {
    pub(crate) fn new(sample_rate: f64) -> Self {
        static FILE: OnceLock<Option<NamModel>> = OnceLock::new();
        let file = FILE.get_or_init(|| NamModel::from_slice(CAPTURE).ok());
        let mut model = file.as_ref().and_then(|file| Model::from_nam(file).ok());
        // It starts settled, so one more silent block tells what silence sounds like.
        let mut silence = [0.0; BLOCK];
        if let Some(model) = &mut model {
            model.process_buffer(&mut silence);
        }
        let smooth = || Smooth { value: 0.0, target: 0.0, step: per_frame(0.02, sample_rate) };
        let is_same_rate = (sample_rate - CAPTURE_RATE).abs() < 1.0;
        let rates = (!is_same_rate).then(|| {
            (Resampler::new(sample_rate, CAPTURE_RATE), Resampler::new(CAPTURE_RATE, sample_rate))
        });
        #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "a moment")]
        let memory_frames = (MEMORY_SECONDS * sample_rate) as usize;
        let mut amp = Self {
            model,
            sample_rate,
            rates,
            at_capture_rate: Vec::with_capacity(8 * BLOCK),
            knobs: [f32::NAN; KNOBS],
            input: smooth(),
            output: smooth(),
            tone: [const { Biquad::THROUGH }; 3],
            cabinet: [
                Biquad::high_pass(80.0, sample_rate),
                Biquad::low_pass(4_800.0, sample_rate),
                Biquad::low_pass(5_500.0, sample_rate),
            ],
            silent_frames: usize::MAX,
            memory_frames,
            rest: silence[BLOCK - 1],
        };
        amp.set([0.5; KNOBS]);
        amp
    }

    fn capture(&mut self, block: &mut [f32]) {
        let Some(model) = &mut self.model else { return };
        let Some((there, back)) = &mut self.rates else {
            return model.process_buffer(block);
        };
        self.at_capture_rate.clear();
        there.push(block);
        while let Some(sample) = there.pop() {
            self.at_capture_rate.push(sample);
        }
        model.process_buffer(&mut self.at_capture_rate);
        back.push(&self.at_capture_rate);
        for sample in block {
            *sample = back.pop().unwrap_or(self.rest);
        }
    }
}

impl Device for Boneshaker {
    #[expect(clippy::float_cmp, reason = "the filters only change if a knob was turned")]
    fn set(&mut self, knobs: [f32; KNOBS]) {
        if knobs == self.knobs {
            return;
        }
        self.knobs = knobs;
        let [gain, bass, mid, treble] = knobs;
        let input = QUIETEST_INPUT_DB + (LOUDEST_INPUT_DB - QUIETEST_INPUT_DB) * gain;
        self.input.target = from_decibels(input);
        let loudness = between(&LOUDNESS, f64::from(gain) * 10.0);
        #[expect(clippy::cast_possible_truncation, reason = "audio")]
        let makeup = (EVEN_LOUDNESS - loudness) as f32;
        self.output.target = from_decibels(makeup);
        let decibels = |knob: f32| (f64::from(knob) * 2.0 - 1.0) * TONE_DB;
        self.tone[0].become_like(&Biquad::low_shelf(150.0, decibels(bass), self.sample_rate));
        self.tone[1].become_like(&Biquad::bell(650.0, decibels(mid), self.sample_rate));
        self.tone[2].become_like(&Biquad::high_shelf(2_200.0, decibels(treble), self.sample_rate));
    }

    fn process(&mut self, block: &mut [f32]) {
        let is_silent = block.iter().all(|sample| *sample == 0.0);
        self.silent_frames =
            if is_silent { self.silent_frames.saturating_add(block.len()) } else { 0 };
        for sample in &mut *block {
            *sample *= self.input.next();
        }
        if self.silent_frames > self.memory_frames {
            // The capture takes most of the time that there is, so tracks that don't play
            // right now go without it.
            block.fill(self.rest);
        } else {
            self.capture(block);
        }
        for sample in block {
            let filters = self.tone.iter_mut().chain(&mut self.cabinet);
            let sound = filters.fold(f64::from(*sample), |sound, filter| filter.process(sound));
            #[expect(clippy::cast_possible_truncation, reason = "audio devices take f32")]
            let sound = sound as f32;
            *sample = sound * self.output.next();
        }
    }
}
