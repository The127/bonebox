import AppKit
import Observation

/// What you do in the piano roll: the notes that you selected, and the ones that you drag right
/// now. The song only changes when you let go, so every drag is one step to undo.
@MainActor
@Observable
final class PianoRollDesk {
    var isOpen = false {
        didSet { if !isOpen { leave() } }
    }
    var grid: RollGrid {
        didSet { UserDefaults.standard.set(grid.rawValue, forKey: Self.gridKey) }
    }
    /// Whether the notes of the other tracks are in the background.
    var showsOtherTracks: Bool {
        didSet { UserDefaults.standard.set(showsOtherTracks, forKey: Self.othersKey) }
    }
    var pointsPerBeat = 90.0
    private var selection: Set<RollNote.Spot> = []
    private var drag: Drag?
    /// What is below the pointer. The line at the bottom says what you can do with it.
    private(set) var pointed = Pointed.nothing
    /// Whether a drag on empty space selects notes, and doesn't add one. Shift does the same.
    var selects = false
    private var copied: [RollNote] = []
    /// The notes of the last paste, or the copied ones before the first.
    @ObservationIgnored private var pasted: [RollNote] = []
    /// Where the playhead was then.
    @ObservationIgnored private var barBeforePaste: Int?
    /// Where the view has to go, because something new may be out of sight.
    @ObservationIgnored var beatToShow: Double?

    @ObservationIgnored private unowned let model: AppModel
    /// A new note gets the length and the velocity of the last one that you touched.
    @ObservationIgnored private var lastLength = 1.0
    @ObservationIgnored private var lastStrength = 0.8
    @ObservationIgnored private var heardPitch: Int?
    @ObservationIgnored private var silence: Task<Void, Never>?

    private static let gridKey = "pianoRollGrid"
    private static let othersKey = "pianoRollShowsOtherTracks"
    /// The studio doesn't take a shorter note, in beats.
    private static let shortest = 0.05
    /// How far an arrow key moves a note without a grid, in beats.
    private static let smallStep = 1.0 / 32

    /// Each of these has a pointer and a sentence of its own.
    enum Pointed: Equatable {
        case nothing
        /// Empty space, where a click adds a note or draws a frame.
        case space, frame
        case note, noteToCopy, noteToToggle, noteEnd
        case other(track: Int, name: String)
        case velocity, bars, piano
    }

    private struct Drag {
        /// The notes as they are in the song. Without any, the drag adds new ones.
        var before: [RollNote]
        var after: [RollNote]
        /// The one below the pointer.
        var grabbed: RollNote
        var copies = false
    }

    init(model: AppModel) {
        self.model = model
        let saved = UserDefaults.standard
        grid = saved.string(forKey: Self.gridKey).flatMap(RollGrid.init) ?? .sixteenth
        showsOtherTracks = saved.object(forKey: Self.othersKey) as? Bool ?? true
    }

    // What you see.

    /// The notes of the song, without what you drag.
    private var songNotes: [RollNote] {
        (model.notes(of: model.track)?.notes ?? []).map(RollNote.init)
    }

    /// All notes, and the dragged ones where they would land.
    var notes: [RollNote] {
        guard let drag else { return songNotes }
        let hidden = Set(drag.copies ? [] : drag.before.map(\.spot))
        return songNotes.filter { !hidden.contains($0.spot) } + drag.after
    }

    var selected: [RollNote] {
        drag?.after ?? songNotes.filter { selection.contains($0.spot) }
    }

    func isSelected(_ note: RollNote) -> Bool { selection.contains(note.spot) }

    /// The notes that lie behind the ones you edit.
    var otherNotes: [(track: Status.Track, notes: [RollNote])] {
        guard showsOtherTracks, let status = model.status else { return [] }
        return status.tracks.filter { $0.id != status.activeTrack }.compactMap { track in
            model.notes(of: track).map { (track, $0.notes.map(RollNote.init)) }
        }
    }

    var isDragging: Bool { drag != nil }

    var canCopy: Bool { !selected.isEmpty }
    var canPaste: Bool { !copied.isEmpty }

    /// What you have selected.
    var summary: String? {
        let notes = selected
        if let note = notes.first, notes.count == 1 {
            return "\(note.name), bar \(note.place), velocity \(note.velocity)"
        }
        return notes.isEmpty ? nil : "\(notes.count) notes"
    }

