use bonebox_engine::{AmpSettings, Connection, Deck, Engine, Input, Voicing};

use bonebox_project::AmpModel;

use crate::{Connected, Delay, Settings, Socket};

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
            output_ms: delay.total_ms() - delay.input_ms,
        })
    }
}

pub(crate) fn input(socket: Socket) -> Input {
    match socket {
        Socket::One => Input::One,
        Socket::Two => Input::Two,
    }
}

pub(crate) fn amp(model: AmpModel, settings: &Settings, is_heard: bool) -> AmpSettings {
    let voicing = match model {
        AmpModel::Guitar1 => Voicing::Guitar,
        AmpModel::Guitar2 => Voicing::EvenGuitar,
        AmpModel::Bass1 => Voicing::Bass,
        AmpModel::Bass2 => Voicing::EvenBass,
        AmpModel::Clean1 => Voicing::Clean,
        AmpModel::Drums1 => Voicing::Drums,
    };
    let volume = if is_heard { settings.volume / 10.0 } else { 0.0 };
    AmpSettings { voicing, gain: settings.gain / 10.0, volume }
}
