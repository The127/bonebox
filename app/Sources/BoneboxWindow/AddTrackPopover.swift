import BoneboxLook
import SwiftUI

/// Asks what a new track is for. The answer decides its sound, its input and
/// whether it can be tuned.
struct AddTrackPopover: View {
    let model: AppModel

    var body: some View {
        PopoverFrame("What is the track for?") {
            HStack(spacing: 12) {
                ForEach(Instrument.allCases, id: \.self) { instrument in
                    Button {
                        model.add(instrument)
                    } label: {
                        VStack(spacing: 8) {
                            InstrumentIcon(
                                instrument: instrument, color: Look.color(of: instrument)
                            )
                            .frame(width: 60, height: 110)
                            Text(instrument.name).font(.look(.title))
                            Text(instrument.hint).font(.look(.small)).foregroundStyle(Look.soft)
                        }
                        .frame(width: 128, height: 188)
                        .background(Look.raised, in: .rect(cornerRadius: Look.Radius.large))
                        .contentShape(.rect)
                    }
                    .buttonStyle(.plain)
                }
            }
        }
    }
}
