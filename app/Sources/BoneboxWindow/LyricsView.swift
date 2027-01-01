import BoneboxLook
import SwiftUI

/// All lyrics, with the line that you sing as big as possible. They follow the song, and you can
/// scroll away from it and click a line to go there.
struct LyricsReader: View {
    let model: AppModel
    /// All lines of the singer.
    let lyrics: [Song.Line]

    private var glide: LyricsGlide { model.lyricsGlide }

    /// Where the line that is sung stands, from the top.
    private static let place = 0.3

    var body: some View {
        // All sizes are for a height of 560 points, and a smaller window makes them smaller.
        GeometryReader { space in page(scale: min(space.size.height / 560, 1.4), in: space.size) }
            .clipped()
            // Cutting something off only hides it. Without this, a line that scrolled out of view
            // still takes the clicks on whatever is there.
            .contentShape(.rect)
            .overlay(alignment: .bottomLeading) { Break(model: model, lyrics: lyrics) }
            .overlay(alignment: .bottom) {
                if !model.follows, model.activity != .stopped {
                    FollowButton(model: model).padding(.bottom, 12)
                }
            }
    }

    private func page(scale: Double, in size: CGSize) -> some View {
        let lines = lyrics.filter { $0.kind != .empty }
        let rows = lines.map { ($0.kind == .heading ? 62 : 88) * scale }
        return ZStack(alignment: .topLeading) {
            LyricsGlider(model: model, glide: glide)
            LyricsLines(model: model, glide: glide, lines: lines, rows: rows, scale: scale)
                .frame(width: size.width - 120, alignment: .topLeading)
                .modifier(Glides(glide: glide, top: size.height * Self.place))
                .padding(.horizontal, 60)
        }
        .frame(width: size.width, height: size.height, alignment: .topLeading)
        .onAppear { glide.open(lines, rows: rows, at: model.beatToPlay) }
        .onChange(of: rows) { glide.open(lines, rows: rows, at: model.beatToPlay) }
        .onChange(of: lines) { glide.lines = lines }
    }
}

/// Only this changes with every picture, and not the lines.
private struct Glides: ViewModifier {
    let glide: LyricsGlide
    let top: Double

    func body(content: Content) -> some View { content.offset(y: top - glide.offset) }
}

private struct LyricsLines: View {
    let model: AppModel
    let glide: LyricsGlide
    let lines: [Song.Line]
    let rows: [Double]
    let scale: Double

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            ForEach(Array(lines.enumerated()), id: \.element.id) { index, line in
                Group {
                    if line.kind == .heading {
                        Text(line.text).font(.stage(22 * scale)).foregroundStyle(Look.soft)
                            .frame(maxHeight: .infinity, alignment: .bottom)
                    } else {
                        ReaderLine(
                            model: model, glide: glide, line: line, size: 64 * scale,
                            steps: index - (glide.here ?? -1))
                    }
                }
                .frame(height: rows[index], alignment: .leading)
            }
        }
    }
}

private struct ReaderLine: View {
    let model: AppModel
    let glide: LyricsGlide
    let line: Song.Line
    let size: Double
    /// How far it is from the line that is sung. Negative if it's over.
    let steps: Int

    private var isHere: Bool { steps == 0 }
    private var isPointedAt: Bool { glide.pointedLine == line.id }

    var body: some View {
        Button {
            model.jump(to: line)
        } label: {
            text
                .lineLimit(1)
                .minimumScaleFactor(0.4)
                // The row stays as high as it is, so that nothing jumps.
                .animation(.easeOut(duration: 0.25)) {
                    $0.scaleEffect(isHere ? 1 : 0.62, anchor: .leading)
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .leading)
                .contentShape(.rect)
        }
        .buttonStyle(.plain)
        // Not `disabled`, because that makes the text pale, also while you record.
        .allowsHitTesting(!model.isRecording && line.beat != nil)
        .onHover { glide.point(at: line, $0 && !model.isRecording && line.beat != nil) }
        .help(line.beat.map { "Go to bar \(Int($0 / 4) + 1)" } ?? "This line has no place yet")
        .accessibilityAddTraits(isHere ? .isSelected : [])
    }

    /// Always the same view, so that nothing fades when the line changes.
    private var text: some View {
        // Only the line that is sung reads the beat, which changes all the time.
        Text(line.styled(at: isHere ? model.beatToPlay : nil, size: size))
            .foregroundStyle(isHere || isPointedAt || steps == 1 ? Look.ink : Look.soft)
            .opacity(steps < 0 && !isPointedAt ? 0.55 : 1)
    }
}

/// Says how long a break is.
private struct Break: View {
    let model: AppModel
    let lyrics: [Song.Line]

    var body: some View {
        if let rest = Sung(lyrics, at: model.beatToPlay).rest {
            Text(rest)
                .font(.look(.readout)).monospacedDigit()
                .padding(.horizontal, 14)
                .padding(.vertical, 6)
                .background(Look.raised, in: .rect(cornerRadius: Look.Radius.large))
                .padding(.leading, 46)
                .padding(.bottom, 12)
        }
    }
}

/// Lets the view follow the song again, after somebody scrolled away.
struct FollowButton: View {
    let model: AppModel

    var body: some View {
        Button {
            model.followAgain()
        } label: {
            HStack(spacing: 8) {
                Image(systemName: "arrow.right.to.line")
                Text("Follow playhead")
                KeyHint("F")
            }
        }
        .buttonStyle(BigButton(.filled))
        .shadow(radius: 8)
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
    private let lines: [Song.Line]
    /// Missing before the first line.
    private let here: Int?

    init(_ lyrics: [Song.Line], at beat: Double) {
        self.beat = beat
        let sung = lyrics.filter { $0.kind == .sung }
        lines = sung
        here = sung.lastIndex { ($0.beat ?? .infinity) <= beat }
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
    /// Without a beat, the whole line has the colour of its view.
    fileprivate func styled(at beat: Double?, size: Double) -> AttributedString {
        var isAnswer = false
        // A word without notes is over when a later one has begun.
        let last = beat.flatMap { beat in
            words.lastIndex { $0.beat.map { $0 <= beat } ?? false }
        }
        return words.enumerated().reduce(into: AttributedString()) { styled, item in
            let (index, word) = item
            isAnswer = isAnswer || word.text.hasPrefix("(")
            var part = AttributedString(styled.characters.isEmpty ? word.text : " \(word.text)")
            part.font = .stage(isAnswer ? size * 0.6 : size)
            if let beat {
                let isNow = index == last && (word.end.map { $0 > beat } ?? false)
                let isOver = !isNow && index <= (last ?? -1)
                part.foregroundColor =
                    isNow ? Look.color(of: .voice) : isOver ? Look.soft : Look.ink
            }
            if word.text.contains(")") { isAnswer = false }
            styled += part
        }
    }
}
