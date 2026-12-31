import SwiftUI

/// The notes of a track, moving towards you while the song plays. Strings show a
/// tab, and everything else shows the names of the notes. It's big enough to read
/// with an instrument in your hands.
struct PlayAlongView: View {
    let model: AppModel
    let track: Status.Track
    let part: Notes.Track

    /// Where "now" is, from the left.
    private static let now = 0.25
    private static let topMargin = 34.0

    private var color: Color { Look.color(of: track.instrument) }
    private var isTab: Bool { !part.strings.isEmpty }
    private var isSheet: Bool { model.readsSheet.contains(track.instrument) }

    /// Fast parts get more room, so that the numbers don't lie on each other.
    private var pointsPerBeat: Double {
        let starts = part.notes.map(\.beat)
        let gaps = zip(starts, starts.dropFirst()).map { $1 - $0 }.filter { $0 > 0.05 }.sorted()
        guard !gaps.isEmpty else { return 130 }
        return min(max(48 / gaps[gaps.count / 10], 110), 230)
    }

    var body: some View {
        TimelineView(.animation(paused: model.activity == .stopped)) { time in
            Canvas { context, size in
                let beat = model.beat(at: time.date)
                drawBars(in: context, size: size, beat: beat)
                if isSheet {
                    let music = SheetMusic(
                        sheet: part.sheet, color: color, pointsPerBeat: pointsPerBeat,
                        now: Self.now, topMargin: Self.topMargin)
                    music.draw(in: context, size: size, beat: beat)
                } else if isTab {
                    drawTab(in: context, size: size, beat: beat)
                } else {
                    drawNames(in: context, size: size, beat: beat)
                }
                drawRest(in: context, size: size, beat: beat)
                let line = CGRect(x: size.width * Self.now, y: 0, width: 3, height: size.height)
                context.fill(
                    Path(line), with: .color(model.isRecording ? Look.record : Look.ink))
            }
        }
        .overlay(alignment: .bottomTrailing) {
            if !isSheet, part.notes.contains(where: { $0.octaves > 0 }) {
                Text("Some of this is too low for your tuning, so you see it an octave higher")
                    .font(.system(size: 13)).foregroundStyle(Look.soft).padding(12)
            }
        }
        .accessibilityLabel("Notes of \(track.name)")
    }

    private func x(_ beat: Double, now: Double, _ size: CGSize) -> Double {
        size.width * Self.now + (beat - now) * pointsPerBeat
    }

    /// The notes that are on the screen.
    private func visible(at beat: Double, _ size: CGSize) -> [Notes.Note] {
        let ahead = size.width / pointsPerBeat
        return part.notes.filter { $0.beat + $0.beats > beat - ahead && $0.beat < beat + ahead }
    }

    /// Says when it goes on, if there is nothing to play for a while.
    private func drawRest(in context: GraphicsContext, size: CGSize, beat: Double) {
        let ahead = size.width * (1 - Self.now) / pointsPerBeat
        let isPlaying = part.notes.contains { $0.beat <= beat && beat < $0.beat + $0.beats }
        let next = part.notes.first { $0.beat > beat }
        guard !isPlaying, next.map({ $0.beat > beat + ahead }) ?? true else { return }
        let text = next.map { "You're on again in bar \(Int($0.beat / 4) + 1)" } ?? "That's the end"
        let label = Text(text).font(.system(size: 30, weight: .semibold)).foregroundStyle(Look.soft)
        context.draw(label, at: CGPoint(x: size.width * 0.6, y: size.height / 2))
    }

    private func drawBars(in context: GraphicsContext, size: CGSize, beat: Double) {
        let first = Int((beat - size.width / pointsPerBeat).rounded(.down))
        for line in max(first, 0)...(max(first, 0) + Int(2 * size.width / pointsPerBeat)) {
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
        drawShapes(in: context, size: size, beat: beat, y: y)
        for note in visible(at: beat, size) {
            guard let string = note.string, let fret = note.fret else { continue }
            let text = track.instrument == .violin ? Self.finger(for: fret) : "\(fret)"
            draw(
                note, text: text,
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

    /// Joins the notes of a chord to one shape, and says early where the hand goes.
    private func drawShapes(
        in context: GraphicsContext, size: CGSize, beat: Double, y: (Int) -> Double
    ) {
        var hand: Int?
        for chord in chords(in: visible(at: beat, size)) {
            let place = x(chord[0].beat, now: beat, size)
            let strings = chord.compactMap(\.string)
            if let low = strings.min(), let high = strings.max(), high > low {
                let shape = CGRect(x: place + 14, y: y(high), width: 12, height: y(low) - y(high))
                let isOver = beat >= chord[0].beat + chord[0].beats
                context.fill(Path(shape), with: .color(color.opacity(isOver ? 0.15 : 0.45)))
            }
            // Open strings leave the hand where it is.
            guard chord.contains(where: { ($0.fret ?? 0) > 0 }), let next = chord[0].hand else {
                continue
            }
            if let last = hand, abs(next - last) >= 3, chord[0].beat > beat {
                let hint = Text("Hand to fret \(next)")
                    .font(.system(size: 15, weight: .semibold)).foregroundStyle(Look.bone)
                context.draw(
                    hint, at: CGPoint(x: place, y: y(part.strings.count - 1) - 42), anchor: .leading
                )
            }
            hand = next
        }
    }

    private func chords(in notes: [Notes.Note]) -> [[Notes.Note]] {
        notes.reduce(into: []) { chords, note in
            if let last = chords.last?.first, note.beat - last.beat < 0.03 {
                chords[chords.count - 1].append(note)
            } else {
                chords.append([note])
            }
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
            x: start, y: y - height * 0.16, width: max(note.beats * pointsPerBeat - 6, width),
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
