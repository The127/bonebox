import AppKit
import Observation
import SwiftUI

/// What you do with the lyrics of the track that is open: the text that you type, and the line
/// whose words you put on notes.
@MainActor
@Observable
final class LyricsDesk {
    /// What is in the text field. It saves itself.
    var text = "" {
        didSet { saveSoon() }
    }
    /// Where the cursor is in it.
    var selection: TextSelection? {
        didSet { showLineOfCursor() }
    }
    /// The index of a word in the line that you see.
    private(set) var pickedWord: Int? {
        // The arrow keys belong to the word now, and not to the text.
        didSet { if pickedWord != nil { Typing.end() } }
    }
    private(set) var isTapping = false
    /// Whether the lyrics have the whole window.
    var isLarge = false
    /// The line that is sung now. It only changes with the line, so that not everything is drawn
    /// again on every beat.
    private(set) var lineAtPlayhead: Int?
    private var chosenLine: Int?

    @ObservationIgnored private unowned let model: AppModel
    /// What was typed when the song had the same words the last time.
    @ObservationIgnored private var savedText = ""
    /// Whose text it is.
    @ObservationIgnored private var track: Int?
    @ObservationIgnored private var saving: Task<Void, Never>?

    init(model: AppModel) { self.model = model }

    /// All lines, also headings and empty ones.
    private var all: [Song.Line] { model.song.lyrics(of: track) }
    var sungLines: [Song.Line] { all.filter { $0.kind == .sung } }
    var notes: [Notes.Note] { model.notes.tracks.first { $0.id == track }?.notes ?? [] }

    /// The line whose notes you see. It follows the song, unless you work on a word.
    var line: Song.Line? {
        let isFollowing = model.activity == .playing && pickedWord == nil
        let wanted = isTapping || !isFollowing ? chosenLine ?? lineAtPlayhead : lineAtPlayhead
        return sungLines.first { $0.id == wanted } ?? sungLines.first
    }

    // The text.

    /// After everything that may have changed the song or the track.
    func songChanged(track current: Int?) {
        if current != track {
            stop()
            (track, chosenLine) = (current, nil)
            load()
        } else if text == savedText, !Self.isSame(text, songText) {
            // Undo and AI tools change the lyrics too. What you typed since then wins.
            load()
        }
    }

    func heard(beat: Double) {
        let line = all.last { $0.kind == .sung && ($0.beat ?? .infinity) <= beat }?.id
        if line != lineAtPlayhead { lineAtPlayhead = line }
    }

    private func load() {
        savedText = songText
        text = savedText
    }

    private var songText: String {
        all.map { $0.kind == .heading ? "[\($0.text)]" : $0.text }.joined(separator: "\n")
    }

    /// Nothing that you typed gets lost if the app crashes, but not every letter is a step to
    /// undo.
    private func saveSoon() {
        saving?.cancel()
        guard text != savedText else { return }
        saving = Task { [weak self] in
            try? await Task.sleep(for: .seconds(1))
            if !Task.isCancelled { self?.save() }
        }
    }

    func save() {
        saving?.cancel()
        guard let track, text != savedText else { return }
        // Before sending, because the song doesn't keep an empty line at the end, and the text
        // must not change while you type.
        savedText = text
        model.send(.setLyrics(track: track, text))
    }

    /// Whether the song would save both as the same words.
    private static func isSame(_ one: String, _ other: String) -> Bool {
        func lines(_ text: String) -> [String] {
            var lines = text.split(separator: "\n", omittingEmptySubsequences: false).map {
                let line = $0.trimmingCharacters(in: .whitespaces)
                guard line.hasPrefix("["), line.hasSuffix("]"), line.count > 1 else {
                    return String($0)
                }
                return "[\(line.dropFirst().dropLast().trimmingCharacters(in: .whitespaces))]"
            }
            while lines.last?.isEmpty == true { lines.removeLast() }
            return lines
        }
        return lines(one) == lines(other)
    }

    private func showLineOfCursor() {
        guard Typing.isActive, !isTapping, case .selection(let range) = selection?.indices,
            range.lowerBound <= text.endIndex
        else { return }
        (chosenLine, pickedWord) = (text[..<range.lowerBound].count { $0 == "\n" }, nil)
    }

