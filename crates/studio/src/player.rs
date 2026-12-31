use bonebox_engine::{Connection, Engine, Input};

use crate::{Delay, Playing, Socket};

/// What the studio needs from the audio engine. Tests use one without devices.
pub(crate) trait Player: Send {
    fn set_gain(&self, value: f32);
    fn set_volume(&self, value: f32);
    fn set_input(&self, input: Socket);
    fn connection(&self) -> Connection;
    fn playing(&self) -> Playing;
}

impl Player for Engine {
    fn set_gain(&self, value: f32) {
        Engine::set_gain(self, value / 10.0);
    }

    fn set_volume(&self, value: f32) {
        Engine::set_volume(self, value / 10.0);
    }

    fn set_input(&self, input: Socket) {
        Engine::set_input(self, input.into());
    }

    fn connection(&self) -> Connection {
        Engine::connection(self)
    }

    fn playing(&self) -> Playing {
        let levels = self.take_levels();
        Playing {
            interface: self.interface_name().to_owned(),
            output: self.output_name().to_owned(),
            input_levels: levels.inputs,
            output_level: levels.output,
            delay: self.delay().map(|delay| Delay {
                processing_ms: delay.processing_ms,
                hardware_ms: delay.hardware_ms,
                total_ms: delay.total_ms(),
            }),
        }
    }
}

impl From<Socket> for Input {
    fn from(socket: Socket) -> Self {
        match socket {
            Socket::One => Self::One,
            Socket::Two => Self::Two,
        }
    }
}
