import Foundation

/// Finds the speed of a beat that someone taps.
struct TapTempo: Equatable {
    /// After a longer pause, tapping starts over.
    static let pause = 2.0
    private static let range = 40.0...240.0
    /// Old taps count for nothing, so that you can still get faster or slower.
    private static let mostTaps = 8

    private var taps: [TimeInterval] = []

    var count: Int { taps.count }

    mutating func tap(at time: TimeInterval) {
        if let last = taps.last, time - last > Self.pause { taps = [] }
        taps.append(time)
        taps = taps.suffix(Self.mostTaps)
    }

    /// Whole beats per minute, from the third tap on. One uneven tap changes little,
    /// because this draws a straight line through all of them.
    var beatsPerMinute: Double? {
        guard taps.count >= 3 else { return nil }
        let middle = Double(taps.count - 1) / 2
        let average = taps.reduce(0, +) / Double(taps.count)
        var together = 0.0
        var spread = 0.0
        for (index, time) in taps.enumerated() {
            let offset = Double(index) - middle
            together += offset * (time - average)
            spread += offset * offset
        }
        let seconds = together / spread
        guard seconds > 0 else { return nil }
        return min(max((60 / seconds).rounded(), Self.range.lowerBound), Self.range.upperBound)
    }
}
