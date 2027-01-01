import BoneboxLook
import SwiftUI

/// Moves the notes in Perform, so that they reach the line when you want to play them.
struct TimingPopover: View {
    let model: AppModel

    var body: some View {
        PopoverFrame("Note timing", width: 380) {
            VStack(spacing: 6) {
                Slider(
                    value: Binding(
                        get: { model.notesEarlierMs }, set: { model.setNotesEarlier(ms: $0) }),
                    in: AppModel.mostTimingMs, step: 10
                ) { Text("Note timing") }
                .labelsHidden()
                .controlSize(.large)
                .tint(Look.soft)
                HStack {
                    Text("Later")
                    Spacer()
                    Text("Earlier")
                }
                .font(.look(.small))
                .foregroundStyle(Look.soft)
            }
            HStack {
                Text(model.timing).monospacedDigit()
                Spacer()
                Button("Reset") { model.setNotesEarlier(ms: 0) }
                    .buttonStyle(BigButton())
                    .disabled(model.notesEarlierMs == 0)
            }
            Text(
                "In the middle, a note reaches the line when you hear its beat. If you always play late, move the notes earlier. Recordings don't change."
            )
            .font(.look(.small))
            .fixedSize(horizontal: false, vertical: true)
            .foregroundStyle(Look.soft)
        }
    }
}
