import AppKit
import SwiftUI

/// A knob on a drawn device, from 0 to 10. Drag it up or down, or scroll over it.
package struct Dial: View {
    package static let size = 34.0

    private let name: String
    private let value: Float
    private let isOnPlate: Bool
    private let change: (Float) -> Void

    @StateObject private var hand = Hand()

    package init(
        _ name: String, value: Float, isOnPlate: Bool = false, change: @escaping (Float) -> Void
    ) {
        (self.name, self.value, self.isOnPlate, self.change) = (name, value, isOnPlate, change)
    }

    package var body: some View {
        VStack(spacing: 1) {
            Canvas { context, size in Self.draw(value, isOnPlate: isOnPlate, in: context, size) }
                .frame(width: Self.size + 8, height: Self.size + 6)
            Text(hand.isTurning ? value.formatted(.number.precision(.fractionLength(1))) : name)
                .font(.look(.engraving, isStrong: true))
                .monospacedDigit()
                .foregroundStyle(isOnPlate ? Look.onBright : Look.ink)
                .lineLimit(1)
                .fixedSize()
        }
        .frame(width: 48)
        .overlay { TurnArea(value: value, hand: hand, change: change) }
        .help("\(name). Drag up or down.")
        .accessibilityElement()
        .accessibilityLabel(name)
        .accessibilityValue(value.formatted(.number.precision(.fractionLength(1))))
        .accessibilityAdjustableAction { direction in
            change(min(max(value + (direction == .increment ? 0.5 : -0.5), 0), 10))
        }
    }

    /// The pointer goes from seven to five o'clock.
    private static func angle(_ value: Double) -> Double { (135 + value * 27) * .pi / 180 }

    private static func draw(
        _ value: Float, isOnPlate: Bool, in context: GraphicsContext, _ size: CGSize
    ) {
        let middle = CGPoint(x: size.width / 2, y: size.height / 2 + 1)
        func place(_ angle: Double, _ radius: Double) -> CGPoint {
            CGPoint(x: middle.x + cos(angle) * radius, y: middle.y + sin(angle) * radius)
        }
        func circle(_ radius: Double) -> Path {
            Path(
                ellipseIn: CGRect(
                    x: middle.x - radius, y: middle.y - radius, width: radius * 2,
                    height: radius * 2))
        }
        let marks = isOnPlate ? Look.onBright : Look.ink
        for mark in 0...10 {
            let angle = angle(Double(mark))
            var line = Path()
            line.move(to: place(angle, 17))
            line.addLine(to: place(angle, 19.5))
            context.stroke(line, with: .color(marks.opacity(0.7)), lineWidth: 1)
        }
        context.fill(circle(15), with: .color(Look.Gear.iron))
        for ridge in 0..<20 {
            let angle = Double(ridge) / 20 * 2 * .pi
            var line = Path()
            line.move(to: place(angle, 12))
            line.addLine(to: place(angle, 14.5))
            context.stroke(line, with: .color(Look.line), lineWidth: 1.5)
        }
        context.fill(
            circle(11),
            with: .linearGradient(
                Gradient(colors: [Look.line, Look.Gear.iron]),
                startPoint: CGPoint(x: middle.x, y: middle.y - 11),
                endPoint: CGPoint(x: middle.x, y: middle.y + 11)))
        var pointer = Path()
        pointer.move(to: place(angle(Double(value)), 4))
        pointer.addLine(to: place(angle(Double(value)), 14))
        context.stroke(
            pointer, with: .color(Look.bone), style: StrokeStyle(lineWidth: 2.5, lineCap: .round))
    }
}

/// Whether somebody turns a knob right now.
@MainActor
private final class Hand: ObservableObject {
    @Published var isTurning = false
}

/// Takes the mouse for a knob. It's made with AppKit, which also knows the scroll wheel.
private struct TurnArea: NSViewRepresentable {
    let value: Float
    let hand: Hand
    let change: (Float) -> Void

    func makeNSView(context: Context) -> TurnView { TurnView() }

    func updateNSView(_ view: TurnView, context: Context) {
        (view.value, view.hand, view.change) = (value, hand, change)
    }
}

private final class TurnView: NSView {
    private static let pointsForAll: Float = 160

    var value: Float = 0
    var hand: Hand?
    var change: (Float) -> Void = { _ in }
    /// Where the mouse went down, and the value then.
    private var start: (place: NSPoint, value: Float)?

