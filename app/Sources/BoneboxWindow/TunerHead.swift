import BoneboxLook
import SwiftUI

/// Where the parts of an instrument's head are, in a box of 300 by 470.
private struct HeadShape {
    static let size = CGSize(width: 300, height: 470)

    var outline: Path
    var neck: ClosedRange<Double>
    var nut: Double
    /// Where each string leaves the nut, from the lowest string to the highest.
    var slots: [Double]
    var posts: [CGPoint]
    var pegs: [CGPoint]

    static func of(_ instrument: Instrument) -> HeadShape {
        switch instrument {
        case .guitar, .voice, .drums, .keys: guitar
        case .bass: bass
        case .violin: violin
        }
    }

    private static let guitar = HeadShape(
        outline: Path { path in
            path.move(to: CGPoint(x: 95, y: 330))
            path.addQuadCurve(to: CGPoint(x: 66, y: 280), control: CGPoint(x: 70, y: 315))
            path.addLine(to: CGPoint(x: 60, y: 50))
            path.addQuadCurve(to: CGPoint(x: 150, y: 28), control: CGPoint(x: 105, y: 10))
            path.addQuadCurve(to: CGPoint(x: 240, y: 50), control: CGPoint(x: 195, y: 10))
            path.addLine(to: CGPoint(x: 234, y: 280))
            path.addQuadCurve(to: CGPoint(x: 205, y: 330), control: CGPoint(x: 230, y: 315))
            path.closeSubpath()
        },
        neck: 95...205, nut: 330,
        slots: [104, 122.4, 140.8, 159.2, 177.6, 196],
        posts: [
            CGPoint(x: 92, y: 265), CGPoint(x: 92, y: 175), CGPoint(x: 92, y: 85),
            CGPoint(x: 208, y: 85), CGPoint(x: 208, y: 175), CGPoint(x: 208, y: 265),
        ],
        pegs: [
            CGPoint(x: 26, y: 265), CGPoint(x: 26, y: 175), CGPoint(x: 26, y: 85),
            CGPoint(x: 274, y: 85), CGPoint(x: 274, y: 175), CGPoint(x: 274, y: 265),
        ])

    private static let bass = HeadShape(
        outline: Path { path in
            path.move(to: CGPoint(x: 100, y: 350))
            path.addQuadCurve(to: CGPoint(x: 88, y: 300), control: CGPoint(x: 90, y: 335))
            path.addLine(to: CGPoint(x: 100, y: 40))
            path.addQuadCurve(to: CGPoint(x: 190, y: 40), control: CGPoint(x: 150, y: -5))
            path.addQuadCurve(to: CGPoint(x: 190, y: 130), control: CGPoint(x: 225, y: 90))
            path.addQuadCurve(to: CGPoint(x: 200, y: 350), control: CGPoint(x: 160, y: 240))
            path.closeSubpath()
        },
        neck: 100...200, nut: 350,
        slots: [112, 137, 163, 188],
        posts: [
            CGPoint(x: 114, y: 285), CGPoint(x: 122, y: 215), CGPoint(x: 130, y: 145),
            CGPoint(x: 138, y: 75),
        ],
        pegs: [
            CGPoint(x: 36, y: 285), CGPoint(x: 42, y: 215), CGPoint(x: 48, y: 145),
            CGPoint(x: 54, y: 75),
        ])

    private static let violin = HeadShape(
        outline: Path { path in
            path.move(to: CGPoint(x: 116, y: 340))
            path.addLine(to: CGPoint(x: 124, y: 110))
            path.addLine(to: CGPoint(x: 176, y: 110))
            path.addLine(to: CGPoint(x: 184, y: 340))
            path.closeSubpath()
            path.addEllipse(in: CGRect(x: 108, y: 28, width: 84, height: 90))
        },
        neck: 116...184, nut: 340,
        slots: [126, 142, 158, 174],
        posts: [
            CGPoint(x: 135, y: 285), CGPoint(x: 139, y: 200), CGPoint(x: 161, y: 155),
            CGPoint(x: 165, y: 245),
        ],
        pegs: [
            CGPoint(x: 52, y: 285), CGPoint(x: 52, y: 200), CGPoint(x: 248, y: 155),
            CGPoint(x: 248, y: 245),
        ])
}

/// The head of the instrument with its pegs. The string that you play swings, and
/// the ones that are done are green. Click a peg to stay on its string.
struct TunerHead: View {
    let tuner: Status.Tuner
    let hold: (Int?) -> Void

    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    private var shape: HeadShape { .of(tuner.instrument) }
    private var color: Color { Look.color(of: tuner.instrument) }

