import SwiftUI

/// Draws the loudness of a recording over time.
struct Waveform: View {
    let peaks: [Float]
    let color: Color

    var body: some View {
        Canvas { context, size in
            guard peaks.count > 1 else { return }
            let step = size.width / Double(peaks.count)
            // More than one peak for each point can't be seen and is slow to draw.
            let group = max(1, Int(1 / step))
            var path = Path()
            for first in stride(from: 0, to: peaks.count, by: group) {
                let peak = peaks[first..<min(first + group, peaks.count)].max() ?? 0
                // Quiet playing should be visible too, so loudness isn't linear.
                let height = max(1, min(sqrt(Double(peak)), 1) * size.height)
                path.addRect(
                    CGRect(
                        x: Double(first) * step, y: (size.height - height) / 2,
                        width: Double(group) * step + 0.5, height: height))
            }
            context.fill(path, with: .color(color))
        }
        .accessibilityHidden(true)
    }
}
