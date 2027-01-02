import BoneboxLook
import SwiftUI

/// Sets the speed: type it, tap it, or nudge it.
struct TempoPopover: View {
    let model: AppModel
    @FocusState private var isTyping: Bool

    private var tempo: Double { model.status?.tempo ?? 120 }

    var body: some View {
        PopoverFrame(width: 380) {
            HStack(spacing: 10) {
                TextField(
                    "Tempo",
                    text: Binding(get: { model.typedTempo }, set: { model.typeTempo($0) })
                )
                .textFieldStyle(.plain)
                .font(.stage(40))
                .monospacedDigit()
                .multilineTextAlignment(.center)
                .focused($isTyping)
                .frame(width: 120, height: 60)
                .background(Look.ground, in: .rect(cornerRadius: Look.Radius.large))
                .onSubmit { model.useTypedTempo() }
                Text("BPM").foregroundStyle(Look.soft)
                Spacer(minLength: 20)
                Button("−") { model.nudgeTempo(by: -1) }.accessibilityLabel("Slower")
                Button("+") { model.nudgeTempo(by: 1) }.accessibilityLabel("Faster")
            }
            Button {
                model.tapTempo()
            } label: {
                HStack(spacing: 10) {
                    Text(tapLabel)
                    KeyHint("B")
                }
                .frame(maxWidth: .infinity)
            }
            .buttonStyle(BigButton(.filled, height: .huge))
            if !model.clips.isEmpty {
                Text("Recordings aren't time-stretched. Only MIDI and drums follow the tempo.")
                    .font(.look(.small))
                    .fixedSize(horizontal: false, vertical: true)
                    .foregroundStyle(Look.soft)
            }
        }
        .buttonStyle(BigButton())
        .onAppear { isTyping = true }
    }

    private var tapLabel: String {
        switch model.taps.count {
        case 0: "Tap tempo"
        case 1, 2: "Keep tapping"
        default: "\(Int(model.taps.beatsPerMinute ?? tempo)) BPM"
        }
    }
}