    var body: some View {
        ZStack(alignment: .topLeading) {
            TimelineView(.animation(paused: tuner.heard == nil || reduceMotion)) { time in
                Canvas { context, _ in
                    drawWood(in: context)
                    for string in tuner.strings.indices {
                        draw(
                            string: string, at: time.date.timeIntervalSinceReferenceDate,
                            in: context)
                    }
                }
            }
            ForEach(Array(tuner.strings.enumerated()), id: \.offset) { index, string in
                peg(index, string).position(shape.pegs[index])
            }
        }
        .frame(width: HeadShape.size.width, height: HeadShape.size.height)
    }

    private func drawWood(in context: GraphicsContext) {
        let neck = CGRect(
            x: shape.neck.lowerBound, y: shape.nut,
            width: shape.neck.upperBound - shape.neck.lowerBound,
            height: HeadShape.size.height - shape.nut)
        for (post, peg) in zip(shape.posts, shape.pegs) {
            var shaft = Path()
            shaft.move(to: post)
            shaft.addLine(to: peg)
            context.stroke(shaft, with: .color(Look.soft), lineWidth: 7)
        }
        context.fill(Path(neck), with: .color(Look.raised))
        context.fill(shape.outline, with: .color(Look.raised))
        context.stroke(shape.outline, with: .color(Look.line), lineWidth: 2)
        if tuner.instrument != .violin {
            for fret in [70.0, 128] where shape.nut + fret < HeadShape.size.height {
                let line = CGRect(
                    x: neck.minX, y: shape.nut + fret, width: neck.width, height: 3)
                context.fill(Path(line), with: .color(Look.line))
            }
        }
        let nut = CGRect(x: neck.minX - 3, y: shape.nut - 4, width: neck.width + 6, height: 8)
        context.fill(
            Path(roundedRect: nut, cornerRadius: Look.Radius.small), with: .color(Look.bone))
    }

    private func draw(string: Int, at time: Double, in context: GraphicsContext) {
        let isHeard = tuner.heard?.string == string
        let stringColor =
            isHeard
            ? (tuner.isGood ? Look.good : color)
            : tuner.strings[string].inTune ? Look.good : Look.soft
        let count = Double(tuner.strings.count)
        // The lowest string is the thickest.
        let width = 1.6 + (count - Double(string)) / count * 2.8
        let slot = shape.slots[string]
        let post = shape.posts[string]

        var path = Path()
        path.move(to: post)
        path.addLine(to: CGPoint(x: slot, y: shape.nut))
        let length = HeadShape.size.height - shape.nut
        let swing = isHeard && !reduceMotion ? sin(time * 70) * 5 : 0
        for y in stride(from: 0.0, through: length, by: 6) {
            path.addLine(to: CGPoint(x: slot + swing * sin(y / length * .pi / 2), y: shape.nut + y))
        }
        if isHeard {
            context.stroke(path, with: .color(stringColor.opacity(0.35)), lineWidth: width + 8)
        }
        context.stroke(path, with: .color(stringColor), lineWidth: width)
        let knob = CGRect(x: post.x - 8, y: post.y - 8, width: 16, height: 16)
        context.fill(Path(ellipseIn: knob), with: .color(stringColor))
    }

    private func peg(_ index: Int, _ string: Status.Tuner.OpenString) -> some View {
        let isHeard = tuner.heard?.string == index
        let isHeld = tuner.held == index
        return Button {
            hold(isHeld ? nil : index)
        } label: {
            Text(string.name)
                .font(.look(.title))
                .foregroundStyle(string.inTune || isHeard ? Look.onBright : Look.ink)
                .frame(width: 50, height: 50)
                .background(
                    string.inTune ? Look.good : isHeard ? color : Look.raised, in: .circle
                )
                .overlay { Circle().strokeBorder(isHeld ? Look.ink : Look.line, lineWidth: 2) }
                .overlay(alignment: .bottomTrailing) {
                    if string.inTune {
                        Image(systemName: "checkmark.circle.fill")
                            .foregroundStyle(Look.onBright, Look.ink)
                    }
                }
                .contentShape(.circle)
        }
        .buttonStyle(.plain)
        .help(isHeld ? "Listen to all strings again" : "Stay on this string")
        .accessibilityLabel("String \(string.name)\(string.octave)")
        .accessibilityValue(string.inTune ? "in tune" : "not in tune yet")
    }
}