    /// What you can do where you point.
    var hint: String {
        switch pointed {
        case .nothing: selects ? "Drag a frame around notes" : "Click in the grid to add a note"
        case .space where selected.count > 1: "Click to end the selection"
        case .space: "Click to add a note, and drag to make it longer"
        case .frame: "Drag a frame around the notes that you want"
        case .note: "Drag to move, right-click for more"
        case .noteToCopy: "Drag to copy"
        case .noteToToggle: "Click to add it to the selection, or to take it out"
        case .noteEnd: "Drag to change the length"
        case .other(_, let name): "\(name): double right-click to edit its notes"
        case .velocity: "Drag up or down to change the velocity"
        case .bars: "Click to move the playhead here"
        case .piano: "Click to hear a note"
        }
    }

    /// Only a real change, because the line at the bottom is drawn again each time.
    func point(at new: Pointed) {
        if pointed != new { pointed = new }
    }

    // Selecting.

    func select(_ note: RollNote) { selection = [note.spot] }

    func toggle(_ note: RollNote) { selection.formSymmetricDifference([note.spot]) }

    func select(_ notes: [RollNote], andKeep kept: [RollNote]) {
        selection = Set((notes + kept).map(\.spot))
    }

    func selectAll() { selection = Set(songNotes.map(\.spot)) }

    /// Esc ends the drag first, and then the selection. Returns `false` if there is neither.
    func stepBack() -> Bool {
        if drag != nil {
            drag = nil
            hear(nil)
            return true
        }
        if !selected.isEmpty {
            selection = []
            return true
        }
        defer { selects = false }
        return selects
    }

    private func leave() {
        trackChanged()
        selects = false
        hear(nil)
    }

    /// What you selected belongs to the track before.
    func trackChanged() {
        (drag, selection, pointed) = (nil, [], .nothing)
    }

    // The other tracks.

    /// Goes to the track of a note in the background, with this note selected.
    func open(_ note: RollNote, on track: Status.Track) {
        hear(nil)
        model.select(track: track.id)
        select(note)
        (lastLength, lastStrength) = (note.length, note.strength)
    }

    private func goToTrack(by rows: Int) {
        let tracks = model.players
        guard let row = tracks.firstIndex(where: { $0.id == model.track?.id }),
            tracks.indices.contains(row + rows)
        else { return }
        model.select(track: tracks[row + rows].id)
    }

    // Dragging.

    /// The note that a click would add.
    func newNote(at beat: Double, pitch: Int) -> RollNote {
        let start = max(grid.step.map { (beat / $0 + 1e-6).rounded(.down) * $0 } ?? beat, 0)
        return RollNote(pitch: pitch, beat: start, length: lastLength, strength: lastStrength)
    }

    func startAdding(at beat: Double, pitch: Int) {
        let note = newNote(at: beat, pitch: pitch)
        drag = Drag(before: [], after: [note], grabbed: note)
        selection = [note.spot]
        hear(pitch, strength: note.strength)
    }

    /// Pulls the end of a new note to the pointer.
    func adding(to beat: Double, snaps: Bool) {
        guard var note = drag?.grabbed else { return }
        let step = snaps ? grid.step : nil
        let end = step.map { max((beat / $0).rounded(.up) * $0, note.beat + $0) } ?? beat
        note.length = max(end - note.beat, Self.shortest)
        show([note])
    }

    func startMoving(_ note: RollNote, copies: Bool) {
        drag = Drag(before: selected, after: selected, grabbed: note, copies: copies)
        hear(note.pitch, strength: note.strength)
    }

    /// The grabbed note lands on the grid, and the others keep their distance to it.
    func moving(by beats: Double, steps: Int, snaps: Bool) {
        guard let drag else { return }
        let first = drag.before.map(\.beat).min() ?? 0
        let pitches = drag.before.map(\.pitch)
        let distance = max(snapped(beats, of: drag.grabbed.beat, snaps: snaps), -first)
        let most = 127 - (pitches.max() ?? 127)
        let steps = min(max(steps, -(pitches.min() ?? 0)), most)
        show(
            drag.before.map {
                var note = $0
                note.beat += distance
                note.pitch += steps
                return note
            })
        hear(drag.grabbed.pitch + steps, strength: drag.grabbed.strength)
    }

