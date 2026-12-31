import SwiftUI

/// Where you play. It's big enough to read from where you stand with your
/// instrument. Recording happens here too, and then nothing else is left.
struct PlayRoom: View {
    let model: AppModel

    /// Nobody plays the drums by hand yet, so there is always another track.
    private var track: Status.Track? {
        let isPlayable = model.track.map { $0.instrument != .drums } ?? false
        return model.isRecording || !isPlayable ? model.recordTrack : model.track
    }

    var body: some View {
        VStack(spacing: 0) {
            if !model.isRecording { PlayBar(model: model, track: track) }
            Group {
                if let track, let part = model.notes(of: track) {
                    PlayAlongView(model: model, track: track, part: part)
                        .opacity(model.activity == .countingIn ? 0.25 : 1)
                        .overlay {
                            if model.activity == .countingIn { BigCount(model: model) }
                        }
                } else {
                    stage
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            if model.pianoTrack != nil { PianoView(model: model) }
            if !model.song.markers.isEmpty { WhatsNext(model: model) }
        }
    }

    /// For playing without notes.
    private var stage: some View {
        VStack(spacing: 28) {
            BigCount(model: model)
            if model.isRecording, model.pianoTrack == nil {
                Waveform(peaks: model.livePeaks, color: Look.color(of: track?.instrument))
                    .frame(height: 60)
                    .padding(.horizontal, 60)
            } else if !model.isRecording, let track {
                Button("Load notes to play from MIDI…") { model.chooseNotes(for: track) }
                    .buttonStyle(BigButton())
            }
        }
    }
}

/// The bar, or the beat while it counts in, as big as possible.
private struct BigCount: View {
    let model: AppModel

    var body: some View {
        let place = SongPlace(beat: model.beat)
        VStack(spacing: 24) {
            Text("\(model.activity == .countingIn ? place.beatInBar : place.bar)")
                .font(.system(size: 190, weight: .heavy, design: .rounded))
                .monospacedDigit()
                .frame(height: 170)
            HStack(spacing: 16) {
                ForEach(1..<5) { number in
                    Circle()
                        .fill(number == place.beatInBar ? Look.ink : Look.line)
                        .frame(width: 26, height: 26)
                }
            }
            .accessibilityHidden(true)
        }
    }
}

/// Chooses whose notes you see and who plays them.
private struct PlayBar: View {
    let model: AppModel
    let track: Status.Track?

    private var players: [Status.Track] {
        model.status?.tracks.filter { $0.instrument != .drums } ?? []
    }

    var body: some View {
        HStack(spacing: 8) {
            ScrollViewReader { list in
                ScrollView(.horizontal) {
                    HStack(spacing: 4) {
                        ForEach(players) { player in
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
            if let track, let part = model.notes(of: track) {
                if let tuning = part.betterTuning {
                    Button("Use \(tuning.name)") {
                        model.send(.setTuning(track: track.id, tuning))
                        model.send(.setTuner(true))
                    }
                    .buttonStyle(BigButton(fill: Look.bone, text: .black))
                    .fixedSize()
                    .help(
                        "This goes lower than your tuning. Changes the tab and opens the tuner.")
                }
                Segments(
                    options: [
                        (false, track.instrument.hasFrets ? "Tab" : "Names"), (true, "Sheet"),
                    ],
                    used: model.readsSheet.contains(track.instrument), height: 36
                ) { _ in model.toggleSheet(for: track.instrument) }
                OnOffButton(
                    name: "Highlight", isOn: model.status?.highlightedTrack == track.id,
                    help: "This track stands out, and the others step back (H)"
                ) { model.toggleHighlight(track.id) }
                OnOffButton(
                    name: "App plays it", isOn: track.playsNotes,
                    help: "The app plays these notes where you recorded nothing"
                ) { model.send(.setPlaysNotes(track: track.id, !track.playsNotes)) }
            }
        }
        .padding(.horizontal, 20)
        .frame(height: 64)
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
        .buttonStyle(BigButton(fill: isUsed ? Look.line : .clear))
        .fixedSize()
        .accessibilityAddTraits(isUsed ? .isSelected : [])
    }
}

private struct OnOffButton: View {
    let name: String
    let isOn: Bool
    let help: String
    let change: () -> Void

    var body: some View {
        Button(name, action: change)
            .buttonStyle(
                BigButton(fill: isOn ? Look.bone : Look.raised, text: isOn ? .black : Look.ink)
            )
            .fixedSize()
            .help(help)
            .accessibilityAddTraits(isOn ? .isSelected : [])
    }
}

/// The section you are in, and how long until the next one.
private struct WhatsNext: View {
    let model: AppModel

    var body: some View {
        HStack {
            Text(model.section?.name ?? "")
            Spacer()
            Text(next).foregroundStyle(Look.soft).monospacedDigit()
        }
        .font(.system(size: 20, weight: .semibold))
        .lineLimit(1)
        .padding(.horizontal, 24)
        .frame(height: 60)
        .background(Look.panel)
    }

    private var next: String {
        guard let here = model.section,
            let next = model.sections.first(where: { $0.bar > here.bar })
        else { return "Last section" }
        let bars = Int((Double(next.bar) - model.beat / 4).rounded(.up))
        return "\(next.name) in \(bars) \(bars == 1 ? "bar" : "bars")"
    }
}
