import SwiftUI

/// The sound of the guitar. You see it when nothing is selected.
struct SoundPanel: View {
    let model: AppModel

    var body: some View {
        HStack(alignment: .top, spacing: 48) {
            VStack(alignment: .leading, spacing: 18) {
                Text("Guitar sound").font(.system(size: 16, weight: .semibold))
                    .foregroundStyle(Look.guitar)
                AmpSlider(name: "Gain", value: model.status?.gain ?? 0) { model.send(.setGain($0)) }
                AmpSlider(name: "Volume", value: model.status?.volume ?? 0) {
                    model.send(.setVolume($0))
                }
                Text("It changes your finished takes too, because they are stored without the amp.")
                    .font(.system(size: 13))
                    .foregroundStyle(Look.soft)
            }
            .frame(maxWidth: .infinity, alignment: .leading)

            VStack(alignment: .leading, spacing: 14) {
                Text("Plugged into").font(.system(size: 16, weight: .semibold))
                input(.one)
                input(.two)
                Text(connection).font(.system(size: 13)).foregroundStyle(Look.soft)
            }
            .frame(width: 300, alignment: .leading)
        }
    }

    private func input(_ socket: Socket) -> some View {
        let isUsed = model.status?.input == socket
        return Button {
            model.send(.setInput(socket))
        } label: {
            HStack(spacing: 12) {
                Image(systemName: isUsed ? "checkmark.circle.fill" : "circle")
                Text("Input \(socket.index + 1)")
                LevelMeter(level: model.inputMeters[socket.index])
            }
        }
        .buttonStyle(BigButton(text: isUsed ? Look.ink : Look.soft))
    }

    private var connection: String {
        guard let connected = model.status?.connected else { return "Not connected" }
        let devices = "\(connected.interface) to \(connected.output)"
        guard let delay = connected.delay else { return devices }
        return devices + ", \(Int(delay.totalMs.rounded())) ms delay"
    }
}

private struct AmpSlider: View {
    let name: String
    let value: Float
    let change: (Float) -> Void

    var body: some View {
        HStack(spacing: 16) {
            Text(name).font(.system(size: 15)).frame(width: 64, alignment: .leading)
            Slider(value: Binding(get: { value }, set: change), in: 0...10) { Text(name) }
                .labelsHidden()
                .controlSize(.large)
                .tint(Look.guitar)
            Text(value, format: .number.precision(.fractionLength(1)))
                .font(.system(size: 15))
                .monospacedDigit()
                .foregroundStyle(Look.soft)
                .frame(width: 36, alignment: .trailing)
        }
    }
}

/// Everything you tried at one place in the song. You see it when you click a
/// recording.
struct TakesPanel: View {
    let model: AppModel
    let clip: Song.Clip

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            HStack(spacing: 12) {
                Text(clip.takes.count == 1 ? "1 take" : "\(clip.takes.count) takes")
                    .font(.system(size: 16, weight: .semibold))
                    .foregroundStyle(Look.guitar)
                Text(
                    clip.takes.count == 1 ? "Record here again to add one." : "Click the best one."
                )
                .font(.system(size: 13))
                .foregroundStyle(Look.soft)
                Spacer()
                Button("Remove from song") { model.removeSelectedClip() }
                    .buttonStyle(BigButton())
                    .help("The recording stays on your disk. You can undo this.")
            }
            ScrollView {
                VStack(spacing: 8) {
                    ForEach(Array(clip.takes.enumerated()).reversed(), id: \.element.id) { item in
                        row(number: item.offset + 1, take: item.element)
                    }
                }
            }
        }
    }

    private func row(number: Int, take: Song.Take) -> some View {
        let isPlaying = take.id == clip.playing
        return Button {
            model.send(.chooseTake(clip: clip.id, take: take.id))
        } label: {
            HStack(spacing: 14) {
                Image(systemName: isPlaying ? "speaker.wave.2.fill" : "speaker.slash")
                    .frame(width: 22)
                Text("Take \(number)").font(.system(size: 14, weight: .semibold))
                    .frame(width: 60, alignment: .leading)
                Waveform(peaks: take.peaks, color: isPlaying ? Look.guitar : Look.soft)
                if number < 10 { KeyHint(key: "\(number)") }
            }
            .foregroundStyle(isPlaying ? Look.ink : Look.soft)
            .padding(.horizontal, 14)
            .frame(height: 46)
            .background(isPlaying ? Look.raised : Look.ground, in: .rect(cornerRadius: 10))
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .accessibilityLabel("Take \(number)")
        .accessibilityAddTraits(isPlaying ? .isSelected : [])
    }
}
