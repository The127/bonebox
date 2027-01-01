import BoneboxLook
import SwiftUI

/// Draws sheet music on a strip that starts with the song.
struct SheetMusic {
    let sheet: Sheet
    let color: Color
    let pointsPerBeat: Double
    let topMargin: Double

    private typealias Symbol = Sheet.Symbol

    /// Where a staff is on the screen, and how big.
    private struct Lines {
        /// The height of the middle line.
        let middle: Double
        /// From one line to the next.
        let space: Double

        func y(_ step: Int) -> Double { middle - Double(step) * space / 2 }
    }

    /// The left edge, where the clef and the key always stay.
    private func edgeWidth(_ space: Double) -> Double {
        space * (4.2 + Double(abs(sheet.sharps)) * 1.0)
    }

    private func staves(in height: Double) -> [(Sheet.Staff, Lines)] {
        let room = (height - topMargin) / Double(sheet.staves.count)
        let space = min(room / 15, 24)
        return sheet.staves.enumerated().map { index, staff in
            (staff, Lines(middle: topMargin + room * (Double(index) + 0.5), space: space))
        }
    }

    func drawLines(in context: GraphicsContext, size: CGSize) {
        for (_, lines) in staves(in: size.height) {
            for line in -2...2 {
                let y = lines.y(line * 2)
                context.fill(
                    Path(CGRect(x: 0, y: y - 0.75, width: size.width, height: 1.5)),
                    with: .color(Look.soft.opacity(0.7)))
            }
        }
    }

    func drawEdge(in context: GraphicsContext, size: CGSize) {
        for (staff, lines) in staves(in: size.height) { drawEdge(of: staff, lines, in: context) }
    }

    /// With a beat, it only draws the notes that are played there.
    func drawNotes(
        in context: GraphicsContext, height: Double, beats: ClosedRange<Double>,
        playingAt beat: Double?
    ) {
        for (staff, lines) in staves(in: height) {
            drawSymbols(of: staff, lines, in: context, beats: beats, playingAt: beat)
        }
    }

    private func x(_ beat: Double) -> Double { beat * pointsPerBeat }

    // MARK: Clef and key

    private func drawEdge(of staff: Sheet.Staff, _ lines: Lines, in context: GraphicsContext) {
        let space = lines.space
        let edge = CGRect(
            x: 0, y: lines.y(4) - space * 3, width: edgeWidth(space), height: space * 10)
        context.fill(Path(edge), with: .color(Look.ground))
        for line in -2...2 {
            let bar = CGRect(
                x: 0, y: lines.y(line * 2) - 0.75, width: edgeWidth(space), height: 1.5)
            context.fill(Path(bar), with: .color(Look.soft.opacity(0.7)))
        }
        let isTreble = staff.clef == .treble || staff.clef == .trebleLow
        let clef = context.resolve(
            Text(isTreble ? "\u{1D11E}" : "\u{1D122}")
                .font(.custom("Apple Symbols", size: space * (isTreble ? 7.4 : 5.6)))
                .foregroundStyle(Look.ink))
        context.draw(clef, at: CGPoint(x: space * 2, y: lines.y(isTreble ? -1 : 0)))
        if staff.clef == .trebleLow || staff.clef == .bassLow {
            let eight = Text("8").font(.stage(space * 1.1))
                .foregroundStyle(Look.ink)
            context.draw(eight, at: CGPoint(x: space * 2, y: lines.y(isTreble ? -8 : -6)))
        }
        // The usual places for up to seven sharps or flats.
        let places =
            sheet.sharps > 0 ? [4, 1, 5, 2, -1, 3, 0] : [0, 3, -1, 2, -2, 1, -3]
        for (index, place) in places.prefix(abs(sheet.sharps)).enumerated() {
            draw(
                sheet.sharps > 0 ? .sharp : .flat,
                at: CGPoint(
                    x: space * (4 + Double(index)), y: lines.y(isTreble ? place : place - 2)),
                space: space, color: Look.ink, in: context)
        }
    }

