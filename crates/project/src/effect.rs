use serde::{Deserialize, Serialize};

/// Something in the chain of a track that changes its sound.
#[derive(Clone, Debug, PartialEq)]
pub struct Effect {
    /// Unique in the song, except for the amp, which is always [`Effect::AMP`].
    pub id: u32,
    /// What it does.
    pub kind: EffectKind,
    /// Whether the sound goes through it.
    pub is_on: bool,
    /// From 0 to 10, in the order of [`EffectKind::knobs`].
    pub knobs: Vec<f32>,
}

/// What an effect does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
// The order is the one that most people put them in, and a new effect goes to its place.
pub enum EffectKind {
    /// Silences the hum in pauses. `threshold` goes from -80 dB at 0 to -30 dB at 10, and what
    /// is quieter gets silent.
    Gate,
    /// Makes loud notes quieter. `amount` moves the threshold from -12 dB at 0 to -40 dB at 10.
    /// `level` is the volume after it: 5 changes nothing, and 10 is 12 dB louder.
    Compressor,
    /// A soft distortion. `drive` is up to 36 dB. `tone` cuts the treble above 800 Hz at 0,
    /// 2.5 kHz at 5 and 8 kHz at 10. `level` is the volume after it: 5 changes nothing, and 10
    /// is 12 dB louder.
    Overdrive,
    /// A hard distortion. `drive` goes from 14 to 48 dB. `tone` cuts the treble above 700 Hz at
    /// 0, 2.2 kHz at 5 and 7 kHz at 10. `level` is the volume after it: 5 changes nothing, and
    /// 10 is 12 dB louder.
    Distortion,
    /// The amp of the track. There is only one, and the track knows its model.
    Amp,
    /// A second voice that is slightly out of tune. `rate` is how fast it moves: 0.1 Hz at 0,
    /// 0.7 Hz at 5 and 5 Hz at 10. `depth` is how far it's out of tune. At a `mix` of 0 it's
    /// silent.
    Chorus,
    /// Echoes. `time` is 0.05 * 20^(time / 10) seconds: 0.05 at 0, 0.22 at 5 and 1 at 10. It
    /// doesn't follow the tempo. `feedback` is how many echoes come. `mix` is how loud they
    /// are, and the dry sound stays as it is.
    Delay,
    /// A room. `decay` is how long it rings, 0.5 * 16^(decay / 10) seconds: 0.5 at 0, 2 at 5 and
    /// 8 at 10. `tone` cuts its treble above 1 kHz at 0, 3.2 kHz at 5 and 10 kHz at 10. `mix` is
    /// how loud it is, and the dry sound stays as it is.
    Reverb,
}

impl Effect {
    /// The id of the amp in every track.
    pub const AMP: u32 = 0;

    pub(crate) fn new(id: u32, kind: EffectKind) -> Self {
        let knobs = kind.knobs().iter().map(|(_, value)| *value).collect();
        Self { id, kind, is_on: true, knobs }
    }

    pub(crate) fn amp() -> Self {
        Self::new(Self::AMP, EffectKind::Amp)
    }

    /// Its knobs with their names.
    pub fn named_knobs(&self) -> impl Iterator<Item = (&'static str, f32)> {
        self.kind.knobs().iter().zip(&self.knobs).map(|((name, _), value)| (*name, *value))
    }

    /// The knob with this name.
    pub fn knob_mut(&mut self, name: &str) -> Option<&mut f32> {
        let index = self.kind.knobs().iter().position(|(knob, _)| *knob == name)?;
        self.knobs.get_mut(index)
    }
}

impl EffectKind {
    /// The names of its knobs and where they start. The amp has its gain in the settings of
    /// the track.
    #[must_use]
    pub fn knobs(self) -> &'static [(&'static str, f32)] {
        match self {
            Self::Gate => &[("threshold", 4.0)],
            Self::Compressor => &[("amount", 4.0), ("level", 5.0)],
            Self::Overdrive => &[("drive", 4.0), ("tone", 5.0), ("level", 5.0)],
            Self::Distortion => &[("drive", 6.0), ("tone", 5.0), ("level", 5.0)],
            Self::Amp => &[("bass", 5.0), ("mid", 5.0), ("treble", 5.0)],
            Self::Chorus => &[("rate", 4.0), ("depth", 4.0), ("mix", 5.0)],
            Self::Delay => &[("time", 6.0), ("feedback", 4.0), ("mix", 3.0)],
            Self::Reverb => &[("decay", 4.0), ("tone", 5.0), ("mix", 3.0)],
        }
    }

    /// Its name in the song file. If its sound has to change, it gets a new name, and the old
    /// one stays. An amp has its own names.
    pub(crate) fn model(self) -> &'static str {
        match self {
            Self::Gate => "gate-1",
            Self::Compressor => "compressor-1",
            Self::Overdrive => "overdrive-1",
            Self::Distortion => "distortion-1",
            Self::Amp => "amp",
            Self::Chorus => "chorus-1",
            Self::Delay => "delay-1",
            Self::Reverb => "reverb-1",
        }
    }

    pub(crate) fn of_model(model: &str) -> Option<Self> {
        const PEDALS: [EffectKind; 7] = [
            EffectKind::Gate,
            EffectKind::Compressor,
            EffectKind::Overdrive,
            EffectKind::Distortion,
            EffectKind::Chorus,
            EffectKind::Delay,
            EffectKind::Reverb,
        ];
        PEDALS.into_iter().find(|kind| kind.model() == model)
    }
}
