use std::collections::HashMap;
use std::sync::Arc;

use bonebox_drums::{Kit, Sample, render};
use bonebox_project::{Drums, Folder, KitName, Tempo};

/// Turns drum tracks into sound, and remembers what it already made.
#[derive(Default)]
pub(crate) struct Drummer {
    sample_rate: f64,
    kits: HashMap<KitName, Kit>,
    /// By file name. `None` if the file can't be read.
    own: HashMap<String, Option<Sample>>,
    /// By the id of the track.
    played: HashMap<u32, Played>,
}

struct Played {
    drums: Drums,
    tempo: Tempo,
    sound: Arc<[f32]>,
}

impl Drummer {
    pub(crate) fn play(
        &mut self,
        track: u32,
        drums: &Drums,
        tempo: Tempo,
        sample_rate: f64,
        folder: &Folder,
    ) -> Arc<[f32]> {
        self.use_rate(sample_rate);
        if let Some(played) = self.played.get(&track)
            && played.drums == *drums
            && played.tempo == tempo
        {
            return Arc::clone(&played.sound);
        }
        let kit = self.kit(drums, sample_rate, folder);
        let sound: Arc<[f32]> = render(drums, &kit, tempo, sample_rate).into();
        let played = Played { drums: drums.clone(), tempo, sound: Arc::clone(&sound) };
        self.played.insert(track, played);
        sound
    }

    /// The kit of a track, with your own samples in it.
    pub(crate) fn kit(&mut self, drums: &Drums, sample_rate: f64, folder: &Folder) -> Kit {
        self.use_rate(sample_rate);
        let load = || Kit::load(drums.kit, sample_rate);
        let mut kit = self.kits.entry(drums.kit).or_insert_with(load).clone();
        for (drum, file) in &drums.own {
            let read = || {
                let (samples, rate) = folder.read_sample(file).ok()?;
                Some(Sample::own(&samples, rate, sample_rate))
            };
            // The drum of the kit plays if your own one is missing.
            if let Some(sample) = self.own.entry(file.clone()).or_insert_with(read) {
                kit.replace(*drum, sample.clone());
            }
        }
        kit
    }

    fn use_rate(&mut self, sample_rate: f64) {
        if (self.sample_rate - sample_rate).abs() > 1.0 {
            *self = Self { sample_rate, ..Self::default() };
        }
    }
}
