use bonebox_engine::{
    ChainSettings, Connection, Deck, DeviceKind, DeviceSettings, Engine, Input, KNOBS, Voicing,
};
use bonebox_project::{AmpModel, Effect, EffectKind, Track};

use crate::{Connected, Delay, Settings, Socket};

/// What the studio needs from the audio engine. Tests use one without devices.
pub(crate) trait Player: Send {
    fn deck(&self) -> &Deck;
    fn deck_mut(&mut self) -> &mut Deck;
    fn connection(&self) -> Connection;
    /// The audio interface, if there is one, and the output.
    fn names(&self) -> (Option<String>, String);
    fn delay(&self) -> Option<Delay>;

    fn has_interface(&self) -> bool {
        self.names().0.is_some()
    }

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

    fn names(&self) -> (Option<String>, String) {
        (self.interface_name().map(ToOwned::to_owned), self.output_name().to_owned())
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

/// The chain of a track for the engine.
pub(crate) fn chain(track: &Track, settings: &Settings, is_heard: bool) -> ChainSettings {
    let device = |effect: &Effect| {
        let (kind, first) = match effect.kind {
            EffectKind::Amp => (amp(track.amp), Some(settings.gain)),
            EffectKind::Gate => (DeviceKind::Gate, None),
            EffectKind::Compressor => (DeviceKind::Compressor, None),
            EffectKind::Overdrive => (DeviceKind::Overdrive, None),
            EffectKind::Distortion => (DeviceKind::Distortion, None),
            EffectKind::Chorus => (DeviceKind::Chorus, None),
            EffectKind::Delay => (DeviceKind::Delay, None),
            EffectKind::Reverb => (DeviceKind::Reverb, None),
        };
        let mut knobs = [0.0; KNOBS];
        let values = first.into_iter().chain(effect.knobs.iter().copied());
        for (knob, value) in knobs.iter_mut().zip(values) {
            *knob = value / 10.0;
        }
        DeviceSettings { id: effect.id, kind, is_on: effect.is_on, knobs }
    };
    ChainSettings {
        devices: track.effects.iter().map(device).collect(),
        volume: if is_heard { settings.volume / 10.0 } else { 0.0 },
    }
}

fn amp(model: AmpModel) -> DeviceKind {
    DeviceKind::Amp(match model {
        AmpModel::Boneshaker1 => return DeviceKind::Boneshaker,
        AmpModel::Guitar1 => Voicing::Guitar,
        AmpModel::Guitar2 => Voicing::EvenGuitar,
        AmpModel::Bass1 => Voicing::Bass,
        AmpModel::Bass2 => Voicing::EvenBass,
        AmpModel::Clean1 => Voicing::Clean,
        AmpModel::Drums1 => Voicing::Drums,
    })
}
