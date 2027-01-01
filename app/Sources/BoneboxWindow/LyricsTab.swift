import BoneboxLook
import SwiftUI

/// The lyrics of a voice: the text on the left, and one line of it with its notes on the right.
struct LyricsTab: View {
    let desk: LyricsDesk

    var body: some View {
        HStack(alignment: .top, spacing: 20) {
            LyricsField(desk: desk).frame(width: 380)
            if desk.sungLines.isEmpty { LyricsHints() } else { LineView(desk: desk) }
        }
        .padding(.bottom, 14)
    }
}

/// The lyrics in the whole window: the text, and all lines with their notes below each other.
struct LyricsPage: View {
    let desk: LyricsDesk

    var body: some View {
        VStack(spacing: 14) {
            HStack(spacing: 8) {
                ForEach(desk.voices) { voice in
                    Button(voice.name) { desk.open(voice) }
                        .buttonStyle(BigButton(desk.isOpen(voice) ? .chosen : .quiet))
                }
                Spacer()
                Text(hint).font(.look(.body)).foregroundStyle(Look.soft).lineLimit(1)
                ReleaseButton(desk: desk)
                TapButton(desk: desk)
                Button("Make smaller") { desk.isLarge = false }
                    .buttonStyle(BigButton())
                    .fixedSize()
                    .help("Back to the timeline (Esc)")
            }
            .fixedSize(horizontal: false, vertical: true)
            HStack(alignment: .top, spacing: 20) {
                LyricsField(desk: desk, isLarge: true).frame(maxWidth: 440)
                if desk.sungLines.isEmpty { LyricsHints() } else { lines }
            }
        }
        .padding(20)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(Look.panel)
    }

    private var hint: String {
        if desk.isTapping { return "Return when the marked line starts, Backspace goes back" }
        return desk.notes.isEmpty ? "" : "Click a word, and then the note where it starts"
    }

    private var lines: some View {
        ScrollViewReader { list in
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 8) {
                    ForEach(desk.page) { line in
                        if line.kind == .heading {
                            Text(line.text).font(.look(.title)).foregroundStyle(Look.soft)
                                .padding(.top, 12)
                        } else {
                            PageLine(desk: desk, line: line)
                        }
                    }
                }
            }
            .onAppear { list.scrollTo(desk.line?.id, anchor: .center) }
            .onChange(of: desk.line?.id) { _, line in
                // Whoever works on a word sees its line already.
                guard desk.pickedWord == nil else { return }
                withAnimation { list.scrollTo(line, anchor: .center) }
            }
        }
    }
}

/// Says how it works, until there are lyrics.
private struct LyricsHints: View {
    var body: some View {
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
    var isLarge = false

    var body: some View {
        TextEditor(text: $desk.text, selection: $desk.selection)
            .font(.look(isLarge ? .title : .body))
            .lineSpacing(isLarge ? 6 : 3)
            .scrollContentBackground(.hidden)
            .padding(.vertical, isLarge ? 14 : 8)
            .padding(.horizontal, isLarge ? 12 : 6)
            .background(Look.ground, in: .rect(cornerRadius: Look.Radius.medium))
            .accessibilityLabel("Lyrics")
    }
}

/// The line that you work on, in the tab.
private struct LineView: View {
    let desk: LyricsDesk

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
                    ReleaseButton(desk: desk, height: .small)
                    Button("Listen") { desk.listen(to: line) }
                        .fixedSize()
                        .help("Plays from the bar where this line starts")
                    TapButton(desk: desk, height: .small)
                    Button("Enlarge") { desk.isLarge = true }
                        .fixedSize()
                        .help("Shows the whole text, and all lines with their notes")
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
                    NoteRoll(desk: desk, line: line)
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
}

/// A line in the large view.
private struct PageLine: View {
    let desk: LyricsDesk
    let line: Song.Line

    var body: some View {
        let isHere = desk.line?.id == line.id
        HStack(spacing: 12) {
            Button {
                desk.listen(to: line)
            } label: {
                VStack(spacing: 2) {
                    Image(systemName: "play.fill").font(.look(.caption))
                    Text(line.beat.map { "\(Int($0 / 4) + 1)" } ?? "–")
                        .font(.look(.small, isStrong: true)).monospacedDigit()
                }
                .foregroundStyle(line.isGuess ? Look.soft : Look.ink)
                .frame(width: 44, height: 44)
                .contentShape(.rect)
            }
            .buttonStyle(.plain)
            .help("Plays from the bar where this line starts")
            .accessibilityLabel("Listen to \(line.text)")
            if !desk.hasNotes(line) {
                Text(line.text).font(.look(.title)).lineLimit(2)
                    .frame(maxWidth: .infinity, minHeight: 44, alignment: .leading)
                    .contentShape(.rect)
                    .onTapGesture { desk.choose(line: line.id) }
            } else {
                NoteRoll(desk: desk, line: line).frame(height: 128)
            }
        }
        .padding(.trailing, 8)
        .background(isHere ? Look.raised : Look.ground, in: .rect(cornerRadius: Look.Radius.medium))
        .overlay {
            RoundedRectangle(cornerRadius: Look.Radius.medium)
                .strokeBorder(isHere && desk.isTapping ? Look.ink : .clear, lineWidth: 2)
        }
    }
}

private struct TapButton: View {
    let desk: LyricsDesk
    var height = Look.Height.large