    /// A note that isn't on the grid stays where it is in time if you only move it up or down.
    private func snapped(_ beats: Double, of place: Double, snaps: Bool) -> Double {
        guard snaps, let step = grid.step else { return beats }
        return abs(beats) < step / 2 ? 0 : ((place + beats) / step).rounded() * step - place
    }

    func startResizing(_ note: RollNote) {
        drag = Drag(before: selected, after: selected, grabbed: note)
    }

    func resizing(by beats: Double, snaps: Bool) {
        guard let drag else { return }
        let (start, end) = (drag.grabbed.beat, drag.grabbed.end)
        var distance = beats
        if snaps, let step = grid.step {
            let line = ((end + beats) / step).rounded() * step
            // At least up to the next line, so that a note never disappears.
            distance = max(line, ((start / step + 1e-6).rounded(.down) + 1) * step) - end
        }
        show(
            drag.before.map {
                var note = $0
                note.length = max(note.length + distance, Self.shortest)
                return note
            })
    }

    /// For the velocity. The notes don't have to be selected.
    func startChanging(_ notes: [RollNote]) {
        guard let first = notes.first else { return }
        drag = Drag(before: notes, after: notes, grabbed: first)
    }

    func louder(by strength: Double) {
        guard let drag else { return }
        show(
            drag.before.map {
                var note = $0
                note.strength = RollNote.strength(note.strength + strength)
                return note
            })
    }

    /// Paints the velocity of the notes that the pointer touches, one after the other.
    func paint(_ strength: Double, on note: RollNote) {
        var drag = drag ?? Drag(before: [], after: [], grabbed: note)
        var painted = note
        painted.strength = RollNote.strength(strength)
        if let index = drag.after.firstIndex(where: { $0.spot == note.spot }) {
            drag.after[index] = painted
        } else {
            drag.before.append(note)
            drag.after.append(painted)
        }
        self.drag = drag
    }

    /// A click on a note changes nothing, but the next new note will be like it.
    func touched() {
        hear(nil)
        if let drag { (lastLength, lastStrength) = (drag.grabbed.length, drag.grabbed.strength) }
        drag = nil
    }

    /// The song gets what you see.
    func letGo() {
        hear(nil)
        guard let drag else { return }
        let wasSelected = drag.before.isEmpty || drag.before.contains { isSelected($0) }
        // The song has them before the drag ends, so nothing flickers.
        if drag.after != drag.before || drag.copies {
            change(drag.copies ? [] : drag.before, to: drag.after, selects: wasSelected)
        }
        let grabbed = drag.before.firstIndex { $0.spot == drag.grabbed.spot } ?? 0
        if drag.after.indices.contains(grabbed) {
            (lastLength, lastStrength) = (drag.after[grabbed].length, drag.after[grabbed].strength)
        }
        self.drag = nil
    }

    private func show(_ notes: [RollNote]) {
        drag?.after = notes
        selection = Set(notes.map(\.spot))
    }

    // What the keys do.

    func remove() {
        change(selected, to: [])
    }

    /// Moves the selected notes to the next line of the grid, or by half steps.
    func nudge(_ direction: Int, steps: Int = 0) {
        let notes = selected
        guard let first = notes.first else { return }
        let step = grid.step ?? Self.smallStep
        let here = first.beat / step
        let line =
            direction > 0
            ? (here + 1e-6).rounded(.down) + 1 : (here - 1e-6).rounded(.up) - 1
        let distance = direction == 0 ? 0 : line * step - first.beat
        let moved = notes.map {
            var note = $0
            note.beat += distance
            note.pitch += steps
            return note
        }
        guard moved.allSatisfy({ $0.beat > -1e-6 && (0...127).contains($0.pitch) }) else { return }
        change(
            notes,
            to: moved.map {
                var note = $0
                note.beat = max(note.beat, 0)
                return note
            })
        if steps != 0, let first = moved.first { hearShortly(first) }
    }

