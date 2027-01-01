import BoneboxLook
import SwiftUI

/// What is always there: where you are, the buttons that move the song, and your
/// input. While you record, only what you need for that is left.
struct Header: View {
    @Bindable var model: AppModel

    var body: some View {
        HStack(spacing: 20) {
            Group {
                if model.isRecording {
                    RecordingLabel(model: model)
                } else {
                    HStack(spacing: 16) {
                        Segments(
                            [(.arrange, "Arrange"), (.perform, "Perform")], used: model.room
                        ) { model.room = $0 }
                        .help("Switch view (N)")
                        SongMenu(model: model)
                    }
                }
            }
            .frame(minWidth: 220, maxWidth: .infinity, alignment: .leading)

            HStack(spacing: 12) {
                if !model.isRecording {
                    metronome
                    loop
                    play
                }
                record
                Position(model: model)
            }

            HStack(spacing: 14) {
                if model.status?.capturableSeconds != nil, !model.tunerIsOn, !model.isRecording {
                    capture
                }
                // The letter keys are always equally loud.
                if model.pianoTrack == nil {
                    InputLevel(model: model).frame(width: model.isRecording ? 240 : 116)
                }
                if model.track?.canTune ?? false, !model.isRecording { tune }
            }
            .frame(minWidth: 300, maxWidth: .infinity, alignment: .trailing)
        }
        .padding(.leading, 88)
        .padding(.trailing, 20)
        .frame(height: 72)
        .background(Look.panel)
        .overlay(alignment: .bottom) {
            (model.isRecording ? Look.record : Look.line).frame(height: 1)
        }
    }

    private var record: some View {
        Button {
            model.recordOrStop()
        } label: {
            Image(systemName: model.isRecording ? "stop.fill" : "circle.fill")
        }
        .buttonStyle(RoundButton(.record))
        .help(model.isRecording ? "Stop (R or Space)" : "Record (R)")
        .accessibilityLabel(model.isRecording ? "Stop recording" : "Record")
    }

    private var play: some View {
        Button {
            model.playOrStop()
        } label: {
            Image(systemName: model.activity == .playing ? "stop.fill" : "play.fill")
        }
        .buttonStyle(RoundButton())
        .help(model.activity == .playing ? "Stop (Space)" : "Play (Space)")
        .accessibilityLabel(model.activity == .playing ? "Stop" : "Play")
    }

    private var metronome: some View {
        let isOn = model.status?.metronome ?? true
        return Button {
            model.send(.setMetronome(!isOn))
        } label: {
            Image(systemName: "metronome.fill")
        }
        .buttonStyle(RoundButton(isOn ? .on : .normal, size: 44))
        .help("Metronome (C). The count-in always clicks.")
        .accessibilityLabel("Metronome")
        .accessibilityAddTraits(isOn ? .isSelected : [])
    }

    private var loop: some View {
        let isOn = model.status?.loopBars != nil
        return Button {
            model.toggleLoop()
        } label: {
            Image(systemName: "repeat")
        }
        .buttonStyle(
            RoundButton(isOn ? .on : .normal, size: 44)
        )
        .contextMenu {
            ForEach([1, 2, 4, 8, 16], id: \.self) { bars in
                Button(bars == 1 ? "Loop 1 bar" : "Loop \(bars) bars") {
                    model.send(.setLoop(bars: bars))
                }
            }
        }
        .help("Loop this section (L). Right-click to loop a number of bars.")
        .accessibilityLabel("Loop")
        .accessibilityAddTraits(isOn ? .isSelected : [])
    }

    private var capture: some View {
        Button {
            model.capture()
        } label: {
            HStack(spacing: 6) {
                Text("Capture")
                Text(
                    Duration.seconds(model.status?.capturableSeconds ?? 0),
                    format: .time(pattern: .minuteSecond)
                )
                .monospacedDigit()
            }
            .fixedSize()
        }
        .buttonStyle(BigButton(.filled))
        .fixedSize()
        .help("Turns what you just played into a take, without having recorded (K)")
    }

