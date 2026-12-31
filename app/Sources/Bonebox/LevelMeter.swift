import SwiftUI

/// A bar for a level from 0 to 1. It turns red shortly before the sound clips.
struct LevelMeter: View {
    let level: MeterLevel

    var body: some View {
        GeometryReader { space in
            Capsule()
                .fill(.quaternary)
                .overlay(alignment: .leading) {
                    Rectangle()
                        .fill(level.isHot ? AnyShapeStyle(.red) : AnyShapeStyle(.green))
                        .frame(width: space.size.width * level.position)
                }
                .clipShape(.capsule)
        }
        .frame(minWidth: 160, maxHeight: 8)
        .accessibilityElement()
        .accessibilityValue(
            Text(level.position, format: .percent.precision(.fractionLength(0))))
    }
}

/// Where a meter stands. It rises at once and falls slowly, so that you can read
/// it while you play.
struct MeterLevel: Equatable {
    private(set) var position = 0.0

    private static let floorDecibels = -60.0
    private static let hotDecibels = -6.0
    private static let fallPerUpdate = 0.03

    var isHot: Bool { position > 1 - Self.hotDecibels / Self.floorDecibels }

    mutating func update(peak: Float) {
        let decibels = 20 * log10(max(Double(peak), 1e-9))
        let target = min(max(1 - decibels / Self.floorDecibels, 0), 1)
        position = max(target, position - Self.fallPerUpdate)
    }
}
