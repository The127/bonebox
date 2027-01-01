import BoneboxLook
import SwiftUI

/// The line that you sing, as big as possible, and always the next one below it.
struct LyricsReader: View {
    let model: AppModel
    /// All lines of the singer.
    let lyrics: [Song.Line]

    var body: some View {
        // All sizes are for a height of 560 points, and a smaller window makes them smaller.
        GeometryReader { space in text(scale: min(space.size.height / 560, 1.3)) }
    }

    private func text(scale: Double) -> some View {
        let now = Sung(lyrics, at: model.beatToPlay)
        return VStack(alignment: .leading, spacing: 18 * scale) {
            Text(now.heading ?? " ").font(.stage(22 * scale)).foregroundStyle(Look.soft)
            small(now.line(-1), size: 26 * scale).foregroundStyle(Look.soft.opacity(0.6))
            Text(now.line(0)?.styled(at: now.beat, size: 68 * scale) ?? " ")
                .minimumScaleFactor(0.45)
                .lineLimit(2)
                .frame(height: 168 * scale, alignment: .leading)
            small(now.line(1), size: 44 * scale)
            small(now.line(2), size: 26 * scale).foregroundStyle(Look.soft)
            Text(now.rest ?? " ")
                .font(.stage(30 * scale)).foregroundStyle(Look.soft).monospacedDigit()
        }
        .lineLimit(1)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .leading)
        .padding(.horizontal, 60)
        .accessibilityElement(children: .combine)
    }

    private func small(_ line: Song.Line?, size: Double) -> some View {
        Text(line?.text ?? " ").font(.stage(size)).minimumScaleFactor(0.5)
    }
}

/// This line and the next one, for singing while you play something else.
struct LyricsStrip: View {
    let model: AppModel
    let lyrics: [Song.Line]

    var body: some View {
        let now = Sung(lyrics, at: model.beatToPlay)
        HStack(alignment: .firstTextBaseline, spacing: 24) {
            Text(now.line(0)?.styled(at: now.beat, size: 30) ?? " ")
                .frame(maxWidth: .infinity, alignment: .leading)
            Text(now.rest.map { "\($0): \(now.line(1)?.text ?? "")" } ?? now.line(1)?.text ?? " ")
                .font(.look(.heading))
                .foregroundStyle(Look.soft)
                .frame(maxWidth: .infinity, alignment: .leading)
        }
        .lineLimit(1)
        .minimumScaleFactor(0.6)
        .padding(.horizontal, 24)
        .frame(height: 56)
        .background(Look.panel)
        .overlay(alignment: .top) { Look.line.frame(height: 1) }
        .accessibilityElement(children: .combine)
    }
}

/// Where the singer is in the lyrics.
private struct Sung {
    let beat: Double
    let heading: String?
    private let lines: [Song.Line]
    /// Missing before the first line.
    private let here: Int?

    init(_ lyrics: [Song.Line], at beat: Double) {
        self.beat = beat
        let sung = lyrics.filter { $0.kind == .sung }
        let current = sung.lastIndex { ($0.beat ?? .infinity) <= beat }
        let id = (current.map { sung[$0] } ?? sung.first)?.id ?? 0
        heading = lyrics.prefix(id + 1).last { $0.kind == .heading }?.text
        (lines, here) = (sung, current)
    }

    /// The line that is sung, or one before or after it.
    func line(_ steps: Int) -> Song.Line? {
        let index = (here ?? -1) + steps
        return lines.indices.contains(index) ? lines[index] : nil
    }

    /// Says how long a break is, so that nobody has to count.
    var rest: String? {
        guard let start = line(1)?.beat else { return nil }
        let bars = Int(((start - beat) / 4).rounded(.up))
        let isOver =
            line(0)?.words.compactMap(\.end).last.map { $0 <= beat }
            // Without notes, a line is over after two bars at the latest.
            ?? (beat > (line(0)?.beat ?? -.infinity) + 8)
        return isOver && bars >= 2 ? "In \(bars) bars" : nil
    }
}

/// The words of a voice in its row of the timeline. Each line stands where it starts.
struct LyricsLane: View, Equatable {
    static let height = 20.0

    let lines: [Song.Line]
    let width: Double
    let pointsPerBeat: Double

    /// From here on, there is room for each word below its own note.
    private var showsWords: Bool { pointsPerBeat >= 50 }