    private func draw(
        _ sign: Sheet.Sign, at point: CGPoint, space: Double, color: Color,
        in context: GraphicsContext
    ) {
        let text = Text(sign.text).font(.custom("Apple Symbols", size: space * 3))
            .foregroundStyle(color)
        // A flat has its belly on the line and its neck above.
        let lift = sign == .flat ? space * 0.45 : 0
        context.draw(text, at: CGPoint(x: point.x, y: point.y - lift))
    }

    // MARK: Notes

    private func drawSymbols(
        of staff: Sheet.Staff, _ lines: Lines, in context: GraphicsContext,
        beats: ClosedRange<Double>, playingAt beat: Double?
    ) {
        // Whole beats, so that a group of short notes never loses its beam.
        let part = (beats.lowerBound - 4).rounded(.down)...beats.upperBound.rounded(.up)
        let visible = staff.symbols.filter { part.contains($0.beat.rounded(.down)) }
        var index = 0
        while index < visible.count {
            let group = beamed(from: index, in: visible)
            index += group.count
            let next = index < visible.count ? visible[index] : nil
            drawGroup(group, next: next, lines, in: context, playingAt: beat)
        }
    }

    /// Short notes within one beat are joined.
    private func beamed(from start: Int, in symbols: [Symbol]) -> [Symbol] {
        let first = symbols[start]
        guard first.value >= 8, !first.heads.isEmpty else { return [first] }
        let rest = symbols[start...].prefix {
            $0.value >= 8 && !$0.heads.isEmpty
                && $0.beat.rounded(.down) == first.beat.rounded(.down)
        }
        return Array(rest)
    }

    /// Missing if it isn't drawn at all.
    private func color(of symbol: Symbol, playingAt beat: Double?) -> Color? {
        guard let beat else { return color }
        return symbol.beat <= beat && beat < symbol.beat + symbol.beats ? Look.ink : nil
    }

    private func drawGroup(
        _ group: [Symbol], next: Symbol?, _ lines: Lines, in context: GraphicsContext,
        playingAt beat: Double?
    ) {
        let space = lines.space
        let steps = group.flatMap { $0.heads.map(\.line) }
        guard let lowest = steps.min(), let highest = steps.max() else {
            if let rest = group.first, let color = color(of: rest, playingAt: beat) {
                drawRest(rest, x: x(rest.beat), lines, color, in: context)
            }
            return
        }
        // Stems point to the middle line.
        let isUp = lowest + highest < 0
        let stemEnd = lines.y(isUp ? highest : lowest) + (isUp ? -3.4 : 3.4) * space
        let stemSide = (isUp ? 0.58 : -0.58) * space

        for (index, symbol) in group.enumerated() {
            guard let color = color(of: symbol, playingAt: beat) else { continue }
            let place = x(symbol.beat)
            drawHeads(of: symbol, x: place, lines, color, in: context)
            if symbol.value >= 2, let low = symbol.heads.first?.line,
                let high = symbol.heads.last?.line
            {
                let from = lines.y(isUp ? low : high)
                let stem = CGRect(
                    x: place + stemSide - 1, y: min(from, stemEnd), width: 2,
                    height: abs(from - stemEnd))
                context.fill(Path(stem), with: .color(color))
            }
            if group.count == 1, symbol.value >= 8 {
                drawFlags(
                    symbol.value == 16 ? 2 : 1, at: CGPoint(x: place + stemSide, y: stemEnd),
                    isUp: isUp, space: space, color, in: context)
            }
            let after = index + 1 < group.count ? group[index + 1] : next
            if symbol.tied, let after {
                drawTies(
                    of: symbol, from: place, to: x(after.beat), isUp: isUp, lines,
                    color, in: context)
            }
        }
        if group.count > 1, let color = color(of: group[group.count - 1], playingAt: beat) {
            drawBeams(
                of: group, y: stemEnd, side: stemSide, isUp: isUp, space: space, color,
                in: context)
        }
    }

