import SwiftUI

/// The notes of a track, moving towards you while the song plays. Strings show a
/// tab, and everything else shows the names of the notes. It's big enough to read
/// with an instrument in your hands.
struct PlayAlongView: View {
    let model: AppModel
    let track: Status.Track
    let part: Notes.Track

    /// Where "now" is, from the left.
    private static let now = 0.2
    private static let pointsPerBeat = 130.0
    private static let topMargin = 34.0

    private var color: Color { Look.color(of: track.instrument) }
    private var isTab: Bool { !part.strings.isEmpty }

    var body: some View {
        TimelineView(.animation(paused: model.activity == .stopped)) { time in
            Canvas { context, size in
                let beat = model.beat(at: time.date)
                drawBars(in: context, size: size, beat: beat)
                if isTab {
                    drawTab(in: context, size: size, beat: beat)
                } else {
                    drawNames(in: context, size: size, beat: beat)
                }
                drawRest(in: context, size: size, beat: beat)
                let line = CGRect(x: size.width * Self.now, y: 0, width: 3, height: size.height)
                context.fill(Path(line), with: .color(Look.ink))
            }
        }
        .overlay(alignment: .bottomTrailing) {
            if part.notes.contains(where: { $0.octaves > 0 }) {
                Text("↑ is written an octave lower than your tuning goes")
                    .font(.system(size: 13)).foregroundStyle(Look.soft).padding(12)
            }
        }
        .accessibilityLabel("Notes of \(track.name)")
    }

    private func x(_ beat: Double, now: Double, _ size: CGSize) -> Double {
        size.width * Self.now + (beat - now) * Self.pointsPerBeat
    }

    /// The notes that are on the screen.
    private func visible(at beat: Double, _ size: CGSize) -> [Notes.Note] {
        let ahead = size.width / Self.pointsPerBeat
        return part.notes.filter { $0.beat + $0.beats > beat - ahead && $0.beat < beat + ahead }
    }

    /// Says when it goes on, if there is nothing to play for a while.
    private func drawRest(in context: GraphicsContext, size: CGSize, beat: Double) {
        let ahead = size.width * (1 - Self.now) / Self.pointsPerBeat
        let isPlaying = part.notes.contains { $0.beat <= beat && beat < $0.beat + $0.beats }
        let next = part.notes.first { $0.beat > beat }
        guard !isPlaying, next.map({ $0.beat > beat + ahead }) ?? true else { return }
        let text = next.map { "You're on again in bar \(Int($0.beat / 4) + 1)" } ?? "That's the end"
        let label = Text(text).font(.system(size: 30, weight: .semibold)).foregroundStyle(Look.soft)
        context.draw(label, at: CGPoint(x: size.width * 0.6, y: size.height / 2))
    }

    private func drawBars(in context: GraphicsContext, size: CGSize, beat: Double) {
        let first = Int((beat - size.width / Self.pointsPerBeat).rounded(.down))
        for line in max(first, 0)...(max(first, 0) + Int(2 * size.width / Self.pointsPerBeat)) {
            let isBar = line % 4 == 0
            let place = x(Double(line), now: beat, size)
            let mark = CGRect(
                x: place, y: isBar ? 0 : Self.topMargin, width: 1, height: size.height)
            context.fill(Path(mark), with: .color(isBar ? Look.soft.opacity(0.5) : Look.raised))
            if isBar {
                let number = Text("\(line / 4 + 1)").font(.system(size: 16, weight: .semibold))
                    .foregroundStyle(Look.soft)
                context.draw(number, at: CGPoint(x: place + 8, y: 14), anchor: .leading)
            }
        }
    }

    private func drawTab(in context: GraphicsContext, size: CGSize, beat: Double) {
        let count = part.strings.count
        let space = min((size.height - Self.topMargin - 30) / Double(count), 78)
        let top = Self.topMargin + (size.height - Self.topMargin - space * Double(count)) / 2
        // The highest string is at the top, like in every tab.
        func y(_ string: Int) -> Double { top + (Double(count - 1 - string) + 0.5) * space }

        for (string, name) in part.strings.enumerated() {
            let thickness = 1 + Double(count - string) / Double(count) * 2.5
            let line = CGRect(
                x: 0, y: y(string) - thickness / 2, width: size.width, height: thickness)
            context.fill(Path(line), with: .color(Look.line))
        }
        for note in visible(at: beat, size) {
            guard let string = note.string, let fret = note.fret else { continue }
            let text = track.instrument == .violin ? Self.finger(for: fret) : "\(fret)"
            draw(
                note, text: text + (note.octaves > 0 ? "↑" : ""),
                y: y(string), height: min(space - 8, 50), beat: beat, in: context, size: size)
        }
        // Over the notes, which slide away below.
        let edge = CGRect(x: 0, y: Self.topMargin, width: 52, height: size.height)
        context.fill(Path(edge), with: .color(Look.ground))
        for (string, name) in part.strings.enumerated() {
            let label = Text(name).font(.system(size: 22, weight: .bold, design: .rounded))
                .foregroundStyle(Look.soft)
            context.draw(label, at: CGPoint(x: 26, y: y(string)))
        }
    }

    private func drawNames(in context: GraphicsContext, size: CGSize, beat: Double) {
        let pitches = part.notes.map(\.pitch)
        guard let lowest = pitches.min(), let highest = pitches.max() else { return }
        let space = min((size.height - Self.topMargin - 30) / Double(highest - lowest + 1), 44)
        let middle = (size.height + Self.topMargin) / 2
        for note in visible(at: beat, size) {
            let height = Double(note.pitch - lowest) - Double(highest - lowest) / 2
            draw(
                note, text: note.name, y: middle - height * space, height: max(space - 2, 26),
                beat: beat, in: context, size: size)
        }
    }

    private func draw(
        _ note: Notes.Note, text: String, y: Double, height: Double, beat: Double,
        in context: GraphicsContext, size: CGSize
    ) {
        let isNow = beat >= note.beat && beat < note.beat + note.beats
        let isOver = beat >= note.beat + note.beats
        let start = x(note.beat, now: beat, size)
        let fill = isNow ? Look.ink : color.opacity(isOver ? 0.25 : 1)
        let label = context.resolve(
            Text(text).font(.system(size: height * 0.62, weight: .heavy, design: .rounded))
                .foregroundStyle(.black.opacity(isOver ? 0.5 : 1)))
        let width = max(label.measure(in: size).width + 14, height * 0.8)

        let tail = CGRect(
            x: start, y: y - height * 0.16, width: max(note.beats * Self.pointsPerBeat - 6, width),
            height: height * 0.32)
        context.fill(
            Path(roundedRect: tail, cornerRadius: height * 0.16), with: .color(fill.opacity(0.45)))
        let head = CGRect(x: start, y: y - height / 2, width: width, height: height)
        context.fill(Path(roundedRect: head, cornerRadius: height * 0.24), with: .color(fill))
        context.draw(label, at: CGPoint(x: head.midX, y: y))
    }

    /// The finger in the first position, where most tunes stay. Flat and sharp mean
    /// that it moves a little back or forward.
    static func finger(for semitones: Int) -> String {
        let fingers = ["0", "1♭", "1", "2♭", "2", "3", "3♯", "4"]
        return fingers.indices.contains(semitones) ? fingers[semitones] : "+\(semitones)"
    }
}