    func stretch(_ direction: Int) {
        let step = Double(direction) * (grid.step ?? Self.smallStep)
        let notes = selected
        guard notes.allSatisfy({ $0.length + step >= Self.shortest }) else { return }
        change(
            notes,
            to: notes.map {
                var note = $0
                note.length += step
                return note
            })
    }

    /// Returns `false` if nothing is selected.
    @discardableResult func copy() -> Bool {
        guard !selected.isEmpty else { return false }
        copied = selected
        pasted = copied
        barBeforePaste = model.status?.playheadBar
        return true
    }

    /// Puts the notes right behind the copied ones, and the next time behind those. If you moved
    /// the playhead since then, they go into its bar, at the same place in the bar.
    func paste() {
        guard let first = copied.map(\.beat).min(), let bar = model.status?.playheadBar else {
            return
        }
        let start =
            bar == barBeforePaste
            ? (pasted.map(\.beat).min() ?? first) + length(of: pasted)
            : Double(bar * 4) + first - (first / 4).rounded(.down) * 4
        paste(from: start)
    }

    /// Puts the first of the notes where a click would add one.
    func paste(at beat: Double) {
        paste(from: newNote(at: beat, pitch: 60).beat)
    }

    private func paste(from start: Double) {
        guard let first = copied.map(\.beat).min() else { return }
        add(copied, later: start - first)
        pasted = selected
        barBeforePaste = model.status?.playheadBar
    }

    /// The next paste goes to the playhead, also if it was in this bar already.
    func pasteAtPlayhead() { barBeforePaste = nil }

    /// Repeats the notes right behind them.
    func duplicate() { add(selected, later: length(of: selected)) }

    /// How far some notes have to move to go on right behind themselves. A bit of rest at the end
    /// counts too, so that a short note on each beat stays on the beat.
    private func length(of notes: [RollNote]) -> Double {
        guard let first = notes.map(\.beat).min(), let last = notes.map(\.end).max() else {
            return 0
        }
        let isTriplet = grid == .eighthTriplet || grid == .sixteenthTriplet
        let short = isTriplet ? [1.0 / 6, 1.0 / 3] : [1.0 / 4, 1.0 / 2]
        if let length = short.first(where: { last - first <= $0 + 1e-6 }) { return length }
        func length(in unit: Double) -> Double {
            let end = (last / unit - 1e-6).rounded(.up) * unit
            return end - (first / unit + 1e-6).rounded(.down) * unit
        }
        return length(in: 1) < 4 ? length(in: 1) : length(in: 4)
    }

    /// Cuts every selected note in two, so that quarter notes become 8th notes.
    func split() {
        let notes = selected
        guard notes.allSatisfy({ $0.length / 2 >= Self.shortest }) else { return }
        change(
            notes,
            to: notes.flatMap { note in
                var (one, two) = (note, note)
                one.length /= 2
                two.length = one.length
                two.beat += one.length
                return [one, two]
            })
    }

    private func add(_ notes: [RollNote], later beats: Double) {
        beatToShow = notes.map(\.beat).min().map { $0 + beats }
        change(
            [],
            to: notes.map {
                var note = $0
                note.beat += beats
                return note
            })
    }

    /// Moves the selected notes to the grid, or all if none is selected.
    func quantize(strength: Double) {
        guard let track = model.track, let step = grid.step else { return }
        let notes = selected.isEmpty ? songNotes : selected
        let others = Set(songNotes.map(\.spot)).subtracting(notes.map(\.spot))
        let hadSelection = !selected.isEmpty
        guard !notes.isEmpty else { return }
        model.send(.quantizeNotes(track: track.id, notes, grid: step, strength: strength))
        selection = hadSelection ? Set(songNotes.map(\.spot)).subtracting(others) : []
    }

    private func change(_ before: [RollNote], to after: [RollNote], selects: Bool = true) {
        guard let track = model.track, !(before.isEmpty && after.isEmpty) else { return }
        model.send(.editNotes(track: track.id, remove: before, add: after))
        if selects { selection = Set(after.map(\.spot)) }
    }

