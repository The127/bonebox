import SwiftUI

/// The whole window. It shows only what you need for what you're doing: the big
/// stage while you record, the tuner while you tune, and otherwise the song.
struct SongWindow: View {
    @Bindable var model: AppModel

    var body: some View {
        VStack(spacing: 0) {
            Header(model: model)
            notice
            if let export = model.status?.export, !model.isRecording {
                ExportNotice(model: model, export: export)
            }
            if let tuner = model.status?.tuner {
                TunerView(model: model, tuner: tuner)
            } else if model.isRecording {
                StageView(model: model)
            } else if model.showsNotes, let track = model.track, let part = model.notes(of: track) {
                NotesHeader(model: model, track: track)
                PlayAlongView(model: model, track: track, part: part)
            } else {
                Timeline(model: model)
                panel
            }
        }
        .foregroundStyle(Look.ink)
        .background(Look.ground)
        .ignoresSafeArea()
        .frame(minWidth: 960, minHeight: 620)
        .preferredColorScheme(.dark)
        .dropDestination(for: URL.self) { files, _ in
            guard let file = files.first(where: Midi.isMidi), !model.isRecording else {
                return false
            }
            model.importSong(file)
            return true
        }
    }

    /// One click deep and never deeper: either the takes of what you clicked, or
    /// the sound.
    @ViewBuilder private var panel: some View {
        Group {
            if let track = model.track, track.instrument == .drums,
                let drums = model.song.tracks.first(where: { $0.id == track.id })?.drums
            {
                DrumsPanel(model: model, track: track, drums: drums)
            } else if let clip = model.clip {
                TakesPanel(model: model, clip: clip)
            } else if let track = model.track {
                if track.instrument == .keys {
                    KeysPanel(model: model, track: track)
                } else {
                    SoundPanel(model: model, track: track)
                }
            }
        }
        .padding(.horizontal, 20)
        .padding(.vertical, 16)
        // Always the same height, so that the song doesn't jump when you click.
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .frame(height: 270)
        .background(Look.panel)
        .overlay(alignment: .top) { Look.line.frame(height: 1) }
    }

    @ViewBuilder private var notice: some View {
        if let problem = model.problem ?? model.status?.problem {
            Notice(text: problem) {
                if model.status?.connected == nil {
                    Button("Connect") { Task { await model.connect() } }
                        .buttonStyle(BigButton(fill: Look.bone, text: .black))
                }
            }
        } else if let input = model.betterInput, !model.isRecording {
            Notice(
                text:
                    "The sound comes from input \(input.index + 1), but this track listens to input \(input.other.index + 1)."
            ) {
                Button("Use input \(input.index + 1)") {
                    if let track = model.liveTrack { model.send(.setInput(track: track.id, input)) }
                }
                .buttonStyle(BigButton(fill: Look.bone, text: .black))
            }
        }
    }
}

private struct Notice<Action: View>: View {
    let text: String
    @ViewBuilder let action: Action

    var body: some View {
        HStack(spacing: 14) {
            Image(systemName: "exclamationmark.triangle.fill").foregroundStyle(Look.warning)
            Text(text).font(.system(size: 14))
            Spacer()
            action
        }
        .padding(.horizontal, 20)
        .padding(.vertical, 10)
        .background(Look.raised)
    }
}

/// Says whose notes these are, and lets you choose who plays them.
private struct NotesHeader: View {
    let model: AppModel
    let track: Status.Track

    private var isHighlighted: Bool { model.status?.highlightedTrack == track.id }

    var body: some View {
        HStack(spacing: 14) {
            InstrumentIcon(instrument: track.instrument, color: Look.color(of: track.instrument))
                .frame(width: 24, height: 44)
            Text(track.name).font(.system(size: 18, weight: .semibold))
            if let tuning = model.notes(of: track)?.betterTuning {
                Text("Goes lower than your tuning.").foregroundStyle(Look.soft)
                Button("Use \(tuning.name)") {
                    model.send(.setTuning(track: track.id, tuning))
                    model.send(.setTuner(true))
                }
                .buttonStyle(BigButton(fill: Look.bone, text: .black, height: 36))
                .help("Changes the tab and opens the tuner")
            }
            Spacer()
            highlight
            SheetSwitch(model: model, instrument: track.instrument)
            PlaysNotesToggle(model: model, track: track)
            Button {
                model.toggleNotes()
            } label: {
                HStack(spacing: 8) {
                    Text("Back to the song")
                    KeyHint(key: "N")
                }
            }
            .buttonStyle(BigButton())
        }
        .padding(.horizontal, 20)
        .padding(.vertical, 10)
    }

    private var highlight: some View {
        Button {
            model.toggleHighlight(track.id)
        } label: {
            HStack(spacing: 8) {
                Image(systemName: "flashlight.on.fill")
                Text("Highlight")
                KeyHint(key: "H")
            }
        }
        .buttonStyle(
            BigButton(
                fill: isHighlighted ? Look.bone : Look.raised,
                text: isHighlighted ? .black : Look.ink, height: 36)
        )
        .help("Makes this track stand out. The others stay audible but step back.")
        .accessibilityAddTraits(isHighlighted ? .isSelected : [])
    }
}

/// Switches between sheet music and the view that belongs to the instrument.
struct SheetSwitch: View {
    let model: AppModel
    let instrument: Instrument

    private var isSheet: Bool { model.readsSheet.contains(instrument) }

    var body: some View {
        HStack(spacing: 4) {
            choice(instrument.hasFrets ? "Tab" : "Names", isUsed: !isSheet)
            choice("Sheet", isUsed: isSheet)
        }
    }

    private func choice(_ name: String, isUsed: Bool) -> some View {
        Button(name) {
            if !isUsed { model.toggleSheet(for: instrument) }
        }
        .buttonStyle(
            BigButton(
                fill: isUsed ? Look.ink : Look.raised, text: isUsed ? .black : Look.ink, height: 36)
        )
        .accessibilityAddTraits(isUsed ? .isSelected : [])
    }
}
