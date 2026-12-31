import BoneboxLook
import SwiftUI
import UniformTypeIdentifiers

/// The beat of a drum track. Click a step for a normal hit, again for a loud one,
/// and once more to take it out.
struct BeatTab: View {
    let model: AppModel
    let track: Status.Track
    let drums: Song.Drums

    private var groove: Song.Groove? { drums.grooves.first { $0.id == model.selectedClip } }

    var body: some View {
        if let groove {
            HStack(alignment: .top, spacing: 28) {
                StepGrid(model: model, track: track, drums: drums, groove: groove)
                settings(of: groove).frame(width: 312)
            }
        } else {
            VStack(alignment: .leading, spacing: 14) {
                Text("Select a pattern in the timeline to edit it.").foregroundStyle(Look.soft)
                Button("Add pattern at bar \((model.status?.playheadBar ?? 0) + 1)") {
                    model.addGroove(on: track.id)
                }
                .buttonStyle(BigButton(.filled))
            }
            .font(.look(.body))
        }
    }

    private func settings(of groove: Song.Groove) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            Flow(spacing: 6) {
                ForEach(Style.allCases, id: \.self) { style in
                    Button(style.name) { model.send(.setStyle(groove: groove.id, style)) }
                        .buttonStyle(BigButton(height: .small))
                        .help("Replaces the pattern with this preset")
                }
            }
            row("Length") {
                Segments(
                    [(1, "1 bar"), (2, "2 bars")], used: groove.pattern.bars
                ) { model.send(.setPatternBars(groove: groove.id, $0)) }
            }
            row("Repeat") {
                Button("−") {
                    model.send(.setGrooveBars(groove: groove.id, max(groove.bars - 1, 1)))
                }
                .accessibilityLabel("One bar fewer")
                Text(groove.bars == 1 ? "1 bar" : "\(groove.bars) bars")
                    .monospacedDigit()
                    .lineLimit(1)
                    .frame(width: 66)
                Button("+") { model.send(.setGrooveBars(groove: groove.id, groove.bars + 1)) }
                    .accessibilityLabel("One bar more")
                Spacer(minLength: 0)
                Button("Duplicate") { model.repeatGroove(groove, on: track.id) }
                    .help("Adds an independent copy after this one.")
            }
            .buttonStyle(BigButton(height: .small))
        }
        .font(.look(.body))
    }

    private func row(_ name: String, @ViewBuilder content: () -> some View) -> some View {
        HStack(spacing: 6) {
            Text(name).foregroundStyle(Look.soft).frame(width: 50, alignment: .leading)
            content()
        }
        .frame(height: 36)
    }
}

private struct StepGrid: View {
    let model: AppModel
    let track: Status.Track
    let drums: Song.Drums
    let groove: Song.Groove

    private static let stepsPerBeat = 4
    private static let rowHeight = 23.0

    private var steps: Int { groove.pattern.bars * 4 * Self.stepsPerBeat }

    /// The step that you hear right now.
    private var playingStep: Int? {
        let beat = model.beat
        guard model.activity == .playing, beat >= groove.start,
            beat < groove.start + Double(groove.bars * 4)
        else { return nil }
        return Int((beat - groove.start) * Double(Self.stepsPerBeat)) % steps
    }

    var body: some View {
        VStack(spacing: 3) {
            ForEach(Drum.allCases, id: \.self) { drum in
                HStack(spacing: 3) {
                    DrumLabel(model: model, track: track.id, drum: drum, ownFile: drums.own[drum])
                    ForEach(0..<steps, id: \.self) { step in
                        self.step(drum, step)
                            .padding(.leading, step > 0 && step % Self.stepsPerBeat == 0 ? 4 : 0)
                    }
                }
                .frame(height: Self.rowHeight)
            }
        }
    }

    private func step(_ drum: Drum, _ step: Int) -> some View {
        let beat = Double(step) / Double(Self.stepsPerBeat)
        let strength = groove.pattern.strength(of: drum, at: beat)
        let isStrongBeat = step / Self.stepsPerBeat % 2 == 0
        let next = strength == 0 ? 0.7 : strength < 0.95 ? 1.0 : 0
        return Button {
            model.send(.setHit(groove: groove.id, drum, beat: beat, strength: next))
        } label: {
            RoundedRectangle(cornerRadius: Look.Radius.small)
                .fill(isStrongBeat ? Look.raised : Look.ground)
                .overlay {
                    if strength > 0 {
                        RoundedRectangle(cornerRadius: Look.Radius.small)
                            .fill(Look.color(of: .drums).opacity(0.25 + strength * 0.75))
                    }
                }
                .overlay {
                    if step == playingStep {
                        RoundedRectangle(cornerRadius: Look.Radius.small).fill(
                            Look.ink.opacity(0.25))
                    }
                }
                .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .accessibilityLabel("\(drum.name), step \(step + 1)")
        .accessibilityValue(strength == 0 ? "off" : strength < 0.95 ? "on" : "loud")
    }
}

/// The name of a drum. A click plays it. Drop a sound file on it to use your own.
private struct DrumLabel: View {
    let model: AppModel
    let track: Int
    let drum: Drum
    let ownFile: String?

    var body: some View {
        HStack(spacing: 2) {
            Button {
                model.send(.playDrum(track: track, drum))
            } label: {
                Text(ownFile.map { String($0.dropLast(4)) } ?? drum.name)
                    .lineLimit(1)
                    .foregroundStyle(ownFile == nil ? Look.ink : Look.bone)
                    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .leading)
                    .contentShape(.rect)
            }
            .buttonStyle(.plain)
            .help("Click to preview. Drop an audio file here to replace the sample.")
            Button {
                if ownFile == nil {
                    chooseFile()
                } else {
                    model.send(.removeSample(track: track, drum))
                }
            } label: {
                Image(systemName: ownFile == nil ? "folder" : "xmark.circle.fill")
                    .foregroundStyle(Look.soft)
                    .frame(width: 24, height: 23)
                    .contentShape(.rect)
            }
            .buttonStyle(.plain)
            .help(ownFile == nil ? "Replace the sample" : "Restore the sample of the kit")
            .accessibilityLabel(ownFile == nil ? "Replace the sample" : "Restore the sample")
        }
        .font(.look(.small))
        .frame(width: 118)
        .dropDestination(for: URL.self) { files, _ in
            guard let file = files.first else { return false }
            model.loadSample(file, track: track, drum: drum)
            return true
        }
    }

    private func chooseFile() {
        let panel = NSOpenPanel()
        panel.allowedContentTypes = [.audio]
        panel.message = "Choose a sample for the \(drum.name.lowercased())"
        if panel.runModal() == .OK, let file = panel.url {
            model.loadSample(file, track: track, drum: drum)
        }
    }
}

extension Drum {
    var name: String {
        switch self {
        case .crash: "Crash"
        case .openHat: "Open hat"
        case .hiHat: "Hi-hat"
        case .highTom: "High tom"
        case .floorTom: "Floor tom"
        case .snare: "Snare"
        case .kick: "Kick"
        }
    }
}

extension KitName {
    var name: String { rawValue.capitalized }
}

extension Style {
    var name: String {
        switch self {
        case .rock: "Rock"
        case .halfTime: "Half-time"
        case .dance: "Dance"
        case .fast: "Fast"
        case .march: "March"
        case .toms: "Toms"
        case .empty: "Empty"
        }
    }
}
