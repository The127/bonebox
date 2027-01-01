#![expect(unsafe_code, reason = "Core Audio is a C interface")]

mod device;
mod error;
mod io;

use std::fmt;

use crate::deck::Deck;
use device::{ChangedRate, CombinedDevice, Device};
pub use error::EngineError;
use io::RunningIo;

/// A small block keeps the delay short while you play through the app. Built-in speakers and
/// USB interfaces both handle it on an M series Mac.
const LIVE_BLOCK_FRAMES: u32 = 64;
/// Without an interface nobody hears their guitar through the app. macOS sometimes wakes the
/// audio thread a few milliseconds late, and a longer block hides that. It's still short
/// enough to play notes on the computer keyboard.
const PLAYBACK_BLOCK_FRAMES: u32 = 256;

/// Plays the song, and the guitar through its effects, for as long as it exists.
pub struct Engine {
    // The order matters: the callback has to stop before its device goes away.
    io: RunningIo,
    device: CombinedDevice,
    /// Only kept to put the old sample rate back, after everything else has stopped.
    _changed_rate: Option<ChangedRate>,
    interface: Option<Device>,
    output: Device,
    deck: Deck,
    names: (Option<String>, String),
}

/// How long a note takes from the string to your ears.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Delay {
    /// From the input block to the output block, measured from the timestamps
    /// of the audio callback.
    pub processing_ms: f64,
    /// What the audio interface and the speakers say they add on top.
    pub hardware_ms: f64,
    /// How much of that is before the app, on the way in.
    pub input_ms: f64,
}

/// Whether the devices of a running engine can still be used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Connection {
    /// Everything is as it was at the start.
    Working,
    /// The audio interface or the output was unplugged.
    DeviceGone,
    /// The Mac plays its sound somewhere else now, like in new headphones.
    OutputChanged,
    /// There was no audio interface at the start, and now there is one.
    InterfacePluggedIn,
}

impl Delay {
    /// Both parts together.
    #[must_use]
    pub fn total_ms(&self) -> f64 {
        self.processing_ms + self.hardware_ms
    }
}

impl Engine {
    /// Connects the first USB audio interface to the Mac's current output and
    /// starts them. It's silent until you set the amps of the deck. If there is no interface,
    /// it only plays, and the output changes to `song_rate` if it can. An interface keeps its
    /// own rate.
    ///
    /// # Errors
    ///
    /// Fails if there is an interface and the output can't be used for playing
    /// live, or if macOS refuses to start the devices.
    pub fn start(song_rate: Option<f64>) -> Result<Self, EngineError> {
        let interface = Device::first_usb_input()?;
        let output = Device::current_output()?;
        // A song that only plays may come a little later.
        if interface.is_some() && output.is_bluetooth()? {
            return Err(EngineError::BluetoothOutput(output.name()?));
        }
        let names = (interface.map(Device::name).transpose()?, output.name()?);
        let changed_rate = song_rate
            .filter(|_| interface.is_none())
            .and_then(|rate| ChangedRate::new(output, rate));

        let device = CombinedDevice::new(interface, output)?;
        device.set_block_frames(block_frames(interface.is_some()))?;
        device.check_format()?;

        let (deck, processor) = Deck::new(device.sample_rate()?);
        let io = RunningIo::start(
            device.id(),
            interface.is_some(),
            device.first_output_channel(),
            processor,
        )?;

        Ok(Self { io, device, _changed_rate: changed_rate, interface, output, deck, names })
    }

    /// Controls what is played and recorded.
    #[must_use]
    pub fn deck(&self) -> &Deck {
        &self.deck
    }

    /// Controls what is played and recorded.
    pub fn deck_mut(&mut self) -> &mut Deck {
        &mut self.deck
    }

    /// Whether the devices can still be used.
    #[must_use]
    pub fn connection(&self) -> Connection {
        if !(self.interface.is_none_or(Device::is_alive) && self.output.is_alive()) {
            Connection::DeviceGone
        } else if Device::current_output() != Ok(self.output) {
            Connection::OutputChanged
        } else if self.interface.is_none() && matches!(Device::first_usb_input(), Ok(Some(_))) {
            Connection::InterfacePluggedIn
        } else {
            Connection::Working
        }
    }

    /// The name of the audio interface, if there is one.
    #[must_use]
    pub fn interface_name(&self) -> Option<&str> {
        self.names.0.as_deref()
    }

    /// The name of the speakers or headphones.
    #[must_use]
    pub fn output_name(&self) -> &str {
        &self.names.1
    }

    /// Returns the delay, or `None` until the first block was played.
    #[must_use]
    pub fn delay(&self) -> Option<Delay> {
        let processing_ms = self.io.block_delay_ms()?;
        let rate = self.device.sample_rate().ok()?;
        let input_frames = self.interface.map_or(Ok(0), Device::input_latency).ok()?;
        let input_ms = f64::from(input_frames) / rate * 1_000.0;
        let output_ms = f64::from(self.output.output_latency().ok()?) / rate * 1_000.0;
        Some(Delay { processing_ms, hardware_ms: input_ms + output_ms, input_ms })
    }
}

fn block_frames(has_interface: bool) -> u32 {
    if has_interface { LIVE_BLOCK_FRAMES } else { PLAYBACK_BLOCK_FRAMES }
}

impl fmt::Debug for Engine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Engine")
            .field("interface", &self.names.0)
            .field("output", &self.names.1)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_song_without_an_interface_gets_more_time_for_each_block() {
        // act
        let (live, playback) = (block_frames(true), block_frames(false));

        // assert
        assert_eq!(live, 64);
        assert!(playback >= 4 * live);
    }
}
