use std::ops::Range;
use std::sync::Arc;

use rtrb::{Consumer, Producer, RingBuffer};

use crate::amp::{Amp, AmpSettings};
use crate::controls::{Controls, Input, Levels};
use crate::processor::Processor;
use crate::tape::Tape;
use crate::transport::Roll;

const TAPE_SECONDS: f64 = 300.0;
const QUEUE_LENGTH: usize = 64;

pub(crate) enum Order {
    Roll { number: u64, roll: Box<Roll> },
    Halt,
}

/// Controls the audio thread from the outside. It never makes that thread wait.
pub struct Deck {
    sample_rate: f64,
    controls: Arc<Controls>,
    tape: Arc<Tape>,
    orders: Producer<Order>,
    used_rolls: Consumer<Box<Roll>>,
    last_roll: u64,
}

impl Deck {
    /// Makes both sides: the deck for the app and the processor for the audio
    /// thread. Everything is silent until you set the amps.
    #[must_use]
    pub fn new(sample_rate: f64) -> (Self, Processor) {
        #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "in range")]
        let tape = Arc::new(Tape::new((TAPE_SECONDS * sample_rate) as usize));
        let controls = Arc::new(Controls::new());
        let (orders, incoming_orders) = RingBuffer::new(QUEUE_LENGTH);
        let (outgoing_rolls, used_rolls) = RingBuffer::new(QUEUE_LENGTH);
        let processor = Processor {
            sample_rate,
            controls: Arc::clone(&controls),
            tape: Arc::clone(&tape),
            live_amp: Amp::new(sample_rate),
            track_amps: std::array::from_fn(|_| Amp::new(sample_rate)),
            transport: None,
            orders: incoming_orders,
            used_rolls: outgoing_rolls,
        };
        (Self { sample_rate, controls, tape, orders, used_rolls, last_roll: 0 }, processor)
    }

    /// Starts to run through the song. Returns the number of this roll.
    pub fn roll(&mut self, roll: Roll) -> u64 {
        self.last_roll += 1;
        self.order(Order::Roll { number: self.last_roll, roll: Box::new(roll) });
        self.last_roll
    }

    /// Stops running through the song. The guitar can still be heard.
    pub fn halt(&mut self) {
        self.order(Order::Halt);
    }

    fn order(&mut self, order: Order) {
        while self.used_rolls.pop().is_ok() {}
        // The queue only fills up if the audio thread is gone. Then the devices
        // are gone too, which `connection` tells the app.
        let _ = self.orders.push(order);
    }

    /// The tape frame at which a roll started, once the audio thread did it.
    #[must_use]
    pub fn roll_start(&self, number: u64) -> Option<u64> {
        self.controls.roll_start(number)
    }

    /// Where in the song we are, or `None` if it isn't running.
    #[must_use]
    pub fn position(&self) -> Option<i64> {
        self.controls.position()
    }

    /// The tape frames of what was played since the last long pause.
    #[must_use]
    pub fn phrase(&self) -> Option<Range<u64>> {
        let phrase = self.controls.phrase()?;
        Some(phrase.start.max(self.tape.start())..phrase.end)
    }

    /// Forgets the phrase, because it was kept.
    pub fn end_phrase(&self) {
        self.controls.end_phrase();
    }

    /// The last minutes of the input.
    #[must_use]
    pub fn tape(&self) -> Arc<Tape> {
        Arc::clone(&self.tape)
    }

    /// Frames per second.
    #[must_use]
    pub fn sample_rate(&self) -> f64 {
        self.sample_rate
    }

    /// Sets the amp that you hear yourself through.
    pub fn set_live(&self, settings: AmpSettings) {
        self.controls.live().set(settings);
    }

    /// Sets the amp of a track. Tracks beyond the last possible one are silent.
    pub fn set_track(&self, track: usize, settings: AmpSettings) {
        if let Some(amp) = self.controls.tracks().get(track) {
            amp.set(settings);
        }
    }

    /// Chooses the socket that goes to the tape.
    pub fn set_input(&self, input: Input) {
        self.controls.set_input(input);
    }

    /// Turns the click on or off. The count-in always clicks.
    pub fn set_click(&self, on: bool) {
        self.controls.set_click(on);
    }

    /// Returns the highest peaks since the last call.
    #[must_use]
    pub fn take_levels(&self) -> Levels {
        self.controls.take_levels()
    }
}
