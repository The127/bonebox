import BoneboxLook
import SwiftUI

/// The notes of a track, moving towards you while the song plays. Strings show a
/// tab, and everything else shows the names of the notes. It's big enough to read
/// with an instrument in your hands.
struct PlayAlongView: View {
    let model: AppModel
    private let music: Music
    private let belt: Belt

    /// Where "now" is, from the left.
    private static let now = 0.25

    init(model: AppModel, track: Status.Track, part: Notes.Track) {
        self.model = model
        belt = model.belt
        music = Music(
            part: part, instrument: track.instrument, name: track.name,
            isSheet: model.readsSheet.contains(track.instrument),
            words: part.id == model.singer?.id ? model.song.lyrics.flatMap(\.words) : [])
    }

    var body: some View {
        ZStack(alignment: .topLeading) {
            Canvas { context, size in music.drawLines(in: context, size: size) }
            conveyor(
                MusicStrip(music: music, belt: belt),
                follow: { beat, width in
                    belt.follow(
                        beat, width: width, now: Self.now, pointsPerBeat: music.pointsPerBeat,
                        part: music.part, symbols: music.symbols)
                })
            // What is over lies below a veil, so nothing has to be drawn again for it.
            share(Self.now) { Look.ground.opacity(0.7) }
            conveyor(PlayedStrip(music: music, belt: belt))
            Canvas { context, size in music.drawEdge(in: context, size: size) }
            share(Self.now) {
                (model.isRecording ? Look.record : Look.ink)
                    .frame(width: 3).frame(maxWidth: .infinity, alignment: .trailing)
                    .offset(x: 3)
            }
            if let rest = belt.rest {
                Text(rest).font(.look(.readout)).foregroundStyle(Look.soft)
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
            }
        }
        .overlay(alignment: .bottomTrailing) {
            if !music.isSheet, music.part.notes.contains(where: { $0.octaves > 0 }) {
                Text("Notes below your tuning are shown an octave higher")
                    .font(.look(.small)).foregroundStyle(Look.soft).padding(12)
            }
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel("Notes of \(music.name)")
    }

    private func conveyor(
        _ strip: some View, follow: @escaping (Double, Double) -> Void = { _, _ in }
    ) -> some View {
        Conveyor(
            model: model, pointsPerBeat: music.pointsPerBeat, now: Self.now,
            length: music.length, follow: follow
        ) { strip }
    }

    /// Something that fills a part of the width, from the left.
    private func share(_ part: Double, @ViewBuilder of content: @escaping () -> some View)
        -> some View
    {
        GeometryReader { space in content().frame(width: space.size.width * part) }
            .allowsHitTesting(false)
    }
}

/// The notes before they are played, in pieces that are drawn once.
private struct MusicStrip: View {
    let music: Music
    let belt: Belt

