//! Pedals that are put together from the parts of `fundsp`.
//!
//! Its operators build a graph: `>>` sends a sound on, `*` changes how loud it is, `&` adds up
//! two ways of the same sound, and `|` puts two inputs next to each other.

#![expect(clippy::precedence, reason = "graphs are read from left to right")]

use fundsp::prelude32::*;

use crate::chain::{BLOCK, Device, KNOBS};
use crate::dynamics::{from_decibels, level_knob};

/// The peak of a well recorded instrument. A pedal hands it on about as loud.
const USUAL_PEAK: f32 = 0.25;
const KNOB_SECONDS: f32 = 0.02;
/// Slow, so that turning the time bends the echoes like a tape and doesn't crack.
const TIME_SECONDS: f32 = 0.2;
const LONGEST_ECHO_SECONDS: f32 = 1.0;

/// A graph of `fundsp` with one input, one output and some knobs.
pub(crate) struct Pedal {
    unit: Box<dyn AudioUnit>,
    knobs: [Shared; KNOBS],
    input: BufferArray<U1>,
    output: BufferArray<U1>,
}

impl Pedal {
    fn new<X>(sample_rate: f64, build: impl FnOnce(&[Shared; KNOBS]) -> An<X>) -> Self
    where
        X: AudioNode<Inputs = U1, Outputs = U1> + 'static,
    {
        const { assert!(BLOCK <= MAX_BUFFER_SIZE) };
        let knobs = std::array::from_fn(|_| shared(0.5));
        let mut unit: Box<dyn AudioUnit> = Box::new(build(&knobs));
        unit.set_sample_rate(sample_rate);
        unit.allocate();
        Self { unit, knobs, input: BufferArray::new(), output: BufferArray::new() }
    }
}

impl Device for Pedal {
    fn set(&mut self, knobs: [f32; KNOBS]) {
        for (knob, value) in self.knobs.iter().zip(knobs) {
            knob.set_value(value);
        }
    }

    fn process(&mut self, block: &mut [f32]) {
        for (frame, sample) in block.iter().enumerate() {
            self.input.set_f32(0, frame, *sample);
        }
        let mut output = self.output.buffer_mut();
        self.unit.process(block.len(), &self.input.buffer_ref(), &mut output);
        for (frame, sample) in block.iter_mut().enumerate() {
            *sample = self.output.at_f32(0, frame);
        }
    }
}

type Knob = An<Pipe<VarFn<fn(f32) -> f32, f32>, Follow<f32>>>;

/// The value behind a knob, without steps while it's turned.
fn knob(knob: &Shared, value: fn(f32) -> f32) -> Knob {
    var_fn(knob, value) >> follow(KNOB_SECONDS)
}

pub(crate) fn overdrive(sample_rate: f64) -> Pedal {
    fn drive(knob: f32) -> f32 {
        from_decibels(36.0 * knob)
    }
    /// Keeps the peaks where they were, and makes a squashed sound quieter on top of that.
    fn makeup(knob: f32) -> f32 {
        USUAL_PEAK / (USUAL_PEAK * drive(knob)).tanh() * from_decibels(-10.0 * knob)
    }
    Pedal::new(sample_rate, |[drive_knob, tone, level, _]| {
        // Low notes turn to mud when they distort, so less of them goes in.
        let tighten = pass() & lowpole_hz(300.0) * -0.7;
        tighten * knob(drive_knob, drive)
            >> oversample(shape(Tanh(1.0)))
            >> pass() * knob(drive_knob, makeup)
            >> (pass() | knob(tone, |tone| 800.0 * 10_f32.powf(tone)))
            >> lowpole()
            >> pass() * knob(level, level_knob)
    })
}

pub(crate) fn distortion(sample_rate: f64) -> Pedal {
    Pedal::new(sample_rate, |[drive, tone, level, _]| {
        let tighten = highpole_hz(120.0);
        tighten * knob(drive, |drive| from_decibels(14.0 + 34.0 * drive))
            >> oversample(shape(Tanh(1.0)))
            >> highpole_hz(80.0) * 4.0
            >> oversample(shape(Tanh(1.0)))
            >> (pass() | knob(tone, |tone| 700.0 * 10_f32.powf(tone)))
            >> lowpole()
            >> dcblock() * (0.6 * USUAL_PEAK)
            >> pass() * knob(drive, |drive| from_decibels(-4.0 - 10.0 * drive))
            >> pass() * knob(level, level_knob)
    })
}

pub(crate) fn chorus(sample_rate: f64) -> Pedal {
    Pedal::new(sample_rate, |[rate, depth, mix, _]| {
        let wave = knob(rate, |rate| 0.1 * 50_f32.powf(rate)) >> sine();
        let place = wave * knob(depth, |depth| 0.004 * depth) + dc(0.012);
        let voice = (pass() | place) >> tap(0.005, 0.03);
        pass() * knob(mix, |mix| 1.0 - 0.5 * mix) & voice * knob(mix, |mix| mix)
    })
}

pub(crate) fn delay(sample_rate: f64) -> Pedal {
    Pedal::new(sample_rate, |[time, feedback, mix, _]| {
        // From 50 ms to a second.
        let time = var_fn(time, |time| 0.05 * 20_f32.powf(time)) >> follow(TIME_SECONDS);
        let echo = (pass() | time) >> tap(0.01, LONGEST_ECHO_SECONDS) >> lowpole_hz(4_000.0);
        // The shape keeps many echoes on top of each other from getting louder and louder.
        let again = pass() * knob(feedback, |feedback| 0.9 * feedback) >> shape(Tanh(1.0));
        pass() & feedback2(echo, again) * knob(mix, |mix| mix)
    })
}

pub(crate) fn reverb(sample_rate: f64) -> Pedal {
    /// The way through the room in seconds, different for each of 16 echoes.
    fn way(index: u64) -> f32 {
        const WAYS: [f32; 16] = [
            0.0297, 0.0311, 0.0343, 0.0371, 0.0397, 0.0411, 0.0437, 0.0459, 0.0483, 0.0501, 0.0533,
            0.0557, 0.0593, 0.0617, 0.0671, 0.0731,
        ];
        WAYS[(index % 16) as usize]
    }
    /// How much is left after one way. The room rings from half a second to eight seconds.
    fn left(decay: f32) -> f32 {
        let seconds = 0.5 * 16_f32.powf(decay);
        0.001_f32.powf(0.048 / seconds)
    }
    Pedal::new(sample_rate, |[decay, tone, mix, _]| {
        let echo = |index| {
            fundsp::prelude32::delay(way(index))
                >> lowpole_hz(9_000.0)
                >> pass() * var_fn(decay, left as fn(f32) -> f32)
        };
        let room = split::<U16>() >> fdn::<U16, _>(stacki::<U16, _, _>(echo)) >> join::<U16>();
        let room = highpole_hz(120.0) >> room;
        let room = (room | knob(tone, |tone| 1_000.0 * 10_f32.powf(tone))) >> lowpole();
        // A long decay piles up more sound.
        let even = |decay: f32| 6.0 * (1.0 - left(decay).powi(2)).sqrt();
        let room = room * knob(decay, even) * knob(mix, |mix| mix);
        pass() & room
    })
}
