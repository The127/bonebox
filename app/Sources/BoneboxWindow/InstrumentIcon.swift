import SwiftUI

/// A small drawing of what a track is for.
struct InstrumentIcon: View {
    let instrument: Instrument
    let color: Color

    var body: some View {
        Group {
            if instrument == .voice {
                Image(systemName: "music.mic").resizable().scaledToFit().padding(3)
                    .foregroundStyle(color)
            } else {
                Canvas { context, size in
                    let scale = min(size.width / 50, size.height / 100)
                    context.translateBy(
                        x: (size.width - 50 * scale) / 2, y: (size.height - 100 * scale) / 2)
                    context.scaleBy(x: scale, y: scale)
                    context.drawLayer { draw(in: $0) }
                }
            }
        }
        .accessibilityHidden(true)
    }

    /// Everything is drawn in a box of 50 by 100.
    private func draw(in context: GraphicsContext) {
        var context = context
        let fill = GraphicsContext.Shading.color(color)
        func ellipse(_ x: Double, _ y: Double, _ width: Double, _ height: Double) {
            context.fill(
                Path(ellipseIn: CGRect(x: x, y: y, width: width, height: height)), with: fill)
        }
        func box(_ x: Double, _ y: Double, _ width: Double, _ height: Double, round: Double = 0) {
            let frame = CGRect(x: x, y: y, width: width, height: height)
            context.fill(Path(roundedRect: frame, cornerRadius: round), with: fill)
        }

        switch instrument {
        case .guitar:
            ellipse(8, 68, 34, 30)
            ellipse(12, 56, 26, 26)
            ellipse(8, 50, 11, 24)
            ellipse(31, 50, 11, 24)
            box(22, 14, 6, 46)
            box(19, 2, 12, 15, round: 3)
            for y in [3.0, 8, 13] {
                ellipse(14.5, y, 4, 4)
                ellipse(31.5, y, 4, 4)
            }
            context.blendMode = .destinationOut
            box(17, 72, 16, 3.5, round: 1)
            box(17, 80, 16, 3.5, round: 1)
        case .bass:
            ellipse(10, 74, 30, 24)
            ellipse(14, 64, 22, 22)
            ellipse(8, 53, 10, 30)
            ellipse(32, 60, 10, 20)
            box(22.5, 12, 5, 56)
            box(20.5, 0, 9, 15, round: 3)
            for y in [0.5, 4.5, 8.5, 12.5] { ellipse(15.5, y, 4.5, 3.5) }
            context.blendMode = .destinationOut
            box(18, 80, 14, 4.5, round: 1)
        case .violin:
            ellipse(8, 66, 34, 32)
            ellipse(12, 42, 26, 27)
            box(14, 56, 22, 22)
            box(22.5, 14, 5, 34)
            ellipse(20, 2, 10, 10)
            box(16, 14, 18, 2.4, round: 1)
            box(16, 19, 18, 2.4, round: 1)
            context.blendMode = .destinationOut
            ellipse(6, 57, 11, 16)
            ellipse(33, 57, 11, 16)
            box(18.5, 66, 2, 15, round: 1)
            box(29.5, 66, 2, 15, round: 1)
        case .drums:
            ellipse(1, 30, 19, 5)
            ellipse(30, 24, 19, 5)
            box(9.5, 32, 2, 50)
            box(38.5, 26, 2, 56)
            box(12, 44, 12, 13, round: 2)
            box(26, 44, 12, 13, round: 2)
            ellipse(10, 54, 30, 30)
            context.blendMode = .destinationOut
            ellipse(15, 59, 20, 20)
            context.blendMode = .normal
            ellipse(20, 64, 10, 10)
        case .keys:
            box(4, 30, 42, 44, round: 3)
            context.blendMode = .destinationOut
            for x in [13.5, 24, 34.5] { box(x, 32, 2, 40) }
            for x in [11.0, 21.5, 32] { box(x, 32, 7, 24, round: 1) }
        case .voice:
            break
        }
    }
}

extension Instrument {
    var name: String { rawValue.capitalized }
    var hasFrets: Bool { [.guitar, .bass, .violin].contains(self) }

    /// What you need for it, for someone who adds a track.
    var hint: String {
        switch self {
        case .guitar: "6 strings"
        case .bass, .violin: "4 strings"
        case .voice: "Microphone"
        case .drums: "The app plays"
        case .keys: "Piano, organ, choir"
        }
    }
}