    private func drawHeads(
        of symbol: Symbol, x: Double, _ lines: Lines, _ color: Color, in context: GraphicsContext
    ) {
        let space = lines.space
        for head in symbol.heads {
            let y = lines.y(head.line)
            // Short lines for notes above and below the staff.
            for line in stride(from: 6, through: max(abs(head.line), 5), by: 2)
            where line <= abs(head.line) {
                let ledger = CGRect(
                    x: x - space, y: lines.y(head.line > 0 ? line : -line) - 0.75,
                    width: space * 2, height: 1.5)
                context.fill(Path(ledger), with: .color(Look.soft))
            }
            var tilted = context
            tilted.translateBy(x: x, y: y)
            tilted.rotate(by: .degrees(symbol.value == 1 ? 0 : -20))
            let width = symbol.value == 1 ? 1.6 : 1.25
            let oval = CGRect(
                x: -space * width / 2, y: -space * 0.43, width: space * width,
                height: space * 0.86)
            if symbol.value <= 2 {
                tilted.stroke(
                    Path(ellipseIn: oval.insetBy(dx: 1.5, dy: 1.5)), with: .color(color),
                    lineWidth: 3)
            } else {
                tilted.fill(Path(ellipseIn: oval), with: .color(color))
            }
            if let sign = head.sign {
                draw(
                    sign, at: CGPoint(x: x - space * 1.4, y: y), space: space, color: color,
                    in: context)
            }
            if symbol.dotted {
                // Always in a gap and never on a line.
                let gap = lines.y(head.line.isMultiple(of: 2) ? head.line + 1 : head.line)
                let dot = CGRect(
                    x: x + space * 1.05, y: gap - space * 0.17, width: space * 0.34,
                    height: space * 0.34)
                context.fill(Path(ellipseIn: dot), with: .color(color))
            }
        }
        if let top = symbol.heads.last {
            let name = Text(top.name).font(.look(.body, isStrong: true))
                .foregroundStyle(Look.soft)
            context.draw(name, at: CGPoint(x: x, y: lines.y(-4) + space * 5.4))
        }
    }

    private func drawTies(
        of symbol: Symbol, from start: Double, to end: Double, isUp: Bool, _ lines: Lines,
        _ color: Color, in context: GraphicsContext
    ) {
        for head in symbol.heads {
            let y = lines.y(head.line) + (isUp ? 0.75 : -0.75) * lines.space
            var tie = Path()
            tie.move(to: CGPoint(x: start + lines.space * 0.4, y: y))
            tie.addQuadCurve(
                to: CGPoint(x: end - lines.space * 0.4, y: y),
                control: CGPoint(x: (start + end) / 2, y: y + (isUp ? 1.2 : -1.2) * lines.space))
            context.stroke(tie, with: .color(color), lineWidth: 2)
        }
    }

    private func drawBeams(
        of group: [Symbol], y: Double, side: Double, isUp: Bool, space: Double,
        _ color: Color, in context: GraphicsContext
    ) {
        let places = group.map { x($0.beat) + side }
        let height = space * 0.5
        func beam(from start: Double, to end: Double, row: Double) {
            let top = isUp ? y + row * space * 0.75 : y - row * space * 0.75 - height
            let area = CGRect(x: start - 1, y: top, width: end - start + 2, height: height)
            context.fill(Path(area), with: .color(color))
        }
        beam(from: places[0], to: places[places.count - 1], row: 0)
        for (index, symbol) in group.enumerated() where symbol.value == 16 {
            let hasNext = index + 1 < group.count && group[index + 1].value == 16
            let hadOne = index > 0 && group[index - 1].value == 16
            if hasNext {
                beam(from: places[index], to: places[index + 1], row: 1)
            } else if !hadOne {
                // A single one gets a short beam to the inside of the group.
                let inside = index == 0 ? space : -space
                beam(
                    from: min(places[index], places[index] + inside),
                    to: max(places[index], places[index] + inside), row: 1)
            }
        }
    }

