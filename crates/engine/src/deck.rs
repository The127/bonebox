use std::ops::Range;
use std::sync::Arc;

use rtrb::{Consumer, Producer, RingBuffer};

use crate::chain::{Chain, ChainControls, ChainSettings, Place};
use crate::controls::{Controls, Input, Levels, MAX_TRACKS};
use crate::processor::Processor;
use crate::tape::Tape;
use crate::transport::Roll;
use crate::voices::Voices;

const TAPE_SECONDS: f64 = 300.0;
const QUEUE_LENGTH: usize = 64;

pub(crate) enum Order {
    Roll {
        number: u64,
        roll: Box<Roll>,
    },
    Exchange(Box<Roll>),
    Halt,
    Hit(OneShot),
    Press(u8, OneShot),
    Release(u8),
    /// A new chain for the place with this number.
    Chain(usize, Box<Chain>),
}

/// The place of the chain that you hear yourself through. The ones before belong to the
/// tracks.
pub(crate) const LIVE: usize = MAX_TRACKS;
pub(crate) const PLACES: usize = MAX_TRACKS + 1;

/// A single sound that plays right away, also when the song doesn't.
pub(crate) struct OneShot {
    pub(crate) sound: Arc<[f32]>,
    pub(crate) level: f32,
    pub(crate) track: usize,
    pub(crate) frame: usize,
}

/// What the audio thread has finished with. It goes back to the deck, because
/// freeing memory can take too long there.
pub(crate) enum Used {
    #[expect(dead_code, reason = "it only has to be dropped")]
    Roll(Box<Roll>),
    #[expect(dead_code, reason = "it only has to be dropped")]
    Hit(OneShot),
    #[expect(dead_code, reason = "it only has to be dropped")]
    Chain(Box<Chain>),
}

/// Controls the audio thread from the outside. It never makes that thread wait.
pub struct Deck {
    sample_rate: f64,
    controls: Arc<Controls>,
    tape: Arc<Tape>,
    orders: Producer<Order>,
    used: Consumer<Used>,
    last_roll: u64,
    /// The chain that each place has now.
    chains: [Option<(ChainSettings, Arc<ChainControls>)>; PLACES],
}

impl Deck {
    /// Makes both sides: the deck for the app and the processor for the audio
    /// thread. Everything is silent until you set the chains.
    #[must_use]
    pub fn new(sample_rate: f64) -> (Self, Processor) {
        #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "in range")]
        let tape = Arc::new(Tape::new((TAPE_SECONDS * sample_rate) as usize));
        let controls = Arc::new(Controls::new());
        let (orders, incoming_orders) = RingBuffer::new(QUEUE_LENGTH);
        let (outgoing_used, used) = RingBuffer::new(QUEUE_LENGTH);
        let processor = Processor {
            sample_rate,
            controls: Arc::clone(&controls),
            tape: Arc::clone(&tape),
            places: std::array::from_fn(|_| Place::new(sample_rate)),
            track_levels: [1.0; MAX_TRACKS],
            transport: None,
            orders: incoming_orders,
            hit: None,
            voices: Voices::new(sample_rate),
            used: outgoing_used,
        };
        (
            Self {
                sample_rate,
                controls,
                tape,
                orders,
                used,
                last_roll: 0,
                chains: [const { None }; PLACES],
            },
            processor,
        )
    }

    /// Starts to run through the song. Returns the number of this roll.
    pub fn roll(&mut self, roll: Roll) -> u64 {
        self.last_roll += 1;
        self.order(Order::Roll { number: self.last_roll, roll: Box::new(roll) });
        self.last_roll
    }

    /// Changes what plays without a break. The place in the song stays the same.
    pub fn exchange(&mut self, roll: Roll) {
        self.order(Order::Exchange(Box::new(roll)));
    }

    /// Plays a single sound through the amp of a track.
    pub fn hit(&mut self, track: usize, sound: Arc<[f32]>, level: f32) {
        self.order(Order::Hit(OneShot { sound, level, track, frame: 0 }));
    }

    /// Starts a note through the amp of a track. It rings until the sound is over or
    /// you release the same key.
    pub fn press(&mut self, key: u8, track: usize, sound: Arc<[f32]>, level: f32) {
        self.order(Order::Press(key, OneShot { sound, level, track, frame: 0 }));
    }

    /// Lets the note of a key fade out quickly.
    pub fn release(&mut self, key: u8) {
        self.order(Order::Release(key));
    }

    /// Stops running through the song. The guitar can still be heard.
    pub fn halt(&mut self) {
        self.order(Order::Halt);
    }

    fn order(&mut self, order: Order) {
        while self.used.pop().is_ok() {}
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

    /// Sets the chain that you hear yourself through.
    pub fn set_live(&mut self, settings: &ChainSettings) {
        self.set_chain(LIVE, settings);
    }

    /// Sets the chain of a track. Tracks beyond the last possible one are silent.
    pub fn set_track(&mut self, track: usize, settings: &ChainSettings) {
        if track < MAX_TRACKS {
            self.set_chain(track, settings);
        }
    }

    /// Turns the knobs, and only builds a new chain if the devices are different.
    fn set_chain(&mut self, place: usize, settings: &ChainSettings) {
        if let Some((now, controls)) = &mut self.chains[place]
            && now.has_the_same_devices(settings)
        {
            if now != settings {
                controls.set(settings);
                now.clone_from(settings);
            }
            return;
        }
        let chain = Chain::new(settings, self.sample_rate);
        self.chains[place] = Some((settings.clone(), chain.controls()));
        self.order(Order::Chain(place, Box::new(chain)));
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
