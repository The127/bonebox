import SwiftUI
import UniformTypeIdentifiers

/// The beat of a drum track. Click a step for a normal hit, again for a loud one,
/// and once more to take it out.
struct DrumsPanel: View {
    let model: AppModel
    let track: Status.Track
    let drums: Song.Drums

    private var groove: Song.Groove? { drums.grooves.first { $0.id == model.selectedClip } }
    private var color: Color { Look.color(of: .drums) }

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            header
            HStack(alignment: .top, spacing: 28) {
                if let groove {
                    StepGrid(model: model, track: track, drums: drums, groove: groove)
                } else {
                    noBeat
                }
                settings.frame(width: 250)
            }
        }
    }

    private var header: some View {
        HStack(spacing: 8) {
            Text(track.name).font(.system(size: 16, weight: .semibold)).foregroundStyle(color)
                .padding(.trailing, 10)
            if let groove {
                ForEach(Style.allCases, id: \.self) { style in
                    Button(style.name) { model.send(.setStyle(groove: groove.id, style)) }
                        .buttonStyle(BigButton(height: 36))
                }
                Spacer()
                Button("Repeat after") { model.repeatGroove(groove, on: track.id) }
                    .buttonStyle(BigButton(height: 36))
                    .help("Puts a copy behind it, which you can change on its own.")
                Button {
                    model.removeSelectedClip()
                } label: {
                    Image(systemName: "trash")
                }
                .buttonStyle(BigButton(height: 36))
                .help("Takes this beat out of the song")
                .accessibilityLabel("Remove beat")
            }
        }
        .frame(height: 36)
    }

    private var noBeat: some View {
        VStack(alignment: .leading, spacing: 14) {
            Text("Click a beat to change it.").foregroundStyle(Look.soft)
            Button("Add a beat at bar \((model.status?.playheadBar ?? 0) + 1)") {
                model.addGroove(on: track.id)
            }
            .buttonStyle(BigButton(fill: Look.bone, text: .black))
            if (model.status?.tracks.count ?? 0) > 1 {
                Button("Remove track") { model.send(.removeTrack(track.id)) }
                    .buttonStyle(BigButton())
            }
        }
        .font(.system(size: 14))
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    private var settings: some View {
        VStack(alignment: .leading, spacing: 8) {
            row("Kit") {
                ForEach(KitName.allCases, id: \.self) { kit in
                    choice(kit.name, isUsed: kit == drums.kit) {
                        model.send(.setKit(track: track.id, kit))
                    }
                }
            }
            if let groove {
                row("Beat") {
                    ForEach([1, 2], id: \.self) { bars in
                        choice(bars == 1 ? "1 bar" : "2 bars", isUsed: bars == groove.pattern.bars)
                        { model.send(.setPatternBars(groove: groove.id, bars)) }
                    }
                }
                row("Plays") {
                    Button("−") {
                        model.send(.setGrooveBars(groove: groove.id, max(groove.bars - 1, 1)))
                    }
                    .buttonStyle(BigButton(height: 36))
                    .accessibilityLabel("One bar less")
                    Text(groove.bars == 1 ? "1 bar" : "\(groove.bars) bars")
                        .monospacedDigit()
                        .frame(maxWidth: .infinity)
                    Button("+") { model.send(.setGrooveBars(groove: groove.id, groove.bars + 1)) }
                        .buttonStyle(BigButton(height: 36))
                        .accessibilityLabel("One bar more")
                }
            }
            row("Volume") {
                Slider(
                    value: Binding(
                        get: { track.volume },
                        set: { model.send(.setVolume(track: track.id, $0)) }), in: 0...10
                ) { Text("Volume") }
                .labelsHidden()
                .tint(color)
            }
        }
        .font(.system(size: 14))
    }

    private func row(_ name: String, @ViewBuilder content: () -> some View) -> some View {
        HStack(spacing: 8) {
            Text(name).foregroundStyle(Look.soft).frame(width: 56, alignment: .leading)
            content()
        }
        .frame(height: 36)
    }

    private func choice(_ name: String, isUsed: Bool, choose: @escaping () -> Void) -> some View {
        Button(action: choose) { Text(name).frame(maxWidth: .infinity) }
            .buttonStyle(
                BigButton(
                    fill: isUsed ? Look.bone : Look.raised, text: isUsed ? .black : Look.ink,
                    height: 36)
            )
            .accessibilityAddTraits(isUsed ? .isSelected : [])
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
        guard model.activity == .playing, let beat = model.status?.beat,
            beat >= groove.start, beat < groove.start + Double(groove.bars * 4)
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
            RoundedRectangle(cornerRadius: 5)
                .fill(isStrongBeat ? Look.raised : Look.ground)
                .overlay {
                    if strength > 0 {
                        RoundedRectangle(cornerRadius: 5)
                            .fill(Look.color(of: .drums).opacity(0.25 + strength * 0.75))
                    }
                }
                .overlay {
                    if step == playingStep {
                        RoundedRectangle(cornerRadius: 5).fill(.white.opacity(0.25))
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
            .help("Click to hear it. Drop a sound file here to use your own.")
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
            .help(ownFile == nil ? "Use a sound file of your own" : "Go back to the kit")
            .accessibilityLabel(ownFile == nil ? "Load a sound file" : "Remove the sound file")
        }
        .font(.system(size: 13))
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
        panel.message = "Choose a sound for the \(drum.name.lowercased())"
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