    private func drawFlags(
        _ count: Int, at point: CGPoint, isUp: Bool, space: Double, _ color: Color,
        in context: GraphicsContext
    ) {
        let down = isUp ? 1.0 : -1.0
        for flag in 0..<count {
            let y = point.y + Double(flag) * space * 0.85 * down
            var path = Path()
            path.move(to: CGPoint(x: point.x, y: y))
            path.addCurve(
                to: CGPoint(x: point.x + space * 0.95, y: y + space * 2.3 * down),
                control1: CGPoint(x: point.x + space * 0.1, y: y + space * 0.9 * down),
                control2: CGPoint(x: point.x + space * 1.4, y: y + space * 1.1 * down))
            context.stroke(path, with: .color(color), lineWidth: 3)
        }
    }

    private func drawRest(
        _ rest: Symbol, x: Double, _ lines: Lines, _ color: Color, in context: GraphicsContext
    ) {
        let space = lines.space
        let middle = lines.middle
        switch rest.value {
        case 1, 2:
            // The whole rest hangs from a line, and the half one lies on it.
            let y = rest.value == 1 ? lines.y(2) : middle - space * 0.5
            let block = CGRect(x: x - space * 0.6, y: y, width: space * 1.2, height: space * 0.5)
            context.fill(Path(block), with: .color(color))
        case 4:
            var path = Path()
            path.move(to: CGPoint(x: x - space * 0.25, y: middle - space * 1.5))
            path.addLine(to: CGPoint(x: x + space * 0.4, y: middle - space * 0.6))
            path.addLine(to: CGPoint(x: x - space * 0.25, y: middle + space * 0.1))
            path.addLine(to: CGPoint(x: x + space * 0.4, y: middle + space * 0.85))
            path.addQuadCurve(
                to: CGPoint(x: x + space * 0.1, y: middle + space * 1.6),
                control: CGPoint(x: x - space * 0.9, y: middle + space * 0.6))
            context.stroke(
                path, with: .color(color),
                style: StrokeStyle(lineWidth: space * 0.24, lineCap: .round, lineJoin: .round))
        default:
            let count = rest.value == 16 ? 2 : 1
            var path = Path()
            path.move(to: CGPoint(x: x + space * 0.5, y: middle - space * 0.8))
            path.addLine(to: CGPoint(x: x, y: middle + space * (count == 2 ? 1.9 : 1.1)))
            for hook in 0..<count {
                let y = middle - space * 0.8 + Double(hook) * space
                let lean = Double(hook) * space * 0.18
                path.move(to: CGPoint(x: x + space * 0.5 - lean, y: y))
                path.addQuadCurve(
                    to: CGPoint(x: x - space * 0.4 - lean, y: y),
                    control: CGPoint(x: x + space * 0.1 - lean, y: y + space * 0.5))
                let dot = CGRect(
                    x: x - space * 0.65 - lean, y: y - space * 0.22, width: space * 0.44,
                    height: space * 0.44)
                context.fill(Path(ellipseIn: dot), with: .color(color))
            }
            context.stroke(path, with: .color(color), lineWidth: 2.5)
        }
        if rest.dotted {
            let dot = CGRect(
                x: x + space * 0.95, y: middle - space * 0.67, width: space * 0.34,
                height: space * 0.34)
            context.fill(Path(ellipseIn: dot), with: .color(color))
        }
    }
}

extension Sheet.Sign {
    var text: String {
        switch self {
        case .sharp: "\u{266F}"
        case .flat: "\u{266D}"
        case .natural: "\u{266E}"
        }
    }
}

extension Sheet.Symbol {
    /// How long it is, in beats.
    var beats: Double { 4 / Double(value) * (dotted ? 1.5 : 1) }
}

extension Sheet.Head {
    /// Like "F♯".
    var name: String { letter + (change > 0 ? "♯" : change < 0 ? "♭" : "") }
}
