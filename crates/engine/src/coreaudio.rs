#![expect(unsafe_code, reason = "Core Audio is a C interface")]

mod device;
mod error;
mod io;

use std::fmt;
use std::sync::Arc;

use crate::controls::{Controls, Input, Levels};
use crate::processor::Processor;
use device::{CombinedDevice, Device};
pub use error::EngineError;
use io::RunningIo;

/// A small block keeps the delay short. Built-in speakers and USB interfaces
/// both handle it on an M series Mac.
const BLOCK_FRAMES: u32 = 64;

/// Plays the guitar through the amp for as long as it exists.
pub struct Engine {
    // The order matters: the callback has to stop before its device goes away.
    io: RunningIo,
    device: CombinedDevice,
    interface: Device,
    output: Device,
    controls: Arc<Controls>,
    names: (String, String),
}

/// How long a note takes from the string to your ears.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Delay {
    /// From the input block to the output block, measured from the timestamps
    /// of the audio callback.
    pub processing_ms: f64,
    /// What the audio interface and the speakers say they add on top.
    pub hardware_ms: f64,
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
    /// starts to play. `gain` and `volume` go from 0 to 1.
    ///
    /// # Errors
    ///
    /// Fails if there is no interface, if the output can't be used for playing
    /// live, or if macOS refuses to start the devices.
    pub fn start(input: Input, gain: f32, volume: f32) -> Result<Self, EngineError> {
        let interface = Device::first_usb_input()?.ok_or(EngineError::NoInterface)?;
        let output = Device::current_output()?;
        if output.is_bluetooth()? {
            return Err(EngineError::BluetoothOutput(output.name()?));
        }
        let names = (interface.name()?, output.name()?);

        let device = CombinedDevice::new(interface, output)?;
        device.set_block_frames(BLOCK_FRAMES)?;
        device.check_format()?;

        let controls = Arc::new(Controls::new(input, gain, volume));
        let processor = Processor::new(device.sample_rate()?, Arc::clone(&controls));
        let io = RunningIo::start(device.id(), device.first_output_channel(), processor)?;

        Ok(Self { io, device, interface, output, controls, names })
    }

    /// Sets the distortion, from 0 to 1.
    pub fn set_gain(&self, gain: f32) {
        self.controls.set_gain(gain);
    }

    /// Sets the loudness, from 0 to 1.
    pub fn set_volume(&self, volume: f32) {
        self.controls.set_volume(volume);
    }

    /// Chooses the socket that the guitar is plugged into.
    pub fn set_input(&self, input: Input) {
        self.controls.set_input(input);
    }

    /// Returns the highest peaks since the last call.
    #[must_use]
    pub fn take_levels(&self) -> Levels {
        self.controls.take_levels()
    }

    /// Whether the devices can still be used.
    #[must_use]
    pub fn connection(&self) -> Connection {
        if !(self.interface.is_alive() && self.output.is_alive()) {
            Connection::DeviceGone
        } else if Device::current_output() != Ok(self.output) {
            Connection::OutputChanged
        } else {
            Connection::Working
        }
    }

    /// The name of the audio interface.
    #[must_use]
    pub fn interface_name(&self) -> &str {
        &self.names.0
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
        let frames = self.interface.input_latency().ok()? + self.output.output_latency().ok()?;
        let hardware_ms = f64::from(frames) / self.device.sample_rate().ok()? * 1_000.0;
        Some(Delay { processing_ms, hardware_ms })
    }
}

impl fmt::Debug for Engine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Engine")
            .field("interface", &self.names.0)
            .field("output", &self.names.1)
            .finish_non_exhaustive()
    }
}
