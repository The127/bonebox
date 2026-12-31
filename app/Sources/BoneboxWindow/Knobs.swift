import BoneboxLook
import SwiftUI

/// The volume and the gain of a track.
///
/// They aren't in `status`, because they change with every pixel that you drag. If they
/// were, the whole window would be drawn again each time, and the song would stutter.
@MainActor
@Observable
final class Knobs {
    fileprivate(set) var volume: Float = 0
    fileprivate(set) var gain: Float = 0
}

extension Knobs {
    func update(from track: Status.Track) {
        if volume != track.volume { volume = track.volume }
        if gain != track.gain { gain = track.gain }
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
            Slider(value: Binding(get: { volume }, set: change), in: 0...10) { Text("Volume") }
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
        NamedSlider(name, value: model.knobs(of: track.id).gain) {
            model.send(.setGain(track: track.id, $0))
        }
    }

    private var name: String {
        switch track.instrument {
        case .guitar, .bass: "Distortion"
        default: "Gain"
        }
    }
}
