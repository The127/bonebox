import BoneboxLook
import SwiftUI

/// Draws the loudness of a recording over time. The places where the interface
/// was overloaded are red.
struct Waveform: View {
    let peaks: [Float]
    let color: Color

    var body: some View {
        GeometryReader { space in
            TiledCanvas(width: space.size.width) { context, size, part in
                draw(in: context, size: size, part: part)
            }
        }
        .accessibilityHidden(true)
    }

    private func draw(in context: GraphicsContext, size: CGSize, part: ClosedRange<Double>) {
        guard peaks.count > 1 else { return }
        let step = size.width / Double(peaks.count)
        // More than one peak for each point can't be seen and is slow to draw.
        let group = max(1, Int(1 / step))
        var path = Path()
        var overloaded = Path()
        for first in stride(from: 0, to: peaks.count, by: group) {
            let x = Double(first) * step
            guard part.contains(x) else { continue }
            let peak = peaks[first..<min(first + group, peaks.count)].max() ?? 0
            // Quiet playing should be visible too, so loudness isn't linear.
            let height = max(1, min(sqrt(Double(peak)), 1) * size.height)
            let isOver = peak >= MeterLevel.over
            let bar = CGRect(
                x: x, y: (size.height - height) / 2,
                width: max(Double(group) * step + 0.5, isOver ? 2 : 0), height: height)
            if isOver { overloaded.addRect(bar) } else { path.addRect(bar) }
        }
        context.fill(path, with: .color(color))
        context.fill(overloaded, with: .color(Look.record))
    }
}