    var body: some View {
        ZStack(alignment: .topLeading) {
            ForEach(belt.tiles, id: \.self) { index in
                MusicTile(music: music, index: index).equatable()
                    .frame(width: Belt.tile)
                    .offset(x: Double(index) * Belt.tile)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
    }
}

/// Without `Equatable`, all pieces would be drawn again whenever a new one comes into view.
private struct MusicTile: View, Equatable {
    let music: Music
    let index: Int

    var body: some View {
        Canvas { context, size in
            let start = Double(index) * Belt.tile
            context.translateBy(x: -start, y: 0)
            music.draw(in: context, height: size.height, from: start, to: start + size.width)
        }
    }
}

/// The notes that you play right now.
private struct PlayedStrip: View {
    let music: Music
    let belt: Belt

    var body: some View {
        ZStack(alignment: .topLeading) {
            if let area = music.area(of: belt.playing) {
                Canvas { context, size in
                    context.translateBy(x: -area.lowerBound, y: 0)
                    music.draw(
                        playing: belt.playing, at: belt.beat, in: context, height: size.height)
                }
                .frame(width: area.upperBound - area.lowerBound)
                .offset(x: area.lowerBound)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
    }
}

/// Draws the notes of a track on a strip that starts with the song.
struct Music: Equatable {
    let part: Notes.Track
    let instrument: Instrument
    let name: String
    let isSheet: Bool
    /// What is sung on the notes.
    let words: [Song.Word]
    let pointsPerBeat: Double

    private static let topMargin = 34.0
    /// How far something reaches out of its place, in points.
    private static let margin = 130.0

    init(
        part: Notes.Track, instrument: Instrument, name: String, isSheet: Bool, words: [Song.Word]
    ) {
        (self.part, self.instrument, self.name) = (part, instrument, name)
        (self.isSheet, self.words) = (isSheet, words)
        // Fast parts get more room, so that the numbers don't lie on each other.
        let starts = part.notes.map(\.beat)
        let gaps = zip(starts, starts.dropFirst()).map { $1 - $0 }.filter { $0 > 0.05 }.sorted()
        pointsPerBeat = gaps.isEmpty ? 130 : min(max(48 / gaps[gaps.count / 10], 110), 230)
    }

    private var color: Color { Look.color(of: instrument) }
    private var isTab: Bool { !part.strings.isEmpty }
    private var sheet: SheetMusic {
        SheetMusic(
            sheet: part.sheet, color: color, pointsPerBeat: pointsPerBeat,
            topMargin: Self.topMargin)
    }
    var symbols: [Sheet.Symbol]? { isSheet ? part.sheet.staves.flatMap(\.symbols) : nil }

    /// With a lot of room behind the last note, for playing on.
    var length: Double {
        ((part.notes.last.map { $0.beat + $0.beats } ?? 0) + 2_000) * pointsPerBeat
    }

    // MARK: What stays in its place

    func drawLines(in context: GraphicsContext, size: CGSize) {
        if isSheet { return sheet.drawLines(in: context, size: size) }
        guard isTab else { return }
        for string in part.strings.indices {
            let thickness =
                1 + Double(part.strings.count - string) / Double(part.strings.count) * 2.5
            let line = CGRect(
                x: 0, y: y(string, in: size.height) - thickness / 2, width: size.width,
                height: thickness)
            context.fill(Path(line), with: .color(Look.line))
        }
    }

    func drawEdge(in context: GraphicsContext, size: CGSize) {
        if isSheet { return sheet.drawEdge(in: context, size: size) }
        guard isTab else { return }
        let edge = CGRect(x: 0, y: Self.topMargin, width: 52, height: size.height)
        context.fill(Path(edge), with: .color(Look.ground))
        for (string, name) in part.strings.enumerated() {
            let label = Text(name).font(.look(.heading)).foregroundStyle(Look.soft)
            context.draw(label, at: CGPoint(x: 26, y: y(string, in: size.height)))
        }
    }

    // MARK: What moves

    /// Draws everything between two places on the strip.
    func draw(in context: GraphicsContext, height: Double, from start: Double, to end: Double) {
        let beats =
            (start - Self.margin) / pointsPerBeat...(end + Self.margin) / pointsPerBeat
        drawBars(in: context, height: height, beats: beats)
        drawWords(in: context, height: height, beats: beats)
        if isSheet {
            return sheet.drawNotes(in: context, height: height, beats: beats, playingAt: nil)
        }
        let notes = part.notes.filter {
            $0.beat + $0.beats > beats.lowerBound && $0.beat < beats.upperBound
        }
        if isTab { drawShapes(in: context, height: height, beats: beats) }
        for note in notes { draw(note, color, in: context, height: height) }
    }

    /// Draws the notes that are played now, and nothing else.
    func draw(playing: [Int], at beat: Double, in context: GraphicsContext, height: Double) {
        if isSheet {
            return sheet.drawNotes(
                in: context, height: height, beats: (beat - 8)...(beat + 8), playingAt: beat)
        }
        for index in playing where part.notes.indices.contains(index) {
            draw(part.notes[index], Look.ink, in: context, height: height)
        }
    }

    /// The part of the strip that these notes need.
    func area(of playing: [Int]) -> ClosedRange<Double>? {
        let spans: [(start: Double, end: Double)] =
            symbols.map { symbols in
                playing.filter(symbols.indices.contains).map {
                    // With the whole beat, because short notes share a beam.
                    let beat = symbols[$0].beat.rounded(.down)
                    return (beat, max(beat + 1, symbols[$0].beat + symbols[$0].beats))
                }
            }
            ?? playing.filter(part.notes.indices.contains).map {
                (part.notes[$0].beat, part.notes[$0].beat + part.notes[$0].beats)
            }
        guard let start = spans.map(\.start).min(), let end = spans.map(\.end).max() else {
            return nil
        }
        return (start * pointsPerBeat - Self.margin)...(end * pointsPerBeat + Self.margin)
    }

    private func drawBars(
        in context: GraphicsContext, height: Double, beats: ClosedRange<Double>
    ) {
        for line in max(Int(beats.lowerBound), 0)...max(Int(beats.upperBound), 0) {
            let isBar = line % 4 == 0
            let place = Double(line) * pointsPerBeat
            let mark = CGRect(x: place, y: isBar ? 0 : Self.topMargin, width: 1, height: height)
            context.fill(Path(mark), with: .color(isBar ? Look.soft.opacity(0.5) : Look.raised))
            if isBar {
                let number = Text("\(line / 4 + 1)").font(.look(.title))
                    .foregroundStyle(Look.soft)
                context.draw(number, at: CGPoint(x: place + 8, y: 14), anchor: .leading)
            }
        }
    }

    private func drawWords(
        in context: GraphicsContext, height: Double, beats: ClosedRange<Double>
    ) {
        for word in words {
            guard let beat = word.beat, beats.contains(beat) else { continue }
            let text = Text(word.text).font(.look(.heading)).foregroundStyle(Look.ink)
            context.draw(
                text, at: CGPoint(x: beat * pointsPerBeat, y: height - 26), anchor: .leading)
        }
    }

    // MARK: Tab

    private func stringSpace(in height: Double) -> Double {
        min((height - Self.topMargin - 30) / Double(part.strings.count), 78)
    }

    /// The highest string is at the top, like in every tab.
    private func y(_ string: Int, in height: Double) -> Double {
        let (count, space) = (Double(part.strings.count), stringSpace(in: height))
        let top = Self.topMargin + (height - Self.topMargin - space * count) / 2
        return top + (count - 1 - Double(string) + 0.5) * space
    }

    /// Joins the notes of a chord to one shape, and says early where the hand goes.
    private func drawShapes(
        in context: GraphicsContext, height: Double, beats: ClosedRange<Double>
    ) {
        var hand: Int?
        // From the start of the song, because a hint depends on where the hand was before.
        for chord in chords where chord[0].beat < beats.upperBound {
            let isHere = beats.contains(chord[0].beat)
            let place = chord[0].beat * pointsPerBeat
            let strings = chord.compactMap(\.string)
            if isHere, let low = strings.min(), let high = strings.max(), high > low {
                let (top, bottom) = (y(high, in: height), y(low, in: height))
                let shape = CGRect(x: place + 14, y: top, width: 12, height: bottom - top)
                context.fill(Path(shape), with: .color(color.opacity(0.45)))
            }
            // Open strings leave the hand where it is.
            guard chord.contains(where: { ($0.fret ?? 0) > 0 }), let next = chord[0].hand else {
                continue
            }
            if isHere, let last = hand, abs(next - last) >= 3 {
                let hint = Text("Position \(next)")
                    .font(.look(.body, isStrong: true)).foregroundStyle(Look.bone)
                context.draw(
                    hint, at: CGPoint(x: place, y: y(part.strings.count - 1, in: height) - 42),
                    anchor: .leading)
            }
            hand = next
        }
    }

    private var chords: [[Notes.Note]] {
        part.notes.reduce(into: []) { chords, note in
            if let last = chords.last?.first, note.beat - last.beat < 0.03 {
                chords[chords.count - 1].append(note)
            } else {
                chords.append([note])
            }
        }
    }

    // MARK: Notes

    private func draw(
        _ note: Notes.Note, _ fill: Color, in context: GraphicsContext, height: Double
    ) {
        if isTab {
            guard let string = note.string, let fret = note.fret else { return }
            draw(
                note, text: instrument == .violin ? Self.finger(for: fret) : "\(fret)", fill,
                y: y(string, in: height), height: min(stringSpace(in: height) - 8, 50), in: context)
        } else {
            let pitches = part.notes.map(\.pitch)
            guard let lowest = pitches.min(), let highest = pitches.max() else { return }
            let space = min(
                (height - Self.topMargin - 30) / Double(highest - lowest + 1), 44)
            let step = Double(note.pitch - lowest) - Double(highest - lowest) / 2
            draw(
                note, text: note.name, fill, y: (height + Self.topMargin) / 2 - step * space,
                height: max(space - 2, 26), in: context)
        }
    }

    private func draw(
        _ note: Notes.Note, text: String, _ fill: Color, y: Double, height: Double,
        in context: GraphicsContext
    ) {
        let start = note.beat * pointsPerBeat
        let label = context.resolve(
            Text(text).font(.stage(height * 0.62)).foregroundStyle(Look.onBright))
        let width = max(label.measure(in: CGSize(width: 500, height: 500)).width + 14, height * 0.8)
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
