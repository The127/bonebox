import BoneboxLook
import SwiftUI

/// Where you play. It's big enough to read from where you stand with your
/// instrument. Recording happens here too, and then nothing else is left.
struct PerformRoom: View {
    let model: AppModel

    /// Nobody plays the drums by hand yet, so there is always another track.
    private var track: Status.Track? {
        let isPlayable = model.track.map { $0.instrument != .drums } ?? false
        return model.isRecording || !isPlayable ? model.recordTrack : model.track
    }

    private var lyrics: [Song.Line] { model.lyricsToSing(on: track) }

    private var showsLyrics: Bool {
        let isSung = model.song.lyrics(of: track?.id).contains { $0.kind == .sung }
        return isSung && (model.readsLyrics || model.notes(of: track) == nil)
    }

    var body: some View {
        VStack(spacing: 0) {
            if !model.isRecording { PerformBar(model: model, track: track) }
            Group {
                if showsLyrics {
                    LyricsReader(model: model, lyrics: model.song.lyrics(of: track?.id))
                        .opacity(model.activity == .countingIn ? 0.25 : 1)
                        .overlay {
                            if model.activity == .countingIn { BigCount(model: model) }
                        }
                } else if let track, let part = model.notes(of: track) {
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
            if !showsLyrics, !lyrics.isEmpty { LyricsStrip(model: model, lyrics: lyrics) }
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
                Button("Import MIDI…") { model.chooseNotes(for: track) }
                    .buttonStyle(BigButton())
            }
        }
    }
}

/// The bar, or the beat while it counts in, as big as possible.
private struct BigCount: View {
    let model: AppModel

    var body: some View {
        let place = SongPlace(beat: model.beatToPlay)
        VStack(spacing: 24) {
            Text("\(model.activity == .countingIn ? place.beatInBar : place.bar)")
                .font(.stage(190))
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
private struct PerformBar: View {
    @Bindable var model: AppModel
    let track: Status.Track?

    private var players: [Status.Track] {
        model.status?.tracks.filter { $0.instrument != .drums } ?? []
    }

    private func ways(of track: Status.Track) -> [(value: Reading, name: String)] {
        let notes: [(value: Reading, name: String)] = [
            (.notes, track.instrument.hasFrets ? "Tab" : "Notes"), (.score, "Score"),
        ]
        return hasLyrics(track) ? [(.lyrics, "Lyrics")] + notes : notes
    }

    private func way(of track: Status.Track) -> Reading {
        if hasLyrics(track), model.readsLyrics { return .lyrics }
        return model.readsSheet.contains(track.instrument) ? .score : .notes
    }

    private func hasLyrics(_ track: Status.Track) -> Bool {
        model.song.lyrics(of: track.id).contains { $0.kind == .sung }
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
                    .buttonStyle(BigButton(.filled))
                    .fixedSize()
                    .help(
                        "This part goes below your tuning. Changes the tab and opens the tuner.")
                }
                Segments(ways(of: track), used: way(of: track)) { model.show($0, on: track) }
                Button("Timing") { model.showsTiming = true }
                    .buttonStyle(BigButton())
                    .fixedSize()
                    .help("Moves the notes earlier or later. Now: \(model.timing)")
                    .popover(isPresented: $model.showsTiming, arrowEdge: .bottom) {
                        TimingPopover(model: model)
                    }
                OnOffButton(
                    "Focus", isOn: model.status?.focusedTrack == track.id,
                    help: "Lowers all other tracks by 12 dB (H)"
                ) { model.toggleFocus(track.id) }
                OnOffButton(
                    "MIDI playback", isOn: track.midiPlayback,
                    help: "Plays the MIDI notes of this track, except where there is a recording"
                ) { model.send(.setMidiPlayback(track: track.id, !track.midiPlayback)) }
            }
        }
        .padding(.horizontal, 20)
        .frame(height: 64)
    }
}

/// How you read what a track plays.
enum Reading: Hashable {
    case lyrics, notes, score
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

/// The section you are in, and how long until the next one.
private struct WhatsNext: View {
    let model: AppModel

    var body: some View {
        HStack {
            Text(model.section?.name ?? "")
            Spacer()
            Text(next).foregroundStyle(Look.soft).monospacedDigit()
        }
        .font(.look(.heading))
        .lineLimit(1)
        .padding(.horizontal, 24)
        .frame(height: 60)
        .background(Look.panel)
    }

    private var next: String {
        guard let here = model.section,
            let next = model.sections.first(where: { $0.bar > here.bar })
        else { return "Last section" }
        let bars = Int((Double(next.bar) - model.beatToPlay / 4).rounded(.up))
        return "\(next.name) in \(bars) \(bars == 1 ? "bar" : "bars")"
    }
}
