import SwiftUI

/// Chooses who plays the notes.
struct PlaysNotesToggle: View {
    let model: AppModel
    let track: Status.Track

    var body: some View {
        Toggle(
            "App plays the notes",
            isOn: Binding(
                get: { track.playsNotes },
                set: { model.send(.setPlaysNotes(track: track.id, $0)) })
        )
        .toggleStyle(.switch)
        .font(.system(size: 14))
        .help("Where you recorded something, you hear your recording.")
    }
}

/// What a track has to play, and what it's for.
private struct NotesRow: View {
    let model: AppModel
    let track: Status.Track

    var body: some View {
        HStack(spacing: 10) {
            if track.hasNotes {
                Button {
                    model.toggleNotes()
                } label: {
                    HStack(spacing: 8) {
                        Text(
                            track.canTune && !model.readsSheet.contains(track.instrument)
                                ? "Show tab" : "Show notes")
                        KeyHint(key: "N")
                    }
                }
                .buttonStyle(BigButton(fill: Look.bone, text: .black, height: 36))
                PlaysNotesToggle(model: model, track: track)
            }
            Spacer(minLength: 0)
            Button(track.hasNotes ? "Other notes…" : "Notes from MIDI…") {
                model.chooseNotes(for: track)
            }
            .buttonStyle(BigButton(height: 36))
        }
        .dropDestination(for: URL.self) { files, _ in
            guard let file = files.first(where: Midi.isMidi) else { return false }
            model.send(.importNotes(track: track.id, path: file.path(percentEncoded: false)))
            return true
        }
    }
}

/// The name of a track. A click changes what it's for.
private struct InstrumentMenu: View {
    let model: AppModel
    let track: Status.Track

    var body: some View {
        Menu {
            Section("This track is for") {
                ForEach(Instrument.allCases.filter { $0 != .drums }, id: \.self) { instrument in
                    Button(instrument.name) {
                        model.send(.setInstrument(track: track.id, instrument))
                    }
                }
            }
        } label: {
            HStack(spacing: 6) {
                Text(track.name).font(.system(size: 16, weight: .semibold))
                Image(systemName: "chevron.down").font(.system(size: 10, weight: .bold))
            }
            .foregroundStyle(Look.color(of: track.instrument))
            .contentShape(.rect)
        }
        .menuStyle(.button)
        .menuIndicator(.hidden)
        .buttonStyle(.plain)
        .fixedSize()
    }
}

/// An instrument that the app plays from notes.
struct KeysPanel: View {
    let model: AppModel
    let track: Status.Track

    private static let sounds: [(name: String, program: Int)] = [
        ("Piano", 0), ("Music box", 10), ("Bell", 14), ("Organ", 19), ("Harpsichord", 6),
        ("Strings", 48), ("Choir", 52), ("Brass", 61), ("Synth", 81), ("Pad", 89),
    ]

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            HStack {
                InstrumentMenu(model: model, track: track)
                Spacer()
                Button("Remove track") { model.send(.removeTrack(track.id)) }
                    .buttonStyle(BigButton())
            }
            HStack(spacing: 8) {
                ForEach(Self.sounds, id: \.program) { sound in
                    let isUsed = sound.program == track.program
                    Button(sound.name) { model.send(.setProgram(track: track.id, sound.program)) }
                        .buttonStyle(
                            BigButton(
                                fill: isUsed ? Look.bone : Look.raised,
                                text: isUsed ? .black : Look.ink, height: 40))
                }
            }
            AmpSlider(name: "Volume", value: track.volume, color: Look.color(of: .keys)) {
                model.send(.setVolume(track: track.id, $0))
            }
            .frame(maxWidth: 560)
            NotesRow(model: model, track: track).frame(maxWidth: 560)
        }
    }
}

/// The sound of the active track. You see it when no recording is selected.
struct SoundPanel: View {
    let model: AppModel
    let track: Status.Track

    private var color: Color { Look.color(of: track.instrument) }

    var body: some View {
        HStack(alignment: .top, spacing: 48) {
            VStack(alignment: .leading, spacing: 16) {
                HStack {
                    InstrumentMenu(model: model, track: track)
                    Spacer()
                    if (model.status?.tracks.count ?? 0) > 1 {
                        Button("Remove track") { model.send(.removeTrack(track.id)) }
                            .buttonStyle(BigButton())
                            .help("The recordings stay on your disk. You can undo this.")
                    }
                }
                .frame(height: 44)
                AmpSlider(name: "Gain", value: track.gain, color: color) {
                    model.send(.setGain(track: track.id, $0))
                }
                AmpSlider(name: "Volume", value: track.volume, color: color) {
                    model.send(.setVolume(track: track.id, $0))
                }
                NotesRow(model: model, track: track)
            }
            .frame(maxWidth: .infinity, alignment: .leading)

            VStack(alignment: .leading, spacing: 10) {
                HStack(spacing: 10) {
                    input(.one)
                    input(.two)
                }
                HStack {
                    Text("Level").font(.system(size: 14))
                    Spacer()
                    PeakReadout(level: model.inputMeter) { model.resetMeters() }
                }
                LevelMeter(level: model.inputMeter, hasScale: true)
                Toggle(
                    "Hear yourself",
                    isOn: Binding(
                        get: { track.hearYourself },
                        set: { model.send(.setHearYourself(track: track.id, $0)) })
                )
                .toggleStyle(.switch)
                .font(.system(size: 14))
                .frame(height: 36)
                Text(advice).font(.system(size: 13)).foregroundStyle(Look.soft)
                    .fixedSize(horizontal: false, vertical: true)
            }
            .frame(width: 360, alignment: .leading)
        }
    }

