import SwiftUI

struct AmpView: View {
    @Bindable var model: AmpModel

    private var playing: Status.Playing? { model.status?.playing }

    var body: some View {
        Form {
            if let problem = model.problem ?? model.status?.problem {
                Label(problem, systemImage: "exclamationmark.triangle.fill")
                    .symbolRenderingMode(.multicolor)
            }

            Section("Guitar") {
                Picker("Input", selection: $model.input) {
                    Text("1").tag(Socket.one)
                    Text("2").tag(Socket.two)
                }
                .pickerStyle(.segmented)
                LabeledContent("Input 1") { LevelMeter(level: model.inputMeters[0]) }
                LabeledContent("Input 2") { LevelMeter(level: model.inputMeters[1]) }
            }

            Section("Amp") {
                AmpSlider(name: "Gain", value: $model.gain, standard: 5)
                AmpSlider(name: "Volume", value: $model.volume, standard: 3)
                LabeledContent("Output") { LevelMeter(level: model.outputMeter) }
            }

            Section("Connection") {
                LabeledContent("From", value: playing?.interface ?? "Not playing")
                LabeledContent("To", value: playing?.output ?? "Not playing")
                LabeledContent("Delay", value: delay)
            }
        }
        .formStyle(.grouped)
        .frame(minWidth: 400, minHeight: 440)
        .toolbar {
            ToolbarItem(placement: .primaryAction) {
                PlayButton(model: model)
                    .buttonStyle(.borderedProminent)
                    .help(model.isPlaying ? "Stop (Space)" : "Play (Space)")
            }
        }
        .task { await model.refreshUntilCancelled() }
    }

    private var delay: String {
        guard let delay = playing?.delay else { return "Not playing" }
        let total = delay.totalMs.formatted(.number.precision(.fractionLength(0)))
        let hardware = delay.hardwareMs.formatted(.number.precision(.fractionLength(0)))
        return "\(total) ms, \(hardware) of them in the devices"
    }
}

/// A slider that goes back to its standard value on a double click.
private struct AmpSlider: View {
    let name: String
    @Binding var value: Float
    let standard: Float

    var body: some View {
        LabeledContent {
            Slider(value: $value, in: 0...10) { Text(name) }
                .labelsHidden()
            Text(value, format: .number.precision(.fractionLength(1)))
                .monospacedDigit()
                .frame(width: 34, alignment: .trailing)
        } label: {
            Text(name)
                .onTapGesture(count: 2) { value = standard }
                .help("Double-click to reset")
        }
    }
}
