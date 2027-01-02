import BoneboxLook
import SwiftUI

/// The notes of a track in the whole window, where you change them.
struct PianoRollPage: View {
    let model: AppModel

    private var desk: PianoRollDesk { model.pianoRoll }

    var body: some View {
        VStack(spacing: 0) {
            HStack(spacing: 12) {
                PlayerButtons(model: model, track: model.track)
                Button("Close") { desk.isOpen = false }
                    .buttonStyle(BigButton(height: .medium))
                    .fixedSize()
                    .help("Back to the timeline (Esc)")
            }
            .padding(.horizontal, 20)
            .frame(height: 54)
            toolbar
                .padding(.horizontal, 20)
                .padding(.bottom, 8)
            PianoRollSurface(model: model)
                .overlay {
                    if desk.notes.isEmpty { FirstNote().allowsHitTesting(false) }
                }
                .overlay(alignment: .bottom) {
                    if model.offersToFollow {
                        FollowButton(model: model)
                            .padding(.bottom, PianoRollSurfaceView.laneHeight + 12)
                    }
                }
            HStack(spacing: 18) {
                if let summary = desk.summary {
                    Text(summary).foregroundStyle(Look.ink).monospacedDigit()
                }
                Text(desk.hint)
                Spacer()
                if !desk.selected.isEmpty {
                    key("Delete", "removes")
                    key("⌘D", "duplicates")
                    key("⌘C  ⌘V", "copies")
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
            Text("Grid").foregroundStyle(Look.soft)
            Segments(RollGrid.allCases.map { ($0, $0.rawValue) }, used: desk.grid) {
                desk.grid = $0
            }
            .help("Where notes land. T is for triplets.")
            Menu {
                Button("100 %") { desk.quantize(strength: 1) }
                Button("75 %") { desk.quantize(strength: 0.75) }
                Button("50 %") { desk.quantize(strength: 0.5) }
            } label: {
                // The arrow says that there is more to choose from.
                HStack(spacing: 6) {
                    Text("Quantize")
                    Image(systemName: "chevron.down").font(.look(.caption, isStrong: true))
                }
            }
            .menuStyle(.button)
            .menuIndicator(.hidden)
            .buttonStyle(BigButton(height: .medium))
            .fixedSize()
            .disabled(desk.grid == .off)
            .help(
                "Moves the selected notes to the grid, or all if none is selected (Q). "
                    + "With less than 100 % they keep some of their feel.")
            Button("Select") { desk.selects.toggle() }
                .buttonStyle(BigButton(desk.selects ? .filled : .normal, height: .medium))
                .fixedSize()
                .help("Drag a frame around notes to select them. Shift and drag does the same.")
                .accessibilityAddTraits(desk.selects ? .isSelected : [])
            Button("Copy") { desk.copy() }
                .buttonStyle(BigButton(height: .medium))
                .fixedSize()
                .disabled(!desk.canCopy)
                .help("Copies the selected notes (⌘C)")
            Button("Paste") { desk.paste() }
                .buttonStyle(BigButton(height: .medium))
                .fixedSize()
                .disabled(!desk.canPaste)
                .help("Goes on right behind the copied notes, or at the bar that you click (⌘V)")
            Button("Split") { desk.split() }
                .buttonStyle(BigButton(height: .medium))
                .fixedSize()
                .disabled(!desk.canCopy)
                .help("Cuts the selected notes in two, like quarter notes into 8th notes")
            Spacer()
            Toggle("Other tracks", isOn: $desk.showsOtherTracks)
                .toggleStyle(.switch)
                .tint(Look.bone)
                .fixedSize()
                .help("Shows the notes of the other tracks in the background")
        }
        .font(.look(.body))
    }
}

/// Says how to start, until there is a note.
private struct FirstNote: View {
    var body: some View {
        VStack(spacing: 10) {
            Text("Click to add your first note").font(.look(.readout))
            Text("Drag to make it longer. Higher rows are higher notes.")
                .font(.look(.body)).foregroundStyle(Look.soft)
        }
        .padding(.leading, PianoRollSurfaceView.keysWidth)
        .padding(.bottom, PianoRollSurfaceView.laneHeight)
    }
}
