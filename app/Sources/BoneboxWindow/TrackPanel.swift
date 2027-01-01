import BoneboxLook
import SwiftUI

/// Everything about the track that you clicked. The tabs stay in place, so nothing
/// moves away because you clicked something else.
struct TrackPanel: View {
    let model: AppModel
    let track: Status.Track

    private var drums: Song.Drums? { model.song.tracks.first { $0.id == track.id }?.drums }

    var body: some View {
        VStack(spacing: 0) {
            HStack(spacing: 22) {
                Text(track.name).font(.look(.title)).lineLimit(1)
                    .frame(width: 222, alignment: .leading)
                ForEach(model.tabs, id: \.self) { tab in
                    TabButton(tab.name, isUsed: tab == model.tab) { model.open(tab) }
                }
                Spacer()
                TrackMenu(model: model, track: track)
            }
            .frame(height: 46)
            Group {
                switch model.tab {
                case .sound: SoundTab(model: model, track: track, drums: drums)
                case .effects: EffectsTab(model: model, track: track)
                case .takes: TakesTab(model: model, clip: model.clip)
                case .lyrics: LyricsTab(desk: model.lyricsDesk)
                case .notes: NotesTab(model: model, track: track)
                case .beat: if let drums { BeatTab(model: model, track: track, drums: drums) }
                }
            }
            .padding(.top, 14)
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        }
        .padding(.horizontal, 20)
        .frame(height: 262)
        .background(Look.panel)
        .overlay(alignment: .top) { Look.line.frame(height: 1) }
    }
}

enum PanelTab {
    case sound, effects, takes, lyrics, notes, beat

    var name: String {
        switch self {
        case .sound: "Sound"
        case .effects: "Effects"
        case .takes: "Takes"
        case .lyrics: "Lyrics"
        case .notes: "MIDI"
        case .beat: "Pattern"
        }
    }
}

/// What you rarely need, and what takes something away.
private struct TrackMenu: View {
    let model: AppModel
    let track: Status.Track

    var body: some View {
        Menu {
            if track.instrument != .drums {
                Menu("Instrument") {
                    ForEach(Instrument.allCases.filter { $0 != .drums }, id: \.self) { instrument in
                        Button(instrument.name) {
                            model.send(.setInstrument(track: track.id, instrument))
                        }
                    }
                }
                Divider()
            }
            if model.tab == .effects, let effect = model.effect {
                Button("Remove \(effect.name(on: track))") {
                    model.send(.removeEffect(track: track.id, effect.id))
                }
            }
            if model.selectedClip != nil {
                Button(track.instrument == .drums ? "Remove pattern" : "Remove clip") {
                    model.removeSelectedClip()
                }
            }
            if track.hasNotes {
                Button("Remove all MIDI notes") { model.send(.removeNotes(track: track.id)) }
            }
            Button("Remove track") { model.send(.removeTrack(track.id)) }
                .disabled((model.status?.tracks.count ?? 0) < 2)
        } label: {
            Image(systemName: "ellipsis")
                .font(.look(.title))
                .foregroundStyle(Look.soft)
                .frame(width: 44, height: 44)
                .contentShape(.rect)
        }
        .menuStyle(.button)
        .menuIndicator(.hidden)
        .buttonStyle(.plain)
        .fixedSize()
        .help("More. You can undo everything, and recordings always stay on disk.")
        .accessibilityLabel("More for this track")
    }
}

/// How the track sounds, and how you come in.
private struct SoundTab: View {
    let model: AppModel
    let track: Status.Track
    let drums: Song.Drums?

    private static let sounds: [(name: String, program: Int)] = [
        ("Piano", 0), ("Music box", 10), ("Bell", 14), ("Organ", 19), ("Harpsichord", 6),
        ("Strings", 48), ("Choir", 52), ("Brass", 61), ("Synth", 81), ("Pad", 89),
    ]

    var body: some View {
        HStack(alignment: .top, spacing: 48) {
            VStack(alignment: .leading, spacing: 14) {
                if let drums {
                    choices(
                        KitName.allCases.map {
                            ($0.name, $0 == drums.kit, .setKit(track: track.id, $0))
                        })
                } else if track.instrument == .keys {
                    choices(
                        Self.sounds.map {
                            (
                                $0.name, $0.program == track.program,
                                .setProgram(track: track.id, $0.program)
                            )
                        })
                } else if track.effects.contains(where: { $0.kind == .amp }) {
                    GainSlider(model: model, track: track)
                }
                VolumeSlider(model: model, track: track.id)
                if hasInput {
                    Text("Non-destructive. Also applies to existing recordings.")
                        .font(.look(.small)).foregroundStyle(Look.soft)
                }
            }
            .frame(maxWidth: 560, alignment: .leading)
            Spacer(minLength: 0)
            if hasInput { InputSettings(model: model, track: track).frame(width: 360) }
        }
    }

    private var hasInput: Bool { track.instrument != .keys && track.instrument != .drums }

    private func choices(_ all: [(name: String, isUsed: Bool, command: Command)]) -> some View {
        Flow(spacing: 8) {
            ForEach(all, id: \.name) { choice in
                Button(choice.name) { model.send(choice.command) }
                    .buttonStyle(ChoiceButton(isUsed: choice.isUsed))
            }
        }
    }
}

