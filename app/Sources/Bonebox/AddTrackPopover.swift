import SwiftUI

/// Asks what a new track is for. The answer decides its sound, its input and
/// whether it can be tuned.
struct AddTrackPopover: View {
    let model: AppModel

    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            Text("What do you want to record?").font(.system(size: 18, weight: .semibold))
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
                            Text(instrument.name).font(.system(size: 16, weight: .semibold))
                            Text(instrument.hint).font(.system(size: 13)).foregroundStyle(Look.soft)
                        }
                        .frame(width: 128, height: 188)
                        .background(Look.raised, in: .rect(cornerRadius: 14))
                        .contentShape(.rect)
                    }
                    .buttonStyle(.plain)
                }
            }
        }
        .foregroundStyle(Look.ink)
        .padding(22)
        .background(Look.panel)
    }
}