    override var mouseDownCanMoveWindow: Bool { false }
    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }

    override func mouseDown(with event: NSEvent) {
        start = (event.locationInWindow, value)
        hand?.isTurning = true
    }

    override func mouseDragged(with event: NSEvent) {
        guard let start else { return }
        let place = event.locationInWindow
        let way = Float(place.x - start.place.x + place.y - start.place.y)
        turn(to: start.value + way / Self.pointsForAll * 10)
    }

    override func mouseUp(with event: NSEvent) {
        start = nil
        hand?.isTurning = false
    }

    override func scrollWheel(with event: NSEvent) {
        // Sideways it's for the row of effects.
        guard abs(event.scrollingDeltaY) > abs(event.scrollingDeltaX) else {
            return super.scrollWheel(with: event)
        }
        let isNatural = event.isDirectionInvertedFromDevice
        let way = Float(event.scrollingDeltaY) * (isNatural ? -1 : 1)
        turn(to: value + way / Self.pointsForAll * 10)
    }

    private func turn(to new: Float) {
        let new = min(max(new, 0), 10)
        if new != value { change(new) }
    }
}

/// The height of every drawn device, so that they stand in one row.
private let gearHeight = 180.0

/// A pedal that you could step on. The lower part switches it on and off, and you can move it
/// at its picture.
package struct Stompbox<Dials: View>: View {
    private let name: String
    private let kind: String
    private let art: GearArt
    private let isOn: Bool
    private let isChosen: Bool
    private let dragged: String
    private let switchOn: (Bool) -> Void
    private let choose: () -> Void
    private let dials: Dials

    package init(
        _ name: String, kind: String, art: GearArt, isOn: Bool, isChosen: Bool, dragged: String,
        switchOn: @escaping (Bool) -> Void, choose: @escaping () -> Void,
        @ViewBuilder dials: () -> Dials
    ) {
        (self.name, self.kind, self.art) = (name, kind, art)
        (self.isOn, self.isChosen, self.dragged) = (isOn, isChosen, dragged)
        (self.switchOn, self.choose, self.dials) = (switchOn, choose, dials())
    }

    package var body: some View {
        VStack(spacing: 0) {
            HStack(spacing: 0) { dials }
                .padding(.top, 6)
                .frame(height: 60, alignment: .top)
            VStack(spacing: 1) {
                GearPicture(art: art).frame(width: 84, height: 38)
                Text(name).font(.look(.body, isStrong: true)).foregroundStyle(Look.ink)
                Text(kind).font(.look(.caption)).foregroundStyle(Look.ink.opacity(0.8))
            }
            .frame(maxWidth: .infinity)
            .frame(height: 78)
            .contentShape(.rect)
            .onTapGesture(perform: choose)
            .draggable(dragged)
            .accessibilityElement(children: .combine)
            .accessibilityAddTraits(isChosen ? [.isButton, .isSelected] : .isButton)
            .accessibilityAction(.default, choose)
            FootSwitch(name: name, isOn: isOn, switchOn: switchOn)
        }
        .frame(width: 152, height: gearHeight)
        .background { Enamel(color: art.color) }
        .paintedForever()
        .overlay { ChosenRing(isChosen: isChosen) }
    }
}

extension View {
    /// A real pedal or piano has the same colours by day and by night, so it ignores the light
    /// theme.
    package func paintedForever() -> some View { environment(\.colorScheme, .dark) }
}

private struct FootSwitch: View {
    let name: String
    let isOn: Bool
    let switchOn: (Bool) -> Void

