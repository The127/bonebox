import BoneboxLook
import SwiftUI

/// The level of an input in decibels, where 0 is the loudest that the interface
/// can take in.
struct MeterLevel: Equatable {
    /// Falls slowly, so that you can read it while you play.
    private(set) var decibels = floor
    /// The newest peak. It stays for a moment.
    private(set) var recentPeak = floor
    /// The highest peak since the last reset.
    private(set) var highest = floor
    /// Whether anything was louder than the interface can take in. The sound is
    /// damaged there for good.
    private(set) var wasOver = false

    private var peakAge = 0

    static let floor = -60.0
    /// Focusrite recommends peaks around -12 dB for 24 bit recordings.
    static let aim = -18.0 ... -8.0
    static let hot = -4.0
    /// An interface cuts everything above off, so this is as high as it gets.
    static let over: Float = 0.999

    private static let fallPerUpdate = 1.6
    private static let peakUpdates = 45

    static func decibels(of peak: Float) -> Double {
        max(20 * log10(max(Double(peak), 1e-9)), floor)
    }

    mutating func update(peak: Float) {
        let new = Self.decibels(of: peak)
        decibels = max(new, decibels - Self.fallPerUpdate)
        peakAge += 1
        if new >= recentPeak || peakAge > Self.peakUpdates {
            recentPeak = max(new, decibels)
            peakAge = 0
        }
        highest = max(highest, new)
        if peak >= Self.over { wasOver = true }
    }

    mutating func reset() {
        self = MeterLevel()
    }
}

/// The meter that a sound engineer looks at: the range to aim for, the level, the
/// newest peak as a line, and a lamp at the end that stays on after an overload.
struct LevelMeter: View {
    let level: MeterLevel
    var hasScale = false

    private static let marks = [-48.0, -36, -24, -12, -6, 0]

    var body: some View {
        VStack(spacing: 4) {
            HStack(spacing: 4) {
                Canvas { context, size in draw(in: context, size: size) }
                    .clipShape(.rect(cornerRadius: Look.Radius.small))
                RoundedRectangle(cornerRadius: Look.Radius.small)
                    .fill(level.wasOver ? Look.record : Look.line)
                    .frame(width: hasScale ? 16 : 8)
            }
            .frame(height: hasScale ? 20 : 10)
            if hasScale { scale }
        }
        .accessibilityElement()
        .accessibilityValue(
            Text("\(Int(level.decibels)) decibels\(level.wasOver ? ", was too loud" : "")"))
    }

    private func x(_ decibels: Double, _ width: Double) -> Double {
        (1 - decibels / MeterLevel.floor) * width
    }

    private func draw(in context: GraphicsContext, size: CGSize) {
        func fill(from: Double, to: Double, _ color: Color) {
            guard to > from else { return }
            let start = x(from, size.width)
            let area = CGRect(
                x: start, y: 0, width: x(to, size.width) - start, height: size.height)
            context.fill(Path(area), with: .color(color))
        }
        let aim = MeterLevel.aim
        fill(from: MeterLevel.floor, to: 0, Look.line)
        fill(from: aim.lowerBound, to: aim.upperBound, Look.good.opacity(0.3))
        let now = level.decibels
        fill(from: MeterLevel.floor, to: min(now, aim.lowerBound), Look.good.opacity(0.6))
        fill(from: aim.lowerBound, to: min(now, MeterLevel.hot), Look.good)
        fill(from: MeterLevel.hot, to: min(now, 0), Look.warning)
        if level.recentPeak > MeterLevel.floor {
            let line = CGRect(
                x: min(x(level.recentPeak, size.width), size.width - 2), y: 0, width: 2,
                height: size.height)
            context.fill(Path(line), with: .color(Look.ink))
        }
    }

    private var scale: some View {
        GeometryReader { space in
            let width = space.size.width - 20
            ForEach(Self.marks, id: \.self) { mark in
                Text("\(Int(mark))")
                    .font(.look(.caption))
                    .monospacedDigit()
                    .foregroundStyle(MeterLevel.aim.contains(mark) ? Look.good : Look.soft)
                    .position(x: x(mark, width), y: 7)
            }
        }
        .frame(height: 14)
    }
}

/// The highest peak as a number. A click starts over.
struct PeakReadout: View {
    let level: MeterLevel
    let reset: () -> Void

    var body: some View {
        Button(action: reset) {
            Text(text)
                .font(.look(.small, isStrong: true))
                .monospacedDigit()
                .foregroundStyle(level.wasOver ? Look.record : Look.soft)
                .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .help("The highest peak. Aim for about -12 dB when you play hard. Click to start over.")
    }

    private var text: String {
        if level.wasOver { return "Over 0 dB" }
        if level.highest <= MeterLevel.floor { return "Peak –" }
        return "Peak \(level.highest.formatted(.number.precision(.fractionLength(0)))) dB"
    }
}
