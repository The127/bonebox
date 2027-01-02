import BoneboxLook
import SwiftUI

/// All tracks except the drums next to each other. A click goes to one.
struct PlayerButtons: View {
    let model: AppModel
    /// The one that you see.
    let track: Status.Track?

    var body: some View {
        ScrollViewReader { list in
            ScrollView(.horizontal) {
                HStack(spacing: 4) {
                    ForEach(model.players) { player in
                        PlayerButton(player: player, isUsed: player.id == track?.id) {
                            model.select(track: player.id)
                        }
                        .id(player.id as Int?)
                    }
                }
            }
            .scrollIndicators(.never)
            .onAppear { list.scrollTo(track?.id) }
            .onChange(of: track?.id) { _, id in withAnimation { list.scrollTo(id) } }
        }
    }
}

private struct PlayerButton: View {
    let player: Status.Track
    let isUsed: Bool
    let choose: () -> Void

    var body: some View {
        Button(action: choose) {
            HStack(spacing: 8) {
                InstrumentIcon(
                    instrument: player.instrument, color: Look.color(of: player.instrument)
                )
                .frame(width: 16, height: 32)
                Text(player.name).foregroundStyle(isUsed ? Look.ink : Look.soft)
            }
        }
        .buttonStyle(BigButton(isUsed ? .chosen : .quiet))
        .fixedSize()
        .accessibilityAddTraits(isUsed ? .isSelected : [])
    }
}