    var body: some View {
        TiledCanvas(width: width) { context, size, part in
            let sung = lines.filter { $0.kind == .sung && $0.beat != nil }
            for (index, line) in sung.enumerated() {
                let start = line.beat ?? 0
                let next = index + 1 < sung.count ? sung[index + 1].beat ?? .infinity : .infinity
                let pieces =
                    showsWords && line.words.contains { $0.beat != nil }
                    ? zip(line.words.map(\.text), line.wordPlaces).map { ($0, $1) }
                    : [(line.text, start)]
                for (piece, place) in pieces.enumerated() {
                    let end = piece + 1 < pieces.count ? pieces[piece + 1].1 : next
                    draw(
                        place.0, from: place.1 * pointsPerBeat, to: end * pointsPerBeat,
                        isGuess: line.isGuess && line.words.allSatisfy { $0.beat == nil },
                        in: context, height: size.height, part: part)
                }
            }
        }
    }

    /// Cuts a text off where the next one starts.
    private func draw(
        _ text: String, from start: Double, to end: Double, isGuess: Bool,
        in context: GraphicsContext, height: Double, part: ClosedRange<Double>
    ) {
        guard start < part.upperBound, end > part.lowerBound, start + 1_200 > part.lowerBound
        else { return }
        var context = context
        context.clip(
            to: Path(CGRect(x: start, y: 0, width: min(end - start - 4, 1_200), height: height)))
        let label = Text(text).font(.look(.small, isStrong: true))
            .foregroundStyle(isGuess ? Look.soft : Look.ink)
        context.draw(label, at: CGPoint(x: start + 2, y: height / 2), anchor: .leading)
    }
}

extension Song {
    struct Line: Decodable, Equatable, Identifiable {
        var text: String
        var kind: Kind
        /// Where it starts, if anybody can tell.
        var beat: Double?
        var isGuess: Bool
        var words: [Word]
        /// Its index, also counting headings and empty lines.
        var id = 0

        enum Kind: String, Decodable { case sung, heading, empty }
        private enum CodingKeys: CodingKey { case text, kind, beat, isGuess, words }
    }

    struct Word: Decodable, Equatable {
        var text: String
        /// Missing if it has no notes.
        var beat: Double?
        var end: Double?
        /// Whether somebody put it there.
        var isSet: Bool
    }

    func lyrics(of track: Int?) -> [Line] { tracks.first { $0.id == track }?.lyrics ?? [] }
}

extension Song.Line {
    /// The bars of the line, with a bit of what is around it.
    func beats(before next: Song.Line?) -> ClosedRange<Double> {
        let start = (beat ?? 0) - 1
        let end = max(words.compactMap(\.end).max() ?? 0, next?.beat ?? 0, start + 6)
        return start...min(end + 1, start + 40)
    }

    /// Where each word stands. One without notes is between its neighbours.
    var wordPlaces: [Double] {
        var places = words.map(\.beat)
        for index in places.indices where places[index] == nil {
            let before = index > 0 ? places[index - 1]! : (beat ?? 0)
            guard let next = places[index...].firstIndex(where: { $0 != nil }) else {
                let end = index > 0 ? words[index - 1].end ?? before + 1 : before
                places[index] = max(end, before + 0.5)
                continue
            }
            let steps = Double(next - index + 1)
            places[index] = index > 0 ? before + (places[next]! - before) / steps : before
        }
        return places.map { $0 ?? 0 }
    }

    /// The word that is sung now has the colour of the voice, and answers in brackets are smaller.
    fileprivate func styled(at beat: Double, size: Double) -> AttributedString {
        var isAnswer = false
        // A word without notes is over when a later one has begun.
        let last = words.lastIndex { $0.beat.map { $0 <= beat } ?? false }
        return words.enumerated().reduce(into: AttributedString()) { styled, item in
            let (index, word) = item
            isAnswer = isAnswer || word.text.hasPrefix("(")
            var part = AttributedString(styled.characters.isEmpty ? word.text : " \(word.text)")
            part.font = .stage(isAnswer ? size * 0.6 : size)
            let isNow = index == last && (word.end.map { $0 > beat } ?? false)
            let isOver = !isNow && index <= (last ?? -1)
            part.foregroundColor = isNow ? Look.color(of: .voice) : isOver ? Look.soft : Look.ink
            if word.text.contains(")") { isAnswer = false }
            styled += part
        }
    }
}
