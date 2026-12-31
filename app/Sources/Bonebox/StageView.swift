import SwiftUI

/// What you see while you record. It's big enough to read from where you stand
/// with your instrument, and there is nothing to do except stop.
struct StageView: View {
    let model: AppModel

    private var beat: Double { model.status?.beat ?? 0 }
    private var isCountingIn: Bool { model.activity == .countingIn }

    /// 1 to 4, also before the start of the song.
    private var beatInBar: Int { Int(beat.rounded(.down)) - bar * 4 + 1 }
    private var bar: Int { Int((beat / 4).rounded(.down)) }

    var body: some View {
        if let track = model.liveTrack, let part = model.notes(of: track) {
            VStack(spacing: 0) {
                overview
                PlayAlongView(model: model, track: track, part: part)
            }
        } else {
            big
        }
    }

    /// One line, so that the notes get all the room.
    private var overview: some View {
        HStack(spacing: 24) {
            Text(isCountingIn ? "\(beatInBar)" : "\(bar + 1)")
                .font(.system(size: 54, weight: .heavy, design: .rounded))
                .monospacedDigit()
                .frame(minWidth: 80)
            beats
            Text(isCountingIn ? "Get ready" : "Recording")
                .font(.system(size: 20, weight: .semibold))
                .foregroundStyle(isCountingIn ? Look.soft : Look.record)
            Spacer()
            LevelMeter(level: model.inputMeter, hasScale: true).frame(width: 320)
        }
        .padding(.horizontal, 28)
        .padding(.vertical, 12)
    }

    private var beats: some View {
        HStack(spacing: 16) {
            ForEach(1..<5) { number in
                Circle()
                    .fill(number == beatInBar ? Look.ink : Look.raised)
                    .frame(width: 26, height: 26)
            }
        }
        .accessibilityHidden(true)
    }

    private var big: some View {
        VStack(spacing: 24) {
            Spacer()
            Text(isCountingIn ? "Get ready, \(model.liveTrack?.name ?? "")" : headline)
                .font(.system(size: 28, weight: .semibold))
                .foregroundStyle(isCountingIn ? Look.soft : Look.record)
            Text(isCountingIn ? "\(beatInBar)" : "\(bar + 1)")
                .font(.system(size: 190, weight: .heavy, design: .rounded))
                .monospacedDigit()
                .frame(height: 180)
            beats
            HStack(alignment: .top, spacing: 16) {
                LevelMeter(level: model.inputMeter, hasScale: true)
                PeakReadout(level: model.inputMeter) { model.resetMeters() }
                    .frame(width: 90, alignment: .leading)
            }
            .frame(width: 560)
            Waveform(peaks: model.livePeaks, color: Look.color(of: model.liveTrack?.instrument))
                .frame(height: 60)
                .padding(.horizontal, 60)
            Spacer()
            HStack(spacing: 8) {
                Text("Press")
                KeyHint(key: "Space")
                Text("to stop")
            }
            .font(.system(size: 16))
            .foregroundStyle(Look.soft)
            .padding(.bottom, 24)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }

    private var headline: String {
        "Recording \(model.liveTrack?.name ?? "")"
            + (model.status?.loopBars == nil ? ", bar" : ", take \(model.pass), bar")
    }
}
