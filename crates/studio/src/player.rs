use bonebox_engine::{Connection, Deck, Engine, Input};

use crate::{Connected, Delay, Socket};

/// What the studio needs from the audio engine. Tests use one without devices.
pub(crate) trait Player: Send {
    fn deck(&self) -> &Deck;
    fn deck_mut(&mut self) -> &mut Deck;
    fn connection(&self) -> Connection;
    fn names(&self) -> (String, String);
    fn delay(&self) -> Option<Delay>;

    fn describe(&self) -> Connected {
        let levels = self.deck().take_levels();
        let (interface, output) = self.names();
        Connected {
            interface,
            output,
            input_levels: levels.inputs,
            output_level: levels.output,
            delay: self.delay(),
        }
    }
}

impl Player for Engine {
    fn deck(&self) -> &Deck {
        Engine::deck(self)
    }

    fn deck_mut(&mut self) -> &mut Deck {
        Engine::deck_mut(self)
    }

    fn connection(&self) -> Connection {
        Engine::connection(self)
    }

    fn names(&self) -> (String, String) {
        (self.interface_name().to_owned(), self.output_name().to_owned())
    }

    fn delay(&self) -> Option<Delay> {
        Engine::delay(self).map(|delay| Delay {
            processing_ms: delay.processing_ms,
            hardware_ms: delay.hardware_ms,
            total_ms: delay.total_ms(),
        })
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