    var body: some View {
        Button("Tap") { desk.toggleTapping() }
            .buttonStyle(BigButton(desk.isTapping ? .filled : .normal, height: height))
            .fixedSize()
            .help("Play the song, and press Return whenever a line starts")
            .accessibilityAddTraits(desk.isTapping ? .isSelected : [])
    }
}

/// Only there for a word that somebody put somewhere.
private struct ReleaseButton: View {
    let desk: LyricsDesk
    var height = Look.Height.large

    var body: some View {
        if let word = desk.pickedWord, let line = desk.line, line.words.indices.contains(word),
            line.words[word].isSet
        {
            Button("Match again") { desk.releaseWord() }
                .buttonStyle(BigButton(height: height))
                .fixedSize()
                .help("Lets bonebox find the note of this word (Backspace)")
        }
    }
}

/// The notes of a line, with each word below the note where it starts.
private struct NoteRoll: View {
    let desk: LyricsDesk
    let line: Song.Line

    private static let wordRow = 28.0

    var body: some View {
        GeometryReader { space in roll(in: space.size) }
    }

    private func roll(in size: CGSize) -> some View {
        let beats = desk.beats(of: line)
        let notes = desk.notes(of: line)
        let perBeat = size.width / (beats.upperBound - beats.lowerBound)
        let (low, high) = (notes.map(\.pitch).min() ?? 60, notes.map(\.pitch).max() ?? 60)
        let rows = rows(perBeat: perBeat)
        let room = size.height - Self.wordRow * Double(rows) - 28
        let step = min(room / Double(max(high - low, 1)), 14)
        func x(_ beat: Double) -> Double { (beat - beats.lowerBound) * perBeat }
        return ZStack(alignment: .topLeading) {
            ForEach(Array(notes.enumerated()), id: \.offset) { _, note in
                Button {
                    desk.putWord(at: note.beat, in: line)
                } label: {
                    RoundedRectangle(cornerRadius: Look.Radius.small)
                        .fill(Look.color(of: .voice))
                        .frame(
                            width: max(note.beats * perBeat - 2, 8), height: min(max(step, 6), 12)
                        )
                        // Easier to hit than it looks.
                        .padding(.vertical, 8)
                        .contentShape(.rect)
                }
                .buttonStyle(.plain)
                .help("Puts the word that you clicked here")
                .accessibilityLabel("Note \(note.name) in bar \(Int(note.beat / 4) + 1)")
                .offset(x: x(note.beat), y: Double(high - note.pitch) * step)
            }
            words(x: x, rows: rows)
                .offset(y: size.height - Self.wordRow * Double(rows) - 4)
        }
        .frame(width: size.width, height: size.height, alignment: .topLeading)
        .clipped()
    }

    /// If a word has no room before the next one, every second word goes to a row below.
    private func rows(perBeat: Double) -> Int {
        let places = line.wordPlaces
        let isTight = zip(line.words, zip(places, places.dropFirst())).contains { word, place in
            // A letter needs about this much.
            Double(word.text.count) * 8.5 + 14 > (place.1 - place.0) * perBeat
        }
        return isTight ? 2 : 1
    }

    /// Words without a note stand between their neighbours.
    private func words(x: @escaping (Double) -> Double, rows: Int) -> some View {
        let places = line.wordPlaces
        return ZStack(alignment: .topLeading) {
            ForEach(Array(line.words.enumerated()), id: \.offset) { index, word in
                let next = index + rows
                let width = next < places.count ? x(places[next]) - x(places[index]) - 2 : 300
                let isPicked = desk.isPicked(index, in: line)
                Button {
                    desk.pick(index, in: line)
                } label: {
                    Text(word.text)
                        .font(.look(.body, isStrong: true))
                        .foregroundStyle(word.beat == nil ? Look.soft : Look.ink)
                        .underline(word.isSet)
                        .lineLimit(1)
                        .padding(.horizontal, 5)
                        .frame(minWidth: 18, maxHeight: .infinity, alignment: .leading)
                        .background(
                            isPicked ? Look.line : Look.raised,
                            in: .rect(cornerRadius: Look.Radius.small)
                        )
                        .overlay {
                            RoundedRectangle(cornerRadius: Look.Radius.small)
                                .strokeBorder(isPicked ? Look.ink : Look.line)
                        }
                        .contentShape(.rect)
                }
                .buttonStyle(.plain)
                .frame(maxWidth: max(width, 18), alignment: .leading)
                .frame(height: Self.wordRow - 3)
                .help(help(for: word))
                .offset(x: x(places[index]), y: Double(index % rows) * Self.wordRow)
            }
        }
    }

    private func help(for word: Song.Word) -> String {
        let move = "Click it, and then a note. Left and Right move it by one note."
        if word.beat == nil { return "\(word.text): no note yet. \(move)" }
        return word.isSet ? "\(word.text): you put it here. \(move)" : "\(word.text): \(move)"
    }
}
