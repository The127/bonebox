import BoneboxLook
import SwiftUI

/// The notes of a track in the whole window, where you change them.
struct PianoRollPage: View {
    let model: AppModel

    private var desk: PianoRollDesk { model.pianoRoll }

    var body: some View {
        VStack(spacing: 0) {
            toolbar
                .padding(.horizontal, 20)
                .frame(height: 60)
            PianoRollSurface(model: model)
                .overlay(alignment: .bottom) {
                    if !model.follows {
                        FollowButton(model: model)
                            .padding(.bottom, PianoRollSurfaceView.laneHeight + 12)
                    }
                }
            HStack(spacing: 18) {
                Text(desk.hint)
                Spacer()
                if !desk.selected.isEmpty {
                    key("Delete", "removes")
                    key("⌘D", "duplicates")
                    key("⌘C  ⌘V", "copies to the playhead")
                } else {
                    key("⇧", "and drag selects")
                    key("⌥", "and drag copies")
                    key("⌘", "ignores the grid")
                }
            }
            .font(.look(.small))
            .foregroundStyle(Look.soft)
            .lineLimit(1)
            .padding(.horizontal, 20)
            .frame(height: 36)
        }
        .background(Look.panel)
    }

    private func key(_ key: String, _ text: String) -> some View {
        HStack(spacing: 6) {
            KeyHint(key)
            Text(text)
        }
        .fixedSize()
    }

    private var toolbar: some View {
        @Bindable var desk = desk
        return HStack(spacing: 12) {
            Menu {
                ForEach(desk.tracks) { track in
                    Button(track.name) { model.select(track: track.id) }
                }
            } label: {
                MenuLabel(name: model.track?.name ?? "")
            }
            .menuStyle(.button)
            .menuIndicator(.hidden)
            .buttonStyle(BigButton(height: .medium))
            .fixedSize()
            .help("Edit another track")
            Text("Grid").foregroundStyle(Look.soft).padding(.leading, 8)
            Segments(RollGrid.allCases.map { ($0, $0.rawValue) }, used: desk.grid) {
                desk.grid = $0
            }
            .help("Where notes land. T is for triplets.")
            Menu {
                Button("100 %") { desk.quantize(strength: 1) }
                Button("75 %") { desk.quantize(strength: 0.75) }
                Button("50 %") { desk.quantize(strength: 0.5) }
            } label: {
                MenuLabel(name: "Quantize")
            }
            .menuStyle(.button)
            .menuIndicator(.hidden)
            .buttonStyle(BigButton(height: .medium))
            .fixedSize()
            .disabled(desk.grid == .off)
            .help(
                "Moves the selected notes to the grid, or all if none is selected (Q). "
                    + "With less than 100 % they keep some of their feel.")
            Spacer()
            Toggle("Other tracks", isOn: $desk.showsOtherTracks)
                .toggleStyle(.switch)
                .tint(Look.bone)
                .fixedSize()
                .help("Shows the notes of the other tracks in the background")
            Button("Close") { desk.isOpen = false }
                .buttonStyle(BigButton(height: .medium))
                .fixedSize()
                .help("Back to the timeline (Esc)")
        }
        .font(.look(.body))
    }
}

/// The arrow says that there is more to choose from.
private struct MenuLabel: View {
    let name: String

    var body: some View {
        HStack(spacing: 6) {
            Text(name).lineLimit(1).frame(maxWidth: 160)
            Image(systemName: "chevron.down").font(.look(.caption, isStrong: true))
        }
    }
}
