import BoneboxLook
import SwiftUI

/// The lyrics of a voice: the text on the left, and one line of it with its notes on the right.
struct LyricsTab: View {
    @Bindable var desk: LyricsDesk

    var body: some View {
        HStack(alignment: .top, spacing: 20) {
            LyricsField(desk: desk).frame(width: 380)
            if desk.sungLines.isEmpty {
                hints
            } else {
                LineView(desk: desk)
            }
        }
        .padding(.bottom, 14)
    }

    private var hints: some View {
        VStack(alignment: .leading, spacing: 10) {
            Text("Write or paste the lyrics, with one line for each line that you sing.")
            Text("Put the name of a section in brackets, like [Chorus], and its lines go there.")
            Text("If this track has MIDI notes, every word finds its notes.")
        }
        .font(.look(.body))
        .foregroundStyle(Look.soft)
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}

private struct LyricsField: View {
    @Bindable var desk: LyricsDesk

    var body: some View {
        TextEditor(text: $desk.text, selection: $desk.selection)
            .font(.look(.body))
            .lineSpacing(3)
            .scrollContentBackground(.hidden)
            .padding(.vertical, 8)
            .padding(.horizontal, 6)
            .background(Look.ground, in: .rect(cornerRadius: Look.Radius.medium))
            .overlay(alignment: .topLeading) {
                if desk.text.isEmpty {
                    Text("Lyrics").font(.look(.body)).foregroundStyle(Look.soft)
                        .padding(.vertical, 8).padding(.horizontal, 11)
                        .allowsHitTesting(false)
                }
            }
            .accessibilityLabel("Lyrics")
    }
}

/// One line, with each word below the note where it starts.
private struct LineView: View {
    let desk: LyricsDesk

    private static let wordRow = 32.0

    var body: some View {
        if let line = desk.line {
            VStack(alignment: .leading, spacing: 8) {
                HStack(spacing: 8) {
                    Button {
                        desk.chooseLine(by: -1)
                    } label: {
                        Image(systemName: "chevron.up")
                    }
                    .help("Previous line")
                    .accessibilityLabel("Previous line")
                    Button {
                        desk.chooseLine(by: 1)
                    } label: {
                        Image(systemName: "chevron.down")
                    }
                    .help("Next line")
                    .accessibilityLabel("Next line")
                    Text(line.text).font(.look(.title)).lineLimit(1).truncationMode(.tail)
                        .padding(.leading, 6)
                    Spacer(minLength: 8)
                    if let word = desk.pickedWord, line.words.indices.contains(word),
                        line.words[word].isSet
                    {
                        Button("Match again") { desk.releaseWord() }
                            .fixedSize()
                            .help("Lets bonebox find the note of this word (Backspace)")
                    }
                    Button("Listen") { desk.listen() }
                        .fixedSize()
                        .help("Plays from the bar where this line starts")
                    Button("Tap") { desk.toggleTapping() }
                        .buttonStyle(
                            BigButton(desk.isTapping ? .filled : .normal, height: .small)
                        )
                        .fixedSize()
                        .help("Play the song, and press Return whenever a line starts")
                        .accessibilityAddTraits(desk.isTapping ? .isSelected : [])
                }
                .buttonStyle(BigButton(height: .small))
                if desk.isTapping {
                    message("Press Return when this line starts. Backspace goes back one line.")
                } else if desk.notes.isEmpty {
                    message(
                        line.beat == nil
                            ? "This line has no place yet. Name its section, or tap it."
                            : "Without MIDI notes, the lines share the bars of their section. "
                                + "Tap them to be exact.")
                } else {
                    GeometryReader { space in roll(of: line, in: space.size) }
                        .background(Look.ground, in: .rect(cornerRadius: Look.Radius.medium))
                }
            }
        }
    }

    private func message(_ text: String) -> some View {
        Text(text).font(.look(.body)).foregroundStyle(Look.soft)
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .background(Look.ground, in: .rect(cornerRadius: Look.Radius.medium))
    }

    private func roll(of line: Song.Line, in size: CGSize) -> some View {
        let beats = line.beats(before: desk.sungLines.first { $0.id > line.id })
        let notes = desk.notes.filter { beats.contains($0.beat) }
        let perBeat = size.width / (beats.upperBound - beats.lowerBound)
        let (low, high) = (notes.map(\.pitch).min() ?? 60, notes.map(\.pitch).max() ?? 60)
        let room = size.height - Self.wordRow - 16
        let step = min(room / Double(high - low + 1), 14)
        func x(_ beat: Double) -> Double { (beat - beats.lowerBound) * perBeat }
        return ZStack(alignment: .topLeading) {
            ForEach(Array(notes.enumerated()), id: \.offset) { _, note in
                Button {
                    desk.putWord(at: note.beat)
                } label: {
                    RoundedRectangle(cornerRadius: Look.Radius.small)
                        .fill(Look.color(of: .voice))
                        .frame(width: max(note.beats * perBeat - 2, 8), height: max(step, 6))
                        // Easier to hit than it looks.
                        .padding(.vertical, 8)
                        .contentShape(.rect)
                }
                .buttonStyle(.plain)
                .help(desk.pickedWord == nil ? "Click a word first" : "Put the word here")
                .accessibilityLabel("Note \(note.name) in bar \(Int(note.beat / 4) + 1)")
                .offset(x: x(note.beat), y: Double(high - note.pitch) * step)
            }
            words(of: line, x: x).frame(height: Self.wordRow)
                .offset(y: size.height - Self.wordRow - 4)
        }
        .frame(width: size.width, height: size.height, alignment: .topLeading)
        .clipped()
    }

    /// A word is never wider than the room to the next one. Words without a note stand between
    /// their neighbours.
    private func words(of line: Song.Line, x: @escaping (Double) -> Double) -> some View {
        let places = line.wordPlaces
        return ZStack(alignment: .topLeading) {
            ForEach(Array(line.words.enumerated()), id: \.offset) { index, word in
                let next = index + 1 < places.count ? x(places[index + 1]) : .infinity
                let isPicked = desk.pickedWord == index
                Button {
                    desk.pickedWord = isPicked ? nil : index
                } label: {
                    Text(word.text)
                        .font(.look(.body, isStrong: true))
                        .foregroundStyle(word.beat == nil ? Look.soft : Look.ink)
                        .underline(word.isSet)
                        .lineLimit(1)
                        .fixedSize(horizontal: next == .infinity, vertical: false)
                        .padding(.horizontal, 5)
                        .frame(minWidth: 18, maxHeight: .infinity, alignment: .leading)
                        .background(
                            isPicked ? Look.line : Look.raised,
                            in: .rect(cornerRadius: Look.Radius.small)
                        )
                        .overlay {
                            RoundedRectangle(cornerRadius: Look.Radius.small)
                                .strokeBorder(isPicked ? Look.ink : .clear, lineWidth: 2)
                        }
                        .contentShape(.rect)
                }
                .buttonStyle(.plain)
                .frame(maxWidth: max(next - x(places[index]) - 2, 18), alignment: .leading)
                .help(help(for: word))
                .offset(x: x(places[index]))
            }
        }
    }

    private func help(for word: Song.Word) -> String {
        let move = "Click it, and then a note. Left and Right move it by one note."
        if word.beat == nil { return "\(word.text): no note yet. \(move)" }
        return word.isSet ? "\(word.text): you put it here. \(move)" : "\(word.text): \(move)"
    }
}