private struct InputSettings: View {
    let model: AppModel
    let track: Status.Track

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack {
                Text("Input")
                Spacer()
                Segments(
                    [(Socket.one, "Input 1"), (.two, "Input 2")], used: track.input
                ) { model.send(.setInput(track: track.id, $0)) }
            }
            HStack {
                Text("Monitoring")
                Spacer()
                Toggle(
                    "Monitoring",
                    isOn: Binding(
                        get: { track.monitoring },
                        set: { model.send(.setMonitoring(track: track.id, $0)) })
                )
                .labelsHidden()
                .toggleStyle(.switch)
                .tint(Look.bone)
            }
            .frame(height: 30)
            LevelMeter(level: model.inputMeters[track.input.index], hasScale: true)
            HStack(alignment: .top) {
                Text(advice).foregroundStyle(Look.soft).lineLimit(2)
                Spacer()
                PeakReadout(level: model.inputMeters[track.input.index]) { model.resetMeters() }
                    .fixedSize()
            }
            .font(.look(.small))
        }
        .font(.look(.body))
    }

    private var advice: String {
        if model.lacksInterface { return "Plug in an audio interface to record." }
        if track.instrument == .voice {
            return track.monitoring
                ? "Use headphones to avoid feedback."
                : "Condenser microphones need 48V phantom power."
        }
        guard let connected = model.status?.connected else { return "Not connected" }
        let interface = connected.interface ?? ""
        guard let delay = connected.delay else { return interface }
        return "\(interface), \(Int(delay.totalMs.rounded())) ms latency"
    }
}

/// What the track has to play.
private struct NotesTab: View {
    let model: AppModel
    let track: Status.Track

    var body: some View {
        VStack(alignment: .leading, spacing: 18) {
            if track.hasNotes {
                Toggle(
                    "MIDI playback, except where there is a recording",
                    isOn: Binding(
                        get: { track.midiPlayback },
                        set: { model.send(.setMidiPlayback(track: track.id, $0)) })
                )
                .toggleStyle(.switch)
                .tint(Look.bone)
            } else {
                Text(
                    track.instrument == .keys
                        ? "Press R to record with the computer keyboard, or import a MIDI file."
                        : "Import a MIDI file to see its tab or score in Perform."
                )
                .foregroundStyle(Look.soft)
            }
            HStack(spacing: 10) {
                Button("Open piano roll") { model.togglePianoRoll() }
                    .buttonStyle(BigButton())
                    .help("Add, move and change notes (E)")
                if track.hasNotes || track.instrument == .keys {
                    Button("Open in Perform") { model.room = .perform }.buttonStyle(BigButton())
                }
                Button(track.hasNotes ? "Replace MIDI…" : "Import MIDI…") {
                    model.chooseNotes(for: track)
                }
                .buttonStyle(BigButton())
            }
        }
        .font(.look(.body))
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .contentShape(.rect)
        .dropDestination(for: URL.self) { files, _ in
            guard let file = files.first(where: Midi.isMidi) else { return false }
            model.send(.importNotes(track: track.id, path: file.path(percentEncoded: false)))
            return true
        }
    }
}

/// Everything you tried at one place in the song.
private struct TakesTab: View {
    let model: AppModel
    let clip: Song.Clip?

    private var color: Color { Look.color(of: model.track?.instrument) }

    var body: some View {
        if let clip {
            ScrollView {
                VStack(spacing: 6) {
                    ForEach(Array(clip.takes.enumerated()).reversed(), id: \.element.id) { item in
                        row(number: item.offset + 1, take: item.element, of: clip)
                    }
                    if clip.takes.count == 1 {
                        Text("Record here again to add a take.")
                            .font(.look(.small)).foregroundStyle(Look.soft).padding(.top, 6)
                    }
                }
            }
        } else {
            Text("No recordings yet. Press R to record.")
                .font(.look(.body)).foregroundStyle(Look.soft)
        }
    }

    private func row(number: Int, take: Song.Take, of clip: Song.Clip) -> some View {
        let isPlaying = take.id == clip.playing
        return Button {
            model.send(.chooseTake(clip: clip.id, take: take.id))
        } label: {
            HStack(spacing: 14) {
                Text("Take \(number)").font(.look(.body, isStrong: true))
                    .frame(width: 60, alignment: .leading)
                Waveform(peaks: take.peaks, color: isPlaying ? color : Look.soft.opacity(0.6))
                Text(isPlaying ? "Active" : "")
                    .font(.look(.small)).frame(width: 76, alignment: .trailing)
                TakePeak(take: take)
            }
            .foregroundStyle(isPlaying ? Look.ink : Look.soft)
            .padding(.horizontal, 14)
            .frame(height: 44)
            .background(
                isPlaying ? Look.line : Look.ground, in: .rect(cornerRadius: Look.Radius.medium)
            )
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .help(number < 10 ? "Use this take (\(number))" : "Use this take")
        .accessibilityLabel("Take \(number)")
        .accessibilityAddTraits(isPlaying ? .isSelected : [])
    }
}

/// How loud a take came in. It shows at a glance which one is clean.
private struct TakePeak: View {
    let take: Song.Take

    var body: some View {
        let peak = take.peaks.max() ?? 0
        let isOver = peak >= MeterLevel.over
        let decibels = MeterLevel.decibels(of: peak).formatted(
            .number.precision(.fractionLength(0)))
        Text(isOver ? "Clipping" : "\(decibels) dB")
            .font(.look(.small, isStrong: isOver))
            .monospacedDigit()
            .foregroundStyle(isOver ? Look.record : Look.soft)
            .frame(width: 64, alignment: .trailing)
            .help(
                isOver
                    ? "The input clipped where the waveform is red."
                    : "Peak level")
    }
}
