import BoneboxLook
import SwiftUI

/// The words of the song in Perform. You read them while you sing, paste them, and correct
/// where they are.
struct LyricsView: View {
    @Bindable var model: AppModel

    var body: some View {
        VStack(spacing: 0) {
            if !model.isRecording, model.lyricsTask != .read { LyricsBar(model: model) }
            Group {
                switch model.isRecording ? .read : model.lyricsTask {
                case .read where model.song.sungLines.isEmpty: empty
                case .read: LyricsReader(model: model)
                case .write: LyricsEditor(model: model)
                case .tap: LyricsReader(model: model)
                case .match: WordMatcher(model: model)
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
        }
    }

    private var empty: some View {
        VStack(spacing: 20) {
            Text("No lyrics yet").font(.look(.readout))
            if !model.isRecording {
                Button("Write or paste lyrics") { model.writeLyrics() }
                    .buttonStyle(BigButton(.filled))
            }
        }
    }
}

/// What you can do with the lyrics, next to the button that shows them.
struct LyricsButtons: View {
    let model: AppModel

    var body: some View {
        if model.lyricsTask == .read, !model.song.sungLines.isEmpty {
            if model.singer != nil {
                Button("Match words to notes") { model.matchWords() }
                    .buttonStyle(BigButton())
                    .fixedSize()
                    .help("Shows which notes each word is sung on, and lets you change it")
            }
            Button("Tap lines") { model.tapLyrics() }
                .buttonStyle(BigButton())
                .fixedSize()
                .help("Play the song and press Return whenever a line starts")
            Button("Edit text") { model.writeLyrics() }
                .buttonStyle(BigButton())
                .fixedSize()
        }
    }
}

/// Says what to do, and ends it.
private struct LyricsBar: View {
    let model: AppModel

    var body: some View {
        HStack(spacing: 12) {
            Text(hint).font(.look(.body)).foregroundStyle(Look.soft).lineLimit(2)
            Spacer()
            Button("Done") { model.finishLyrics() }
                .buttonStyle(BigButton(.filled))
                .help("Back to reading (Esc)")
        }
        .padding(.horizontal, 20)
        .frame(height: 60)
    }

    private var hint: String {
        switch model.lyricsTask {
        case .read: ""
        case .write:
            "One line for each line that you sing. Put the name of a section in brackets, like [Chorus]."
        case .tap:
            model.activity == .stopped
                ? "Press Space to play, and Return whenever the big line starts."
                : "Return when the big line starts. Backspace goes back one line."
        case .match: "Click a word, and then the note where it starts. The words around it follow."
        }
    }
}

private struct LyricsEditor: View {
    @Bindable var model: AppModel
    @FocusState private var hasCursor: Bool

    var body: some View {
        TextEditor(text: $model.typedLyrics)
            .font(.look(.title))
            .lineSpacing(6)
            .scrollContentBackground(.hidden)
            .padding(20)
            .background(Look.panel, in: .rect(cornerRadius: Look.Radius.large))
            .frame(maxWidth: 760)
            .padding(.horizontal, 20)
            .padding(.bottom, 20)
            .focused($hasCursor)
            .onAppear { hasCursor = true }
            .accessibilityLabel("Lyrics")
    }
}

/// The line that you sing, as big as possible, and always the next one below it.
private struct LyricsReader: View {
    let model: AppModel

    var body: some View {
        // All sizes are for a height of 560 points, and a smaller window makes them smaller.
        GeometryReader { space in text(scale: min(space.size.height / 560, 1.3)) }
    }

    private func text(scale: Double) -> some View {
        let lines = model.song.sungLines
        let beat = model.beatToPlay
        let here = model.lyricsTask == .tap ? model.lineToTap : model.song.line(at: beat)
        let position = here.flatMap { here in lines.firstIndex { $0.id == here } }
        let next = position.map { $0 + 1 } ?? 0
        func line(_ index: Int) -> Song.Line? { lines.indices.contains(index) ? lines[index] : nil }
        return VStack(alignment: .leading, spacing: 18 * scale) {
            Text(model.song.heading(of: here ?? lines.first?.id ?? 0) ?? " ")
                .font(.stage(22 * scale)).foregroundStyle(Look.soft)
            small(line(next - 2), size: 26 * scale).foregroundStyle(Look.soft.opacity(0.6))
            Text(position.map { lines[$0].styled(at: beat, size: 68 * scale) } ?? " ")
                .minimumScaleFactor(0.45)
                .lineLimit(2)
                .frame(height: 168 * scale, alignment: .leading)
            small(line(next), size: 44 * scale)
            small(line(next + 1), size: 26 * scale).foregroundStyle(Look.soft)
            Text(rest(before: line(next), here: position.map { lines[$0] }, at: beat))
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

    /// Says how long a break is, so that nobody has to count.
    private func rest(before next: Song.Line?, here: Song.Line?, at beat: Double) -> String {
        guard model.lyricsTask != .tap, let start = next?.beat else { return " " }
        let isOver = here?.words.compactMap(\.end).last.map { $0 <= beat }
        let bars = Int(((start - beat) / 4).rounded(.up))
        // Without notes, a line is over after two bars at the latest.
        guard isOver ?? (beat > (here?.beat ?? -8) + 8), bars >= 2 else { return " " }
        return "In \(bars) bars"
    }
}

/// One line with the notes of the singer. Each word stands below the note where it starts.
private struct WordMatcher: View {
    let model: AppModel

    private static let wordHeight = 44.0

    var body: some View {
        if let line = model.matchedLine {
            VStack(spacing: 16) {
                HStack(spacing: 12) {
                    Button {
                        model.matchLine(by: -1)
                    } label: {
                        Image(systemName: "chevron.up")
                    }
                    .buttonStyle(BigButton())
                    .help("Previous line (Up)")
                    .accessibilityLabel("Previous line")
                    Button {
                        model.matchLine(by: 1)
                    } label: {
                        Image(systemName: "chevron.down")
                    }
                    .buttonStyle(BigButton())
                    .help("Next line (Down)")
                    .accessibilityLabel("Next line")
                    Text(line.text).font(.look(.readout)).lineLimit(1).minimumScaleFactor(0.5)
                    Spacer()
                    Button("Listen") { model.listen(to: line) }.buttonStyle(BigButton())
                        .help("Plays from the bar where this line starts")
                    if let word = model.pickedWord, line.words[word].isSet {
                        Button("Match automatically") { model.releasePickedWord() }
                            .buttonStyle(BigButton())
                            .help("Lets bonebox find the note of this word again (Backspace)")
                    }
                }
                GeometryReader { space in roll(of: line, in: space.size) }
                    .background(Look.panel, in: .rect(cornerRadius: Look.Radius.large))
                words(without: line)
            }
            .padding(.horizontal, 20)
            .padding(.bottom, 20)
        }
    }

    private func roll(of line: Song.Line, in size: CGSize) -> some View {
        let beats = model.song.beats(around: line)
        let notes = model.singer?.notes.filter { beats.contains($0.beat) } ?? []
        let perBeat = size.width / (beats.upperBound - beats.lowerBound)
        let (low, high) = (notes.map(\.pitch).min() ?? 60, notes.map(\.pitch).max() ?? 60)
        let room = size.height - Self.wordHeight * 2 - 40
        let step = min(room / Double(high - low + 1), 30)
        func x(_ beat: Double) -> Double { (beat - beats.lowerBound) * perBeat }
        return ZStack(alignment: .topLeading) {
            ForEach(Array(notes.enumerated()), id: \.offset) { _, note in
                Button {
                    model.putPickedWord(at: note.beat)
                } label: {
                    RoundedRectangle(cornerRadius: Look.Radius.small)
                        .fill(Look.color(of: .voice))
                        .frame(width: max(note.beats * perBeat - 3, 12), height: max(step - 2, 14))
                        // Easier to hit than it looks.
                        .padding(.vertical, 8)
                        .contentShape(.rect)
                }
                .buttonStyle(.plain)
                .accessibilityLabel("Note \(note.name) at beat \(Int(note.beat) + 1)")
                .offset(x: x(note.beat), y: 12 + Double(high - note.pitch) * step)
            }
            ForEach(Array(line.words.enumerated()), id: \.offset) { index, word in
                if let beat = word.beat {
                    wordButton(index, word)
                        // Two rows, so that short words have room next to each other.
                        .offset(
                            x: x(beat),
                            y: size.height - Self.wordHeight * (index.isMultiple(of: 2) ? 2 : 1) - 6
                        )
                }
            }
        }
        .frame(width: size.width, height: size.height, alignment: .topLeading)
        .clipped()
    }

    /// The words that got no note, like an answer of the choir.
    @ViewBuilder
    private func words(without line: Song.Line) -> some View {
        let lost = line.words.enumerated().filter { $0.element.beat == nil }
        HStack(spacing: 8) {
            if !lost.isEmpty {
                Text("Without a note").font(.look(.body)).foregroundStyle(Look.soft)
                ForEach(lost, id: \.offset) { wordButton($0.offset, $0.element) }
            }
            Spacer()
        }
        .frame(height: 44)
    }

    private func wordButton(_ index: Int, _ word: Song.Word) -> some View {
        Button(word.isSet ? "\(word.text) •" : word.text) { model.pickedWord = index }
            .buttonStyle(ChoiceButton(isUsed: model.pickedWord == index))
            .fixedSize()
            .help(
                word.isSet
                    ? "You put it here. Left and Right move it by one note."
                    : "Left and Right move it by one note.")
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

    var sungLines: [Line] { lyrics.filter { $0.kind == .sung } }

    /// The line that is sung at a beat.
    func line(at beat: Double) -> Int? {
        lyrics.last { $0.kind == .sung && ($0.beat ?? .infinity) <= beat }?.id
    }

    func heading(of line: Int) -> String? {
        lyrics.prefix(line + 1).last { $0.kind == .heading }?.text
    }

    /// The bars of a line, with a bit of what is around it.
    func beats(around line: Line) -> ClosedRange<Double> {
        let start = (line.beat ?? 0) - 2
        let next = lyrics.first { $0.id > line.id && $0.kind == .sung }?.beat
        let end = max(line.words.compactMap(\.end).max() ?? 0, next ?? 0, start + 6)
        return start...min(end + 1, start + 40)
    }
}

extension Song.Line {
    /// The word that is sung now has the colour of the voice, and answers in brackets are smaller.
    fileprivate func styled(at beat: Double, size: Double) -> AttributedString {
        var isAnswer = false
        return words.reduce(into: AttributedString()) { styled, word in
            isAnswer = isAnswer || word.text.hasPrefix("(")
            var part = AttributedString(styled.characters.isEmpty ? word.text : " \(word.text)")
            part.font = .stage(isAnswer ? size * 0.6 : size)
            let isOver = word.end.map { $0 <= beat } ?? false
            let isNow = !isOver && (word.beat.map { $0 <= beat } ?? false)
            part.foregroundColor = isNow ? Look.color(of: .voice) : isOver ? Look.soft : Look.ink
            if word.text.contains(")") { isAnswer = false }
            styled += part
        }
    }
}