    /// Takes the keys that change notes. All others keep their meaning.
    func take(_ event: NSEvent) -> Bool {
        let modifiers = event.modifierFlags.intersection([.command, .shift, .option, .control])
        let hasSelection = !selected.isEmpty
        if modifiers == .command {
            switch event.charactersIgnoringModifiers {
            case "a": if !isDragging { selectAll() }
            case "c": copy()
            case "x": if !isDragging, copy() { remove() }
            case "v": if !isDragging { paste() }
            case "d": if !isDragging { duplicate() }
            default: return false
            }
            return true
        }
        let isShifted = modifiers == .shift
        guard modifiers.isEmpty || isShifted else { return false }
        let (delete, forwardDelete): (UInt16, UInt16) = (51, 117)
        let (left, right, down, up): (UInt16, UInt16, UInt16, UInt16) = (123, 124, 125, 126)
        switch event.keyCode {
        case delete, forwardDelete: if !isDragging { remove() }
        // Without a selection, these move the playhead.
        case left where hasSelection, right where hasSelection:
            let direction = event.keyCode == right ? 1 : -1
            if isDragging { break }
            if isShifted { stretch(direction) } else { nudge(direction) }
        case up, down:
            let direction = event.keyCode == up ? 1 : -1
            if isDragging { break }
            if hasSelection {
                nudge(0, steps: direction * (isShifted ? 12 : 1))
            } else if !isShifted {
                goToTrack(by: -direction)
            }
        default:
            guard event.charactersIgnoringModifiers == "q", !event.isARepeat else { return false }
            if !isDragging { quantize(strength: 1) }
        }
        return true
    }

    // Hearing.

    /// Lets a note sound until there is another one or none.
    func hear(_ pitch: Int?, strength: Double = 0.8) {
        silence?.cancel()
        guard pitch != heardPitch else { return }
        if let heardPitch { model.send(.releaseKey(pitch: heardPitch)) }
        heardPitch = nil
        // Without a sound card you can still edit.
        guard let pitch, let track = model.track, model.status?.connected != nil else { return }
        model.send(.pressKey(track: track.id, pitch: pitch, strength: strength))
        heardPitch = pitch
    }

    private func hearShortly(_ note: RollNote) {
        hear(note.pitch, strength: note.strength)
        silence = Task { [weak self] in
            try? await Task.sleep(for: .milliseconds(250))
            if !Task.isCancelled { self?.hear(nil) }
        }
    }
}

/// A note as the piano roll changes it. The studio gets it in the same way.
struct RollNote: Encodable, Equatable {
    /// Tells notes apart, because there is only one at each place.
    struct Spot: Hashable {
        let pitch: Int
        private let place: Int

        init(pitch: Int, beat: Double) {
            (self.pitch, place) = (pitch, Int((beat * 1_000).rounded()))
        }
    }

    var pitch: Int
    /// From the start of the song.
    var beat: Double
    /// In beats.
    var length: Double
    /// Above 0 and up to 1.
    var strength: Double

    var spot: Spot { Spot(pitch: pitch, beat: beat) }
    var end: Double { beat + length }
    var velocity: Int { max(Int((strength * 127).rounded()), 1) }
    var name: String { Self.name(of: pitch) }

    /// The bar and the beat, like "5.3".
    var place: String {
        "\(Int(beat / 4) + 1).\(Int(beat.truncatingRemainder(dividingBy: 4)) + 1)"
    }

    static func name(of pitch: Int) -> String {
        let names = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"]
        return "\(names[pitch % 12])\(pitch / 12 - 1)"
    }

    /// The nearest one that MIDI has.
    static func strength(_ value: Double) -> Double {
        (min(max(value, 1.0 / 127), 1) * 127).rounded() / 127
    }
}

extension RollNote {
    init(_ note: Notes.Note) {
        self.init(
            pitch: note.pitch, beat: note.beat, length: note.beats, strength: note.strength)
    }
}

/// The lines where notes land.
enum RollGrid: String, CaseIterable {
    case quarter = "1/4"
    case eighth = "1/8"
    case sixteenth = "1/16"
    case eighthTriplet = "1/8T"
    case sixteenthTriplet = "1/16T"
    case off = "Off"

    /// In beats.
    var step: Double? {
        switch self {
        case .quarter: 1
        case .eighth: 1.0 / 2
        case .sixteenth: 1.0 / 4
        case .eighthTriplet: 1.0 / 3
        case .sixteenthTriplet: 1.0 / 6
        case .off: nil
        }
    }
}