    private func input(_ socket: Socket) -> some View {
        let isUsed = track.input == socket
        return Button {
            model.send(.setInput(track: track.id, socket))
        } label: {
            HStack(spacing: 8) {
                Image(systemName: isUsed ? "checkmark.circle.fill" : "circle")
                Text("Input \(socket.index + 1)")
                LevelMeter(level: model.inputMeters[socket.index])
            }
            .frame(maxWidth: .infinity)
        }
        .buttonStyle(BigButton(text: isUsed ? Look.ink : Look.soft))
    }

    private var advice: String {
        if track.instrument == .voice {
            return track.hearYourself
                ? "Use headphones, or the microphone howls."
                : "Many studio microphones need the 48V button on the interface."
        }
        guard let connected = model.status?.connected else { return "Not connected" }
        guard let delay = connected.delay else { return connected.interface }
        return "\(connected.interface), \(Int(delay.totalMs.rounded())) ms delay"
    }
}

private struct AmpSlider: View {
    let name: String
    let value: Float
    let color: Color
    let change: (Float) -> Void

    var body: some View {
        HStack(spacing: 16) {
            Text(name).font(.system(size: 15)).frame(width: 64, alignment: .leading)
            Slider(value: Binding(get: { value }, set: change), in: 0...10) { Text(name) }
                .labelsHidden()
                .controlSize(.large)
                .tint(color)
            Text(value, format: .number.precision(.fractionLength(1)))
                .font(.system(size: 15))
                .monospacedDigit()
                .foregroundStyle(Look.soft)
                .frame(width: 36, alignment: .trailing)
        }
    }
}

/// Everything you tried at one place in the song. You see it when you click a
/// recording.
struct TakesPanel: View {
    let model: AppModel
    let clip: Song.Clip

    private var color: Color { Look.color(of: model.track?.instrument) }

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            HStack(spacing: 12) {
                Text(clip.takes.count == 1 ? "1 take" : "\(clip.takes.count) takes")
                    .font(.system(size: 16, weight: .semibold))
                    .foregroundStyle(color)
                Text(
                    clip.takes.count == 1 ? "Record here again to add one." : "Click the best one."
                )
                .font(.system(size: 13))
                .foregroundStyle(Look.soft)
                Spacer()
                Button("Remove from song") { model.removeSelectedClip() }
                    .buttonStyle(BigButton())
                    .help("The recording stays on your disk. You can undo this.")
            }
            ScrollView {
                VStack(spacing: 8) {
                    ForEach(Array(clip.takes.enumerated()).reversed(), id: \.element.id) { item in
                        row(number: item.offset + 1, take: item.element)
                    }
                }
            }
        }
    }

    private func row(number: Int, take: Song.Take) -> some View {
        let isPlaying = take.id == clip.playing
        return Button {
            model.send(.chooseTake(clip: clip.id, take: take.id))
        } label: {
            HStack(spacing: 14) {
                Image(systemName: isPlaying ? "speaker.wave.2.fill" : "speaker.slash")
                    .frame(width: 22)
                Text("Take \(number)").font(.system(size: 14, weight: .semibold))
                    .frame(width: 60, alignment: .leading)
                Waveform(peaks: take.peaks, color: isPlaying ? color : Look.soft)
                TakePeak(take: take)
                if number < 10 { KeyHint(key: "\(number)") }
            }
            .foregroundStyle(isPlaying ? Look.ink : Look.soft)
            .padding(.horizontal, 14)
            .frame(height: 46)
            .background(isPlaying ? Look.raised : Look.ground, in: .rect(cornerRadius: 10))
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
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
        Text(isOver ? "Overloaded" : "\(decibels) dB")
            .font(.system(size: 13, weight: isOver ? .semibold : .regular))
            .monospacedDigit()
            .foregroundStyle(isOver ? Look.record : Look.soft)
            .frame(width: 84, alignment: .trailing)
            .help(
                isOver
                    ? "It was louder than the interface can take in where the wave is red."
                    : "The highest peak")
    }
}
