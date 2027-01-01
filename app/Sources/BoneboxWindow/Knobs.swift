import BoneboxLook
import SwiftUI

/// The volume and the gain of a track, and the knobs of its effects.
///
/// They aren't in `status`, because they change with every pixel that you drag. If they
/// were, the whole window would be drawn again each time, and the song would stutter.
@MainActor
@Observable
final class Knobs {
    fileprivate(set) var volume: Float = 0
    fileprivate(set) var gain: Float = 0
    /// By the id of the effect and the name of the knob.
    fileprivate(set) var effects: [Int: [String: Float]] = [:]
}

extension Knobs {
    func update(from track: Status.Track) {
        if volume != track.volume { volume = track.volume }
        if gain != track.gain { gain = track.gain }
        let values = track.effects.map { effect in
            (effect.id, Dictionary(uniqueKeysWithValues: effect.knobs.map { ($0.name, $0.value) }))
        }
        let effects = Dictionary(uniqueKeysWithValues: values)
        if self.effects != effects { self.effects = effects }
    }
}

/// These are views of their own, so that only they are drawn again.
struct VolumeSlider: View {
    let model: AppModel
    let track: Int
    var isSmall = false

    var body: some View {
        let volume = model.knobs(of: track).volume
        if isSmall {
            Slider(value: Binding(get: { volume }, set: { change(to: $0) }), in: 0...10) {
                Text("Volume")
            }
            .labelsHidden()
            .controlSize(.mini)
            .tint(Look.soft)
            .frame(height: 18)
            .help("Volume")
        } else {
            NamedSlider("Volume", value: volume, change: change)
        }
    }

    private func change(to volume: Float) {
        model.send(.setVolume(track: track, volume))
    }
}

struct GainSlider: View {
    let model: AppModel
    let track: Status.Track

    var body: some View {
        NamedSlider(track.gainName, value: model.knobs(of: track.id).gain) {
            model.send(.setGain(track: track.id, $0))
        }
    }
}

/// A knob on a drawn effect.
struct KnobDial: View {
    let model: AppModel
    let track: Int
    let effect: Status.Effect
    let name: String

    var body: some View {
        let value = model.knobs(of: track).effects[effect.id]?[name] ?? 0
        Dial(name.capitalized, value: value, isOnPlate: effect.kind == .amp) {
            model.send(.setKnob(track: track, effect: effect.id, name, $0))
        }
    }
}

/// The gain and the volume of a track, on the plate of its amp.
struct AmpDials: View {
    let model: AppModel
    let track: Status.Track

    var body: some View {
        let knobs = model.knobs(of: track.id)
        Dial(track.gainName, value: knobs.gain, isOnPlate: true) {
            model.send(.setGain(track: track.id, $0))
        }
        Dial("Volume", value: knobs.volume, isOnPlate: true) {
            model.send(.setVolume(track: track.id, $0))
        }
    }
}

extension Status.Track {
    /// A guitarist looks for distortion, and a singer for gain.
    var gainName: String {
        switch amp {
        case .guitar1, .guitar2, .bass1, .bass2, .boneshaker1: "Distortion"
        case .clean1, .drums1: "Gain"
        }
    }
}
