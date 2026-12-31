import SwiftUI

/// Sets the speed: type it, tap it, or nudge it.
struct TempoPopover: View {
    @Bindable var model: AppModel
    @FocusState private var isTyping: Bool

    private var tempo: Double { model.status?.tempo ?? 120 }

    var body: some View {
        VStack(alignment: .leading, spacing: 18) {
            HStack(spacing: 10) {
                TextField("Speed", text: $model.typedTempo)
                    .textFieldStyle(.plain)
                    .font(.system(size: 40, weight: .bold, design: .rounded))
                    .monospacedDigit()
                    .multilineTextAlignment(.center)
                    .focused($isTyping)
                    .frame(width: 120, height: 60)
                    .background(Look.ground, in: .rect(cornerRadius: 12))
                    .onSubmit { model.useTypedTempo() }
                Text("BPM").foregroundStyle(Look.soft)
                Spacer(minLength: 20)
                Button("−") { model.setTempo(tempo - 1) }.accessibilityLabel("Slower")
                Button("+") { model.setTempo(tempo + 1) }.accessibilityLabel("Faster")
            }
            Button {
                model.tapTempo()
            } label: {
                HStack(spacing: 10) {
                    Text(tapLabel)
                    KeyHint(key: "B")
                }
                .frame(maxWidth: .infinity)
            }
            .buttonStyle(BigButton(fill: Look.bone, text: .black, height: 64))
            Toggle(
                "Click while playing and recording",
                isOn: Binding(
                    get: { model.status?.click ?? true }, set: { model.send(.setClick($0)) }))
            if !model.clips.isEmpty {
                Text("Your recordings keep their speed. Only the bars and the drums move.")
                    .font(.callout)
                    .fixedSize(horizontal: false, vertical: true)
                    .foregroundStyle(Look.soft)
            }
        }
        .buttonStyle(BigButton())
        .foregroundStyle(Look.ink)
        .padding(22)
        .frame(width: 380)
        .background(Look.panel)
        .onAppear { isTyping = true }
    }

    private var tapLabel: String {
        switch model.taps.count {
        case 0: "Tap the beat"
        case 1, 2: "Keep tapping"
        default: "\(Int(model.taps.beatsPerMinute ?? tempo)) BPM"
        }
    }
}