    /// The tracks that can have lyrics, for the large view.
    var voices: [Status.Track] {
        model.status?.tracks.filter {
            $0.instrument == .voice || !model.song.lyrics(of: $0.id).isEmpty
        } ?? []
    }

    func isOpen(_ voice: Status.Track) -> Bool { voice.id == track }

    func open(_ voice: Status.Track) { model.select(track: voice.id) }

    /// The whole text with its headings, for the large view.
    var page: [Song.Line] { all.filter { $0.kind != .empty } }

    // The line and its words.

    func choose(line: Int) {
        (chosenLine, pickedWord) = (line, nil)
    }

    func chooseLine(by steps: Int) {
        let lines = sungLines
        guard let now = lines.firstIndex(where: { $0.id == line?.id }),
            lines.indices.contains(now + steps)
        else { return }
        choose(line: lines[now + steps].id)
    }

    func listen(to line: Song.Line) {
        choose(line: line.id)
        // A bit before, because many lines start before their bar.
        model.send(.setPlayhead(bar: Int(max((line.beat ?? 0) - 1, 0) / 4)))
        model.send(.play)
    }

    /// The bars around a line.
    func beats(of line: Song.Line) -> ClosedRange<Double> {
        line.beats(before: sungLines.first { $0.id > line.id })
    }

    func notes(of line: Song.Line) -> [Notes.Note] {
        guard line.beat != nil else { return [] }
        let beats = beats(of: line)
        return notes.filter { beats.contains($0.beat) }
    }

    /// Whether there are notes before the next line starts.
    func hasNotes(_ line: Song.Line) -> Bool {
        let end = sungLines.first { $0.id > line.id }?.beat ?? .infinity
        return line.words.contains { $0.beat != nil } || notes(of: line).contains { $0.beat < end }
    }

    /// Puts the picked word on a note, if it's in this line.
    func putWord(at beat: Double, in line: Song.Line) {
        guard let track, let pickedWord, self.line?.id == line.id else { return }
        model.send(.putWord(track: track, line: line.id, word: pickedWord, beat: beat))
    }

    func isPicked(_ word: Int, in line: Song.Line) -> Bool {
        pickedWord == word && self.line?.id == line.id
    }

    /// A second click lets it go.
    func pick(_ word: Int, in line: Song.Line) {
        let isPicked = isPicked(word, in: line)
        choose(line: line.id)
        if !isPicked { pickedWord = word }
    }

    private func moveWord(by notes: Int) {
        guard let track, let line, let pickedWord else { return }
        choose(line: line.id)
        self.pickedWord = pickedWord
        model.send(.moveWord(track: track, line: line.id, word: pickedWord, notes: notes))
    }

    func releaseWord() {
        guard let track, let line, let pickedWord else { return }
        model.send(.releaseWord(track: track, line: line.id, word: pickedWord))
    }

    // Tapping.

    /// Starts with the line that you see.
    func toggleTapping() {
        if isTapping {
            stop()
            return
        }
        save()
        Typing.end()
        chosenLine = line?.id
        (isTapping, pickedWord) = (true, nil)
    }

    private func tap() {
        guard let track, let line else { return }
        model.send(.startLyric(track: track, line: line.id))
        if line.id == sungLines.last?.id { stop() } else { chooseLine(by: 1) }
    }

    private func untap() {
        chooseLine(by: -1)
        guard let track, let line else { return }
        model.send(.releaseWord(track: track, line: line.id, word: 0))
    }

    /// Returns `false` if there is nothing to stop.
    @discardableResult func stop() -> Bool {
        let isBusy = isTapping || pickedWord != nil
        (isTapping, pickedWord) = (false, nil)
        return isBusy
    }

    /// Handles a key while the lyrics are open and nobody types.
    func take(key: UInt16) -> Bool {
        let (enter, delete): (UInt16, UInt16) = (36, 51)
        let (left, right): (UInt16, UInt16) = (123, 124)
        switch key {
        case enter where isTapping: tap()
        case delete where isTapping: untap()
        case left where pickedWord != nil: moveWord(by: -1)
        case right where pickedWord != nil: moveWord(by: 1)
        case delete where pickedWord != nil: releaseWord()
        default: return false
        }
        return true
    }
}