    var body: some View {
        Button {
            switchOn(!isOn)
        } label: {
            ZStack {
                Circle().fill(Look.Gear.iron).frame(width: 34, height: 34)
                Circle()
                    .fill(
                        LinearGradient(
                            colors: [Look.ink, Look.Gear.metal, Look.soft], startPoint: .top,
                            endPoint: .bottom)
                    )
                    .frame(width: 26, height: 26)
                Lamp(isOn: isOn).offset(x: 42)
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .help(isOn ? "Switch off" : "Switch on")
        .accessibilityLabel("\(name) is \(isOn ? "on" : "off")")
    }
}

private struct Lamp: View {
    let isOn: Bool

    var body: some View {
        ZStack {
            if isOn {
                Circle()
                    .fill(
                        RadialGradient(
                            colors: [Look.Gear.glow.opacity(0.7), .clear], center: .center,
                            startRadius: 2, endRadius: 13)
                    )
                    .frame(width: 26, height: 26)
            }
            Circle().fill(isOn ? Look.Gear.glow : Look.Gear.iron)
                .strokeBorder(Look.Gear.iron, lineWidth: 1.5)
                .frame(width: 11, height: 11)
        }
        .frame(width: 26, height: 26)
    }
}

/// A metal case with paint, light from above and four screws.
private struct Enamel: View {
    let color: Color

    var body: some View {
        ZStack {
            RoundedRectangle(cornerRadius: Look.Radius.large).fill(color)
            RoundedRectangle(cornerRadius: Look.Radius.large)
                .fill(
                    LinearGradient(
                        colors: [Look.ink.opacity(0.14), .clear, Look.Gear.iron.opacity(0.35)],
                        startPoint: .top, endPoint: .bottom))
            RoundedRectangle(cornerRadius: Look.Radius.large)
                .strokeBorder(Look.Gear.iron.opacity(0.5), lineWidth: 1.5)
        }
    }
}

private struct ChosenRing: View {
    let isChosen: Bool

    var body: some View {
        RoundedRectangle(cornerRadius: Look.Radius.large)
            .strokeBorder(isChosen ? Look.ink : .clear, lineWidth: 2)
            // Around it, because a dark ring doesn't show on a dark amp.
            .padding(-4)
            .allowsHitTesting(false)
    }
}

/// The top part of an amp: a box with a handle, a cloth in front of the tubes, and a plate with
/// the knobs. You can move it at its cloth.
package struct AmpHead<Logo: View, Dials: View>: View {
    private let isOn: Bool
    private let isChosen: Bool
    private let isHeavy: Bool
    private let dragged: String
    private let switchOn: (Bool) -> Void
    private let choose: () -> Void
    private let logo: Logo
    private let dials: Dials

    /// A heavy one has crossed bones and glowing tubes.
    package init(
        isOn: Bool, isChosen: Bool, isHeavy: Bool, dragged: String,
        switchOn: @escaping (Bool) -> Void, choose: @escaping () -> Void,
        @ViewBuilder logo: () -> Logo, @ViewBuilder dials: () -> Dials
    ) {
        (self.isOn, self.isChosen, self.isHeavy) = (isOn, isChosen, isHeavy)
        (self.dragged, self.switchOn, self.choose) = (dragged, switchOn, choose)
        (self.logo, self.dials) = (logo(), dials())
    }

    package var body: some View {
        VStack(spacing: 0) {
            Handle().frame(width: 96, height: 12)
            VStack(spacing: 8) {
                ZStack {
                    Cloth(isOn: isOn, isHeavy: isHeavy)
                        .contentShape(.rect)
                        .onTapGesture(perform: choose)
                        .draggable(dragged)
                    logo
                }
                .frame(maxHeight: .infinity)
                HStack(spacing: 4) {
                    dials
                    Spacer(minLength: 0)
                    PowerSwitch(isOn: isOn, switchOn: switchOn)
                }
                .padding(.horizontal, 10)
                .frame(height: 62)
                .background {
                    RoundedRectangle(cornerRadius: Look.Radius.small)
                        .fill(
                            LinearGradient(
                                colors: [Look.bone, Look.Gear.brass], startPoint: .top,
                                endPoint: .bottom))
                }
            }
            .padding(10)
            .background { Enamel(color: isHeavy ? Look.Gear.iron : Look.Gear.leather) }
            .paintedForever()
            .overlay { ChosenRing(isChosen: isChosen) }
        }
        .frame(width: isHeavy ? 372 : 236, height: gearHeight)
    }
}

private struct Handle: View {
    var body: some View {
        Canvas { context, size in
            var strap = Path()
            strap.move(to: CGPoint(x: 8, y: size.height))
            strap.addCurve(
                to: CGPoint(x: size.width - 8, y: size.height),
                control1: CGPoint(x: 14, y: -1), control2: CGPoint(x: size.width - 14, y: -1))
            context.stroke(
                strap, with: .color(Look.Gear.leather),
                style: StrokeStyle(lineWidth: 6, lineCap: .round))
            for x in [2.0, size.width - 14] {
                context.fill(
                    Path(
                        roundedRect: CGRect(x: x, y: size.height - 5, width: 12, height: 5),
                        cornerRadius: 1.5), with: .color(Look.Gear.metal))
            }
        }
        .accessibilityHidden(true)
    }
}

/// The woven cloth at the front. The tubes behind it glow while the amp is on.
private struct Cloth: View {
    let isOn: Bool
    let isHeavy: Bool

    var body: some View {
        Canvas { context, size in
            let frame = CGRect(origin: .zero, size: size)
            context.clip(to: Path(roundedRect: frame, cornerRadius: Look.Radius.small))
            context.fill(Path(frame), with: .color(Look.Gear.cloth))
            if isHeavy && isOn {
                for tube in 0..<4 {
                    let x = size.width * (Double(tube) + 0.5) / 4
                    let glow = CGRect(x: x - 42, y: size.height - 62, width: 84, height: 84)
                    context.fill(
                        Path(ellipseIn: glow),
                        with: .radialGradient(
                            Gradient(colors: [Look.Gear.glow.opacity(0.6), .clear]),
                            center: CGPoint(x: glow.midX, y: glow.midY), startRadius: 0,
                            endRadius: 42))
                }
            }
            var threads = Path()
            for x in stride(from: -size.height, to: size.width, by: 5) {
                threads.move(to: CGPoint(x: x, y: size.height))
                threads.addLine(to: CGPoint(x: x + size.height, y: 0))
                threads.move(to: CGPoint(x: x, y: 0))
                threads.addLine(to: CGPoint(x: x + size.height, y: size.height))
            }
            context.stroke(threads, with: .color(Look.Gear.iron.opacity(0.55)), lineWidth: 1.4)
            context.stroke(
                Path(roundedRect: frame.insetBy(dx: 1, dy: 1), cornerRadius: Look.Radius.small),
                with: .color(Look.Gear.brass), lineWidth: 2)
        }
        .accessibilityHidden(true)
    }
}

private struct PowerSwitch: View {
    let isOn: Bool
    let switchOn: (Bool) -> Void

    var body: some View {
        Button {
            switchOn(!isOn)
        } label: {
            VStack(spacing: 0) {
                Lamp(isOn: isOn)
                ZStack(alignment: isOn ? .top : .bottom) {
                    RoundedRectangle(cornerRadius: Look.Radius.small).fill(Look.Gear.iron)
                    RoundedRectangle(cornerRadius: Look.Radius.small).fill(Look.Gear.metal)
                        .frame(height: 13).padding(2)
                }
                .frame(width: 18, height: 26)
            }
            .frame(width: 44)
            .frame(maxHeight: .infinity)
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .help(isOn ? "Switch off" : "Switch on")
        .accessibilityLabel("The amp is \(isOn ? "on" : "off")")
    }
}

/// The picture on a pedal, and the paint that goes with it.
package enum GearArt: CaseIterable {
    case tombstone, spine, elbow, skull, wishbone, echoes, crypt

    var color: Color {
        switch self {
        case .tombstone: Look.Gear.slate
        case .spine: Look.Gear.petrol
        case .elbow: Look.Gear.mustard
        case .skull: Look.Gear.blood
        case .wishbone: Look.Gear.midnight
        case .echoes: Look.Gear.plum
        case .crypt: Look.Gear.moss
        }
    }
}

/// Crossed bones, for the front of a heavy amp.
package struct CrossedBones: View {
    package init() {}

    package var body: some View {
        Canvas { context, size in
            let (width, height) = (size.width, size.height)
            context.bone(from: CGPoint(x: 6, y: 6), to: CGPoint(x: width - 6, y: height - 6), 5)
            context.bone(from: CGPoint(x: width - 6, y: 6), to: CGPoint(x: 6, y: height - 6), 5)
        }
        .accessibilityHidden(true)
    }
}

/// Everything is drawn in a box of 84 by 38.
private struct GearPicture: View {
    let art: GearArt

    var body: some View {
        Canvas { context, _ in context.drawLayer { draw(in: $0) } }.accessibilityHidden(true)
    }

    private func draw(in context: GraphicsContext) {
        var context = context
        let bone = GraphicsContext.Shading.color(Look.bone)
        func box(_ x: Double, _ y: Double, _ width: Double, _ height: Double, round: Double) {
            context.fill(
                Path(
                    roundedRect: CGRect(x: x, y: y, width: width, height: height),
                    cornerRadius: round), with: bone)
        }
        func skull(x: Double, y: Double, scale: Double) {
            context.drawLayer { layer in
                layer.translateBy(x: x, y: y)
                layer.scaleBy(x: scale, y: scale)
                func fill(_ path: Path) { layer.fill(path, with: bone) }
                func oval(_ x: Double, _ y: Double, _ width: Double, _ height: Double) -> Path {
                    Path(ellipseIn: CGRect(x: x, y: y, width: width, height: height))
                }
                fill(oval(0, 0, 34, 27))
                fill(Path(roundedRect: CGRect(x: 8, y: 20, width: 18, height: 15), cornerRadius: 3))
                layer.blendMode = .destinationOut
                fill(oval(5, 11, 9.5, 10))
                fill(oval(19.5, 11, 9.5, 10))
                var nose = Path()
                nose.addLines([
                    CGPoint(x: 17, y: 20), CGPoint(x: 14.5, y: 25), CGPoint(x: 19.5, y: 25),
                ])
                nose.closeSubpath()
                fill(nose)
                for tooth in [12.5, 16.4, 20.3] {
                    fill(Path(CGRect(x: tooth, y: 29, width: 1.4, height: 7)))
                }
            }
        }

        switch art {
        case .tombstone:
            var stone = Path()
            stone.move(to: CGPoint(x: 28, y: 34))
            stone.addLine(to: CGPoint(x: 28, y: 15))
            stone.addArc(
                center: CGPoint(x: 42, y: 15), radius: 14, startAngle: .degrees(180),
                endAngle: .degrees(0), clockwise: false)
            stone.addLine(to: CGPoint(x: 56, y: 34))
            stone.closeSubpath()
            context.fill(stone, with: bone)
            box(16, 34, 52, 3, round: 1.5)
            context.blendMode = .destinationOut
            context.draw(
                Text("RIP").font(.look(.caption, isStrong: true)), at: CGPoint(x: 42, y: 18))
        case .spine:
            for index in 0..<7 {
                let x = 8 + Double(index) * 10
                box(x, 14, 8, 11, round: 2.5)
                box(x + 2.5, 4, 3, 12, round: 1.5)
                box(x + 2.5, 24, 3, 8, round: 1.5)
            }
        case .elbow:
            context.bone(from: CGPoint(x: 14, y: 8), to: CGPoint(x: 40, y: 30), 5)
            context.bone(from: CGPoint(x: 45, y: 30), to: CGPoint(x: 72, y: 12), 5)
            for angle in [-1.25, -0.85, -0.45] {
                var spark = Path()
                spark.move(to: CGPoint(x: 42 + cos(angle * 2) * 11, y: 23 + sin(angle * 2) * 11))
                spark.addLine(to: CGPoint(x: 42 + cos(angle * 2) * 18, y: 23 + sin(angle * 2) * 18))
                context.stroke(
                    spark, with: .color(Look.ink), style: StrokeStyle(lineWidth: 2, lineCap: .round)
                )
            }
        case .skull:
            skull(x: 24, y: 1, scale: 1.05)
        case .wishbone:
            var fork = Path()
            fork.move(to: CGPoint(x: 22, y: 34))
            fork.addCurve(
                to: CGPoint(x: 42, y: 7), control1: CGPoint(x: 26, y: 20),
                control2: CGPoint(x: 36, y: 12))
            fork.addCurve(
                to: CGPoint(x: 62, y: 34), control1: CGPoint(x: 48, y: 12),
                control2: CGPoint(x: 58, y: 20))
            context.stroke(
                fork, with: bone,
                style: StrokeStyle(lineWidth: 5, lineCap: .round, lineJoin: .round))
            box(37.5, 1, 9, 12, round: 4)
        case .echoes:
            for (index, strength) in [1, 0.6, 0.35, 0.18].enumerated() {
                context.opacity = strength
                let x = 14 + Double(index) * 18
                context.bone(from: CGPoint(x: x, y: 32), to: CGPoint(x: x + 9, y: 6), 5)
            }
        case .crypt:
            for (index, strength) in [0.35, 0.65, 1].enumerated() {
                let inset = Double(index) * 7
                var arch = Path()
                arch.move(to: CGPoint(x: 16 + inset, y: 36))
                arch.addLine(to: CGPoint(x: 16 + inset, y: 26))
                arch.addArc(
                    center: CGPoint(x: 42, y: 26), radius: 26 - inset, startAngle: .degrees(180),
                    endAngle: .degrees(0), clockwise: false)
                arch.addLine(to: CGPoint(x: 68 - inset, y: 36))
                context.opacity = strength
                context.stroke(arch, with: bone, lineWidth: 3)
            }
            context.opacity = 1
            skull(x: 34.5, y: 22, scale: 0.44)
        }
    }
}

extension GraphicsContext {
    /// A shaft with two round ends on each side.
    fileprivate func bone(from start: CGPoint, to end: CGPoint, _ thickness: Double) {
        let bone = GraphicsContext.Shading.color(Look.bone)
        var shaft = Path()
        shaft.move(to: start)
        shaft.addLine(to: end)
        stroke(shaft, with: bone, lineWidth: thickness)
        let along = atan2(end.y - start.y, end.x - start.x)
        let radius = thickness * 0.72
        for point in [start, end] {
            for side in [-1.0, 1] {
                let x = point.x + cos(along + .pi / 2) * side * radius * 0.85
                let y = point.y + sin(along + .pi / 2) * side * radius * 0.85
                fill(
                    Path(
                        ellipseIn: CGRect(
                            x: x - radius, y: y - radius, width: radius * 2, height: radius * 2)),
                    with: bone)
            }
        }
    }
}
