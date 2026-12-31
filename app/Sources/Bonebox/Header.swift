import SwiftUI

/// The controls that are always there.
struct Header: View {
    @Bindable var model: AppModel

    private var status: Status? { model.status }

    var body: some View {
        HStack(spacing: 12) {
            Text(status?.song ?? "")
                .font(.system(size: 15, weight: .semibold))
                .lineLimit(1)
                .frame(minWidth: 90, maxWidth: .infinity, alignment: .leading)

            Button {
                model.recordOrStop()
            } label: {
                HStack(spacing: 9) {
                    Image(systemName: model.isRecording ? "stop.fill" : "circle.fill")
                    Text(model.isRecording ? "Stop" : "Record")
                    KeyHint(key: "R")
                }
            }
            .buttonStyle(BigButton(fill: Look.record, text: .black))

            Button {
                model.playOrStop()
            } label: {
                HStack(spacing: 9) {
                    Image(systemName: model.activity == .playing ? "stop.fill" : "play.fill")
                    KeyHint(key: "Space")
                }
            }
            .buttonStyle(BigButton())
            .disabled(model.isRecording)
            .accessibilityLabel(model.activity == .playing ? "Stop" : "Play")

            loop
            tempo

            HStack(spacing: 12) {
                if let seconds = status?.keepableSeconds, !model.tunerIsOn {
                    Button {
                        model.keep()
                    } label: {
                        HStack(spacing: 8) {
                            Text("Keep that")
                            Text(Duration.seconds(seconds), format: .time(pattern: .minuteSecond))
                                .fontWeight(.regular)
                                .monospacedDigit()
                            KeyHint(key: "K")
                        }
                    }
                    .buttonStyle(BigButton(fill: Look.bone, text: .black))
                    .help("Turns what you just played into a take")
                }
                VStack(alignment: .trailing, spacing: 5) {
                    LevelMeter(level: model.inputMeter).accessibilityLabel("Input level")
                    PeakReadout(level: model.inputMeter) { model.resetMeters() }
                }
                .frame(width: 130)
                if model.track?.canTune ?? false {
                    Button {
                        model.send(.setTuner(!model.tunerIsOn))
                    } label: {
                        HStack(spacing: 8) {
                            Text(model.tunerIsOn ? "Done" : "Tune")
                            KeyHint(key: "T")
                        }
                    }
                    .buttonStyle(BigButton())
                    .disabled(model.isRecording)
                }
            }
            .fixedSize()
            .frame(maxWidth: .infinity, alignment: .trailing)
        }
        .padding(.leading, 88)
        .padding(.trailing, 16)
        .frame(height: 68)
        .background(Look.panel)
        .overlay(alignment: .bottom) { Look.line.frame(height: 1) }
    }

    private var loop: some View {
        Menu {
            Button("No loop") { model.send(.setLoop(bars: nil)) }
            ForEach([1, 2, 4, 8, 16], id: \.self) { bars in
                Button(bars == 1 ? "1 bar" : "\(bars) bars") { model.send(.setLoop(bars: bars)) }
            }
        } label: {
            HStack(spacing: 7) {
                Image(systemName: "repeat")
                Text(status?.loopBars.map { $0 == 1 ? "1 bar" : "\($0) bars" } ?? "Loop")
            }
        }
        .menuStyle(.button)
        .menuIndicator(.hidden)
        .buttonStyle(
            BigButton(
                fill: status?.loopBars == nil ? Look.raised : Look.bone,
                text: status?.loopBars == nil ? Look.ink : .black)
        )
        .fixedSize()
        .disabled(model.isRecording)
        .help("Repeats bars from the playhead on. L turns it on and off.")
    }

    private var tempo: some View {
        Button {
            model.openTempo()
        } label: {
            Text(tempoLabel).monospacedDigit()
        }
        .buttonStyle(BigButton())
        .fixedSize()
        .disabled(model.isRecording)
        .popover(isPresented: $model.showsTempo) { TempoPopover(model: model) }
    }

    /// While you tap, it shows what you tapped so far.
    private var tempoLabel: String {
        if model.taps.count > 0 {
            return model.taps.beatsPerMinute.map { "\(Int($0)) BPM" } ?? "Keep tapping"
        }
        let tempo = status?.tempo ?? 120
        return "\(tempo.formatted(.number.precision(.fractionLength(0...1)))) BPM"
    }
}