    private var tune: some View {
        Button {
            model.send(.setTuner(!model.tunerIsOn))
        } label: {
            if model.tunerIsOn { Text("Done") } else { Image(systemName: "tuningfork") }
        }
        .buttonStyle(
            BigButton(model.tunerIsOn ? .filled : .normal)
        )
        .fixedSize()
        .help(model.tunerIsOn ? "Close the tuner (T)" : "Tuner (T)")
        .accessibilityLabel(model.tunerIsOn ? "Close the tuner" : "Tuner")
    }
}

private struct RecordingLabel: View {
    let model: AppModel

    var body: some View {
        Text(text)
            .font(.look(.title))
            .lineLimit(1)
            .foregroundStyle(model.activity == .countingIn ? Look.soft : Look.record)
    }

    private var text: String {
        let track = model.recordTrack?.name ?? ""
        if model.activity == .countingIn { return "Count-in, \(track)" }
        return model.status?.loopBars == nil
            ? "Recording \(track)" : "Recording \(track), take \(model.pass)"
    }
}

/// Where the song is and how fast. A click changes the speed.
private struct Position: View {
    @Bindable var model: AppModel

    var body: some View {
        let place = SongPlace(beat: model.beat)
        Button {
            model.openTempo()
        } label: {
            VStack(alignment: .leading, spacing: 0) {
                HStack(spacing: 0) {
                    Text(model.activity == .countingIn ? "–" : "\(place.bar)")
                    Text(".\(place.beatInBar)").fontWeight(.medium).foregroundStyle(Look.soft)
                }
                .font(.look(.readout))
                .monospacedDigit()
                Text(tempo).font(.look(.small)).monospacedDigit().foregroundStyle(Look.soft)
            }
            .frame(width: 104, alignment: .leading)
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
        // Not `disabled`, because that would dim the number when you need it most.
        .allowsHitTesting(!model.isRecording)
        .help("Tempo. Press B to tap it.")
        .accessibilityLabel("Bar \(place.bar), \(tempo). Change the tempo")
        .popover(isPresented: $model.showsTempo) { TempoPopover(model: model) }
    }

    /// While you tap, it shows what you tapped so far.
    private var tempo: String {
        if model.taps.count > 0 {
            return model.taps.beatsPerMinute.map { "\(Int($0)) BPM" } ?? "Keep tapping"
        }
        let tempo = model.status?.tempo ?? 120
        return "\(tempo.formatted(.number.precision(.fractionLength(0...1)))) BPM"
    }
}

/// A beat as musicians count it.
struct SongPlace {
    /// From 1 on.
    let bar: Int
    /// From 1 to 4, also before the start of the song.
    let beatInBar: Int

    init(beat: Double) {
        let bar = (beat / 4).rounded(.down)
        self.bar = Int(bar) + 1
        beatInBar = Int(beat.rounded(.down) - bar * 4) + 1
    }
}

/// How loud you come in, with a word for it. A click starts over.
private struct InputLevel: View {
    let model: AppModel

    var body: some View {
        let verdict = verdict
        Button {
            model.resetMeters()
        } label: {
            VStack(spacing: 5) {
                HStack(spacing: 4) {
                    Text(name).foregroundStyle(Look.soft)
                    Spacer(minLength: 0)
                    Text(verdict.word).foregroundStyle(verdict.color)
                }
                .font(.look(.caption, isStrong: true))
                .lineLimit(1)
                LevelMeter(level: model.inputMeter)
            }
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .help(
            model.lacksInterface
                ? "Plug in an audio interface to record."
                : "Input level. Click to reset the peak."
        )
        .accessibilityLabel(
            model.lacksInterface ? name : "Input level: \(verdict.word)")
    }

    private var name: String {
        model.lacksInterface ? "No interface" : model.liveTrack?.input.name ?? "Input"
    }

    private var verdict: (word: String, color: Color) {
        let level = model.inputMeter
        if level.wasOver { return ("Clipping", Look.record) }
        if level.highest > MeterLevel.hot { return ("Hot", Look.warning) }
        if level.highest >= MeterLevel.aim.lowerBound { return ("Good", Look.good) }
        return (level.highest > -50 ? "Low" : "", Look.soft)
    }
}

extension Socket {
    var name: String { "Input \(index + 1)" }
}
