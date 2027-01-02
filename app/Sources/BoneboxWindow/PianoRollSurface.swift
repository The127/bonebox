import AppKit
import BoneboxLook
import SwiftUI

/// The roll itself. It's made with AppKit, because it needs the exact place of the pointer, zooms
/// where the pointer is, and only draws the part of the song that you see.
struct PianoRollSurface: NSViewRepresentable {
    let model: AppModel

    func makeNSView(context: Context) -> PianoRollSurfaceView {
        PianoRollSurfaceView(model: model)
    }

    func updateNSView(_ view: PianoRollSurfaceView, context: Context) {
        // Reading these makes SwiftUI call this again when one of them changes.
        let desk = model.pianoRoll
        _ = (model.beat, model.activity, model.follows, model.song.markers)
        _ = (model.status?.loopBars, model.status?.playheadBar, model.status?.activeTrack)
        _ = (desk.notes, desk.selected, desk.grid, desk.showsOtherTracks, desk.pointsPerBeat)
        _ = (desk.pointed, desk.selects)
        view.refresh()
    }
}

/// Puts the piano, the bar numbers and the velocity around the notes, and keeps them together.
final class PianoRollSurfaceView: NSView {
    static let laneHeight = 84.0
    static let rulerHeight = 30.0
    static let keysWidth = 72.0
    static let rowHeight = 18.0
    private static let pointsPerBeat = 12.0...480.0

    let model: AppModel
    var desk: PianoRollDesk { model.pianoRoll }

    let scroller = NSScrollView()
    private let roll = FlippedView()
    private lazy var notes = RollNotesView(surface: self)
    private lazy var keys = RollKeysView(surface: self)
    private lazy var ruler = RollRulerView(surface: self)
    private lazy var lane = RollVelocityView(surface: self)
    private lazy var playhead = PlayheadView(
        model: model, movesTimeline: true, startsAtPlayhead: false
    ) { [unowned self] in desk.pointsPerBeat }
    private var scrollWatcher: (any NSObjectProtocol)?
    private var modifierWatcher: Any?
    /// The keys that are held, because they change what a drag does.
    private(set) var modifiers: NSEvent.ModifierFlags = []
    private var shownTrack: Int?
    /// The row below the pointer.
    var pointedPitch: Int? {
        didSet { if pointedPitch != oldValue { keys.needsDisplay = true } }
    }

    init(model: AppModel) {
        self.model = model
        super.init(frame: .zero)
        scroller.hasHorizontalScroller = true
        scroller.hasVerticalScroller = true
        scroller.scrollerStyle = .overlay
        scroller.autohidesScrollers = true
        scroller.drawsBackground = false
        scroller.automaticallyAdjustsContentInsets = false
        scroller.documentView = roll
        roll.addSubview(notes)
        roll.addSubview(playhead)
        for view in [scroller, keys, ruler, lane] { addSubview(view) }
        scroller.contentView.postsBoundsChangedNotifications = true
        scrollWatcher = NotificationCenter.default.addObserver(
            forName: NSView.boundsDidChangeNotification, object: scroller.contentView, queue: nil
        ) { [weak self] _ in MainActor.assumeIsolated { self?.followScroller() } }
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("There is no storyboard") }

    isolated deinit {
        if let scrollWatcher { NotificationCenter.default.removeObserver(scrollWatcher) }
        if let modifierWatcher { NSEvent.removeMonitor(modifierWatcher) }
    }

    override func viewDidMoveToWindow() {
        super.viewDidMoveToWindow()
        if let modifierWatcher { NSEvent.removeMonitor(modifierWatcher) }
        modifierWatcher = nil
        guard window != nil else { return }
        modifierWatcher = NSEvent.addLocalMonitorForEvents(matching: .flagsChanged) {
            [weak self] event in
            MainActor.assumeIsolated { self?.modifiersChanged(event) }
            return event
        }
    }

    /// The pointer changes with the key, also while the mouse rests.
    func modifiersChanged(_ event: NSEvent) {
        modifiers = event.modifierFlags
        notes.modifiersChanged()
    }

    override var isFlipped: Bool { true }

    /// The part of the song that you see.
    var visible: CGRect { scroller.contentView.bounds }

    private var bars: Int { max(32, model.songBars + 16) }

    override func layout() {
        super.layout()
        let (left, top) = (Self.keysWidth, Self.rulerHeight)
        let size = CGSize(
            width: max(bounds.width - left, 0),
            height: max(bounds.height - top - Self.laneHeight, 0))
        scroller.frame = CGRect(x: left, y: top, width: size.width, height: size.height)
        keys.frame = CGRect(x: 0, y: top, width: left, height: size.height)
        ruler.frame = CGRect(x: left, y: 0, width: size.width, height: top)
        lane.frame = CGRect(
            x: 0, y: top + size.height, width: bounds.width, height: Self.laneHeight)
        refresh()
    }

    override func draw(_ dirtyRect: NSRect) {
        NSColor(Look.panel).setFill()
        bounds.fill()
    }

    override func viewDidChangeEffectiveAppearance() {
        super.viewDidChangeEffectiveAppearance()
        redraw()
    }

    /// Shows what changed in the song or on the desk.
    func refresh() {
        resizeRoll()
        if shownTrack != model.track?.id, visible.width > 0, visible.height > 0 {
            // Going to another track keeps the bars that you see.
            if shownTrack == nil { goToNotes() } else { showRows() }
            shownTrack = model.track?.id
        }
        if let beat = desk.beatToShow {
            desk.beatToShow = nil
            if x(of: beat) < visible.minX || x(of: beat) > visible.maxX - 40 {
                scroll(to: CGPoint(x: x(of: beat) - visible.width * 0.3, y: visible.minY))
            }
        }
        // Also if nothing scrolled, because the scroll view tells nobody that it has a new size.
        followScroller()
        playhead.wake()
    }

    private func resizeRoll() {
        let size = CGSize(
            width: max(Double(bars * 4) * desk.pointsPerBeat, visible.width),
            height: 128 * Self.rowHeight)
        guard roll.frame.size != size else { return }
        roll.setFrameSize(size)
        playhead.frame = roll.bounds
    }

    private func followScroller() {
        notes.frame = visible
        notes.setBoundsOrigin(visible.origin)
        redraw()
    }

    private func redraw() {
        for view in [notes, keys, ruler, lane] { view.needsDisplay = true }
    }

    // Places.

    func x(of beat: Double) -> Double { beat * desk.pointsPerBeat }

    func beat(at x: Double) -> Double { x / desk.pointsPerBeat }

    func y(of pitch: Int) -> Double { Double(127 - pitch) * Self.rowHeight }

    func pitch(at y: Double) -> Int {
        min(max(127 - Int((y / Self.rowHeight).rounded(.down)), 0), 127)
    }

    func frame(of note: RollNote) -> CGRect {
        CGRect(
            x: x(of: note.beat), y: y(of: note.pitch) + 1,
            width: max(note.length * desk.pointsPerBeat - 1, 4), height: Self.rowHeight - 2)
    }

    /// The lines of the grid in the visible part, and whether they start a bar or a beat.
    func lines() -> [(x: Double, isBar: Bool, isBeat: Bool)] {
        var step = desk.grid.step ?? 1
        // Lines that are too close are only noise.
        if step * desk.pointsPerBeat < 9 { step = 1 }
        if step * desk.pointsPerBeat < 9 { step = 4 }
        let first = Int((beat(at: visible.minX) / step).rounded(.down))
        let last = Int((beat(at: visible.maxX) / step).rounded(.up))
        return (max(first, 0)...max(last, 0)).map { index in
            let beat = Double(index) * step
            func starts(_ unit: Double) -> Bool {
                abs(beat / unit - (beat / unit).rounded()) < 1e-6
            }
            return (x(of: beat), starts(4), starts(1))
        }
    }

    // Moving around.

    /// Shows the notes at the playhead, or the nearest ones if there are none.
    private func goToNotes() {
        let all = desk.notes
        let beats = beat(at: visible.width)
        let here = max(model.beat - beats * 0.3, 0)
        func seen(from start: Double) -> [RollNote] {
            all.filter { $0.end > start && $0.beat < start + beats }
        }
        var start = here
        if seen(from: here).isEmpty,
            let nearest = all.min(by: { abs($0.beat - model.beat) < abs($1.beat - model.beat) })
        {
            start = max((nearest.beat / 4).rounded(.down) * 4 - 1, 0)
        }
        let pitches = seen(from: start).map(\.pitch)
        let middle = ((pitches.min() ?? 60) + (pitches.max() ?? 60)) / 2
        scroll(
            to: CGPoint(
                x: x(of: start), y: y(of: middle) + Self.rowHeight / 2 - visible.height / 2))
    }

    /// Moves up or down if all notes in these bars are out of view.
    private func showRows() {
        let seen = desk.notes.map(frame).filter {
            $0.maxX > visible.minX && $0.minX < visible.maxX
        }
        guard let top = seen.map(\.minY).min(), let bottom = seen.map(\.maxY).max(),
            !seen.contains(where: { $0.intersects(visible) })
        else { return }
        scroll(to: CGPoint(x: visible.minX, y: (top + bottom - visible.height) / 2))
    }

    private func scroll(to point: CGPoint) {
        let clip = scroller.contentView
        clip.setBoundsOrigin(
            CGPoint(
                x: min(max(point.x, 0), max(roll.frame.width - visible.width, 0)),
                y: min(max(point.y, 0), max(roll.frame.height - visible.height, 0))))
        scroller.reflectScrolledClipView(clip)
        stayHere()
    }

    /// If the playhead is out of view now, the view must not run back to it.
    func stayHere() {
        let place = x(of: model.beat)
        if place < visible.minX || place > visible.maxX { model.scrolledByHand() }
    }

    /// What is below the pointer stays there.
    func zoom(by factor: Double, at point: CGPoint) {
        let inView = min(max(point.x - scroller.frame.minX, 0), visible.width)
        let beat = beat(at: visible.minX + inView)
        let (least, most) = (Self.pointsPerBeat.lowerBound, Self.pointsPerBeat.upperBound)
        desk.pointsPerBeat = min(max(desk.pointsPerBeat * factor, least), most)
        resizeRoll()
        scroll(to: CGPoint(x: x(of: beat) - inView, y: visible.minY))
    }

    override func magnify(with event: NSEvent) {
        zoom(by: 1 + event.magnification, at: convert(event.locationInWindow, from: nil))
    }

    /// Also from the piano, the bar numbers and the velocity.
    override func scrollWheel(with event: NSEvent) {
        if zoomed(with: event) { return }
        scroller.scrollWheel(with: event)
    }

    /// For a mouse, which can't pinch.
    func zoomed(with event: NSEvent) -> Bool {
        guard event.modifierFlags.contains(.command) else { return false }
        let speed = event.hasPreciseScrollingDeltas ? 0.005 : 0.05
        zoom(
            by: exp(event.scrollingDeltaY * speed),
            at: convert(event.locationInWindow, from: nil))
        return true
    }
}

private final class FlippedView: NSView {
    override var isFlipped: Bool { true }
}

/// The part that all four areas share.
private class RollArea: NSView {
    unowned let surface: PianoRollSurfaceView
    var desk: PianoRollDesk { surface.desk }
    var model: AppModel { surface.model }

    init(surface: PianoRollSurfaceView) {
        self.surface = surface
        super.init(frame: .zero)
        clipsToBounds = true
        addTrackingArea(
            NSTrackingArea(
                rect: .zero,
                options: [.mouseMoved, .mouseEnteredAndExited, .activeInKeyWindow, .inVisibleRect],
                owner: self))
    }

    /// What the pointer is on here, and how it looks.
    var pointed: (PianoRollDesk.Pointed, NSCursor) { (.nothing, .arrow) }

    override func mouseMoved(with event: NSEvent) {
        let (place, cursor) = pointed
        desk.point(at: place)
        cursor.set()
    }

    override func mouseExited(with event: NSEvent) {
        surface.pointedPitch = nil
        desk.point(at: .nothing)
        NSCursor.arrow.set()
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("There is no storyboard") }

    override var isFlipped: Bool { true }

    var color: NSColor { NSColor(Look.color(of: model.track?.instrument)) }

    func point(of event: NSEvent) -> CGPoint { convert(event.locationInWindow, from: nil) }

    func write(
        _ text: String, at point: CGPoint, color: Color, size: Look.TextSize = .caption,
        isStrong: Bool = false
    ) {
        (text as NSString).draw(
            at: point,
            withAttributes: [
                .font: NSFont.look(size, isStrong: isStrong), .foregroundColor: NSColor(color),
            ])
    }

    static func isBlack(_ pitch: Int) -> Bool { [1, 3, 6, 8, 10].contains(pitch % 12) }
}

/// The notes. A click adds one, and everything else is a drag.
private final class RollNotesView: RollArea {
    private enum Action {
        case add, move, resize
        /// The corner where the drag started, and what was selected before.
        case select(from: CGPoint, kept: [RollNote])
        /// A click on empty space that only lets the selection go.
        case nothing
    }

    private var action = Action.nothing
    private var start = CGPoint.zero
    private var hasMoved = false
    /// The note that you clicked, if it may become the only selected one.
    private var clicked: RollNote?
    private var selectionFrame: CGRect?
    private var pointer: CGPoint?
    /// Where the menu was opened, in beats.
    private var pastePlace = 0.0

    /// How far the pointer has to move before it's a drag, in points.
    private static let slop = 3.0

    override init(surface: PianoRollSurfaceView) {
        super.init(surface: surface)
        setAccessibilityElement(true)
        setAccessibilityRole(.layoutArea)
        setAccessibilityLabel("Piano roll")
    }

    // The pointer.

    private func note(at point: CGPoint) -> RollNote? {
        let row = surface.pitch(at: point.y)
        return desk.notes.last { note in
            guard note.pitch == row else { return false }
            let frame = surface.frame(of: note)
            return point.x >= frame.minX && point.x < frame.maxX
        }
    }

    /// A note of another track, if none of your own is there.
    private func otherNote(at point: CGPoint) -> (note: RollNote, track: Status.Track)? {
        guard note(at: point) == nil else { return nil }
        for (track, notes) in desk.otherNotes.reversed() {
            if let note = notes.last(where: { surface.frame(of: $0).contains(point) }) {
                return (note, track)
            }
        }
        return nil
    }

    private func isAtEnd(_ point: CGPoint, of note: RollNote) -> Bool {
        let frame = surface.frame(of: note)
        return point.x > frame.maxX - min(8, frame.width / 3)
    }

    private func snaps(_ event: NSEvent) -> Bool { !event.modifierFlags.contains(.command) }

    override func mouseMoved(with event: NSEvent) {
        pointer = point(of: event)
        showPointer()
    }

    override func mouseExited(with event: NSEvent) {
        pointer = nil
        super.mouseExited(with: event)
        needsDisplay = true
    }

    func modifiersChanged() {
        if pointer != nil { showPointer() }
    }

    private func showPointer() {
        guard let pointer else { return }
        surface.pointedPitch = surface.pitch(at: pointer.y)
        let (place, cursor) = pointed
        desk.point(at: place)
        cursor.set()
        needsDisplay = true
    }

    override var pointed: (PianoRollDesk.Pointed, NSCursor) {
        guard let pointer else { return (.nothing, .arrow) }
        let isShifted = surface.modifiers.contains(.shift)
        if let note = note(at: pointer) {
            if isShifted { return (.noteToToggle, .pointingHand) }
            if isAtEnd(pointer, of: note) { return (.noteEnd, .resizeLeftRight) }
            let copies = surface.modifiers.contains(.option)
            return copies ? (.noteToCopy, .dragCopy) : (.note, .openHand)
        }
        if isShifted || desk.selects { return (.frame, .crosshair) }
        if let (_, track) = otherNote(at: pointer) {
            return (.other(track: track.id, name: track.name), .arrow)
        }
        return (.space, .arrow)
    }

    override func mouseDown(with event: NSEvent) {
        if model.activity != .stopped { model.scrolledByHand() }
        start = point(of: event)
        (hasMoved, clicked) = (false, nil)
        let isShifted = event.modifierFlags.contains(.shift)
        guard let note = note(at: start) else {
            if isShifted || desk.selects {
                if !isShifted { desk.select([], andKeep: []) }
                action = .select(from: start, kept: desk.selected)
            } else if desk.selected.count > 1 {
                // Nobody wants to lose a big selection and get a note for it.
                _ = desk.stepBack()
                action = .nothing
            } else {
                action = .add
                desk.startAdding(
                    at: surface.beat(at: start.x), pitch: surface.pitch(at: start.y))
            }
            return
        }
        if isShifted {
            desk.toggle(note)
            action = .nothing
            return
        }
        if desk.isSelected(note) { clicked = note } else { desk.select(note) }
        if isAtEnd(start, of: note) {
            action = .resize
            desk.startResizing(note)
        } else {
            action = .move
            if !event.modifierFlags.contains(.option) { NSCursor.closedHand.set() }
            desk.startMoving(note, copies: event.modifierFlags.contains(.option))
        }
    }

    override func mouseDragged(with event: NSEvent) {
        if autoscroll(with: event) { surface.stayHere() }
        let point = point(of: event)
        if !hasMoved, hypot(point.x - start.x, point.y - start.y) < Self.slop { return }
        hasMoved = true
        pointer = nil
        surface.pointedPitch = surface.pitch(at: point.y)
        let beats = surface.beat(at: point.x - start.x)
        switch action {
        case .add: desk.adding(to: surface.beat(at: point.x), snaps: snaps(event))
        case .move:
            let steps = surface.pitch(at: point.y) - surface.pitch(at: start.y)
            desk.moving(by: beats, steps: steps, snaps: snaps(event))
        case .resize: desk.resizing(by: beats, snaps: snaps(event))
        case .select(let corner, let kept):
            let frame = CGRect(
                x: min(corner.x, point.x), y: min(corner.y, point.y),
                width: abs(corner.x - point.x), height: abs(corner.y - point.y))
            selectionFrame = frame
            desk.select(
                desk.notes.filter { surface.frame(of: $0).intersects(frame) }, andKeep: kept)
            needsDisplay = true
        case .nothing: break
        }
    }

    override func mouseUp(with event: NSEvent) {
        switch action {
        case .add: desk.letGo()
        case .move, .resize:
            if hasMoved {
                desk.letGo()
            } else {
                desk.touched()
                if let clicked { desk.select(clicked) }
            }
        case .select, .nothing: break
        }
        (action, selectionFrame) = (.nothing, nil)
        pointer = point(of: event)
        showPointer()
    }

    override func rightMouseDown(with event: NSEvent) {
        if event.clickCount == 2, let (note, track) = otherNote(at: point(of: event)) {
            desk.open(note, on: track)
        } else {
            super.rightMouseDown(with: event)
        }
    }

    override func menu(for event: NSEvent) -> NSMenu? {
        let point = point(of: event)
        // A menu would take the second click of a double right-click.
        guard otherNote(at: point) == nil else { return nil }
        var items = [("Select All", #selector(selectAllNotes))]
        if let note = note(at: point) {
            if !desk.isSelected(note) { desk.select(note) }
            items = [
                ("Copy", #selector(copyNotes)), ("Duplicate", #selector(duplicateNotes)),
                ("Split", #selector(splitNotes)), ("Quantize", #selector(quantizeNotes)),
                ("Delete", #selector(removeNotes)),
            ]
        } else if desk.canPaste {
            pastePlace = surface.beat(at: point.x)
            items.insert(("Paste Here", #selector(pasteNotes)), at: 0)
        }
        let menu = NSMenu()
        for (title, action) in items {
            menu.addItem(withTitle: title, action: action, keyEquivalent: "").target = self
        }
        return menu
    }

    @objc private func splitNotes() { desk.split() }
    @objc private func selectAllNotes() { desk.selectAll() }
    @objc private func copyNotes() { desk.copy() }
    @objc private func pasteNotes() { desk.paste(at: pastePlace) }
    @objc private func removeNotes() { desk.remove() }
    @objc private func duplicateNotes() { desk.duplicate() }
    @objc private func quantizeNotes() { desk.quantize(strength: 1) }

    override func scrollWheel(with event: NSEvent) {
        if !surface.zoomed(with: event) { super.scrollWheel(with: event) }
    }

    override func magnify(with event: NSEvent) { surface.magnify(with: event) }

    // The picture.

    override func draw(_ dirtyRect: NSRect) {
        drawRows()
        drawLines()
        for (track, notes) in desk.otherNotes {
            let isPointedAt = desk.pointed == .other(track: track.id, name: track.name)
            let presence = isPointedAt ? 0.5 : 0.22
            NSColor(Look.color(of: track.instrument)).withAlphaComponent(presence).setFill()
            for note in notes {
                let frame = surface.frame(of: note)
                if frame.intersects(bounds) { shape(frame).fill() }
            }
        }
        drawNewNote()
        for note in desk.notes { draw(note) }
        if let selectionFrame {
            NSColor(Look.bone).withAlphaComponent(0.12).setFill()
            selectionFrame.fill()
            NSColor(Look.bone).setStroke()
            NSBezierPath(rect: selectionFrame.insetBy(dx: 0.5, dy: 0.5)).stroke()
        }
    }

    private func shape(_ frame: CGRect) -> NSBezierPath {
        let corner = min(Look.Radius.small, frame.width / 2)
        return NSBezierPath(roundedRect: frame, xRadius: corner, yRadius: corner)
    }

    private func drawRows() {
        NSColor(Look.panel).setFill()
        bounds.fill()
        for pitch in surface.pitch(at: bounds.maxY)...surface.pitch(at: bounds.minY) {
            let row = CGRect(
                x: bounds.minX, y: surface.y(of: pitch), width: bounds.width,
                height: PianoRollSurfaceView.rowHeight)
            if Self.isBlack(pitch) {
                NSColor(Look.ground).setFill()
                row.fill()
            }
            // Below each C, and between E and F, where two white keys touch.
            if pitch % 12 == 0 || pitch % 12 == 5 {
                NSColor(pitch % 12 == 0 ? Look.line : Look.raised).setFill()
                CGRect(x: row.minX, y: row.maxY - 1, width: row.width, height: 1).fill()
            }
        }
    }

    private func drawLines() {
        for line in surface.lines() {
            let color = NSColor(line.isBar ? Look.soft : line.isBeat ? Look.line : Look.raised)
            color.withAlphaComponent(line.isBar ? 0.55 : 1).setFill()
            CGRect(x: line.x, y: bounds.minY, width: 1, height: bounds.height).fill()
        }
        NSColor(Look.bone).withAlphaComponent(0.6).setFill()
        for marker in model.song.markers {
            CGRect(
                x: surface.x(of: marker.beat), y: bounds.minY, width: 1, height: bounds.height
            ).fill()
        }
    }

    /// Shows where a click would put a note.
    private func drawNewNote() {
        guard let pointer, desk.selected.count < 2, pointed.0 != .frame,
            note(at: pointer) == nil
        else { return }
        let note = desk.newNote(
            at: surface.beat(at: pointer.x), pitch: surface.pitch(at: pointer.y))
        color.withAlphaComponent(0.16).setFill()
        color.withAlphaComponent(0.55).setStroke()
        let frame = shape(surface.frame(of: note).insetBy(dx: 0.5, dy: 0.5))
        frame.fill()
        frame.stroke()
    }

    /// The harder a note is played, the stronger its colour.
    private func draw(_ note: RollNote) {
        let frame = surface.frame(of: note)
        guard frame.intersects(bounds) else { return }
        let presence = 0.4 + 0.6 * note.strength
        // So that no line shines through.
        NSColor(Look.ground).setFill()
        shape(frame).fill()
        color.withAlphaComponent(presence).setFill()
        shape(frame).fill()
        if desk.isSelected(note) {
            let ring = shape(frame.insetBy(dx: 1, dy: 1))
            ring.lineWidth = 2
            NSColor(Look.ink).setStroke()
            ring.stroke()
        }
        if frame.width >= 32 {
            write(
                note.name, at: CGPoint(x: frame.minX + 6, y: frame.minY),
                color: presence > 0.68 ? Look.onBright : Look.ink, isStrong: true)
        }
    }
}

/// The piano at the left. A click plays a key.
private final class RollKeysView: RollArea {
    override init(surface: PianoRollSurfaceView) {
        super.init(surface: surface)
        // A piano looks the same in both themes.
        appearance = NSAppearance(named: .darkAqua)
        setAccessibilityLabel("Piano")
    }

    override var pointed: (PianoRollDesk.Pointed, NSCursor) { (.piano, .pointingHand) }

    override func mouseMoved(with event: NSEvent) {
        super.mouseMoved(with: event)
        surface.pointedPitch = pitch(of: event)
    }

    private func pitch(of event: NSEvent) -> Int {
        surface.pitch(at: point(of: event).y + surface.visible.minY)
    }

    override func mouseDown(with event: NSEvent) { mouseDragged(with: event) }

    override func mouseDragged(with event: NSEvent) {
        surface.pointedPitch = pitch(of: event)
        desk.hear(pitch(of: event))
    }

    override func mouseUp(with event: NSEvent) {
        desk.hear(nil)
        surface.pointedPitch = nil
    }

    override func draw(_ dirtyRect: NSRect) {
        NSColor(Look.ink).setFill()
        bounds.fill()
        let (top, row) = (surface.visible.minY, PianoRollSurfaceView.rowHeight)
        let blackWidth = bounds.width * 0.58
        for pitch in surface.pitch(at: top + bounds.height)...surface.pitch(at: top) {
            let y = surface.y(of: pitch) - top
            let isPointedAt = pitch == surface.pointedPitch
            if Self.isBlack(pitch) {
                NSColor(Look.line).setFill()
                CGRect(x: 0, y: y + row / 2, width: bounds.width, height: 1).fill()
                (isPointedAt ? color : NSColor(Look.ground)).setFill()
                CGRect(x: 0, y: y, width: blackWidth, height: row).fill()
            } else {
                if isPointedAt {
                    color.setFill()
                    CGRect(x: 0, y: y, width: bounds.width, height: row - 1).fill()
                }
                if pitch % 12 == 0 || pitch % 12 == 5 {
                    NSColor(Look.line).setFill()
                    CGRect(x: 0, y: y + row - 1, width: bounds.width, height: 1).fill()
                }
            }
            if pitch % 12 == 0 || (isPointedAt && !Self.isBlack(pitch)) {
                write(
                    RollNote.name(of: pitch), at: CGPoint(x: bounds.width - 26, y: y + 1),
                    color: Look.onBright, isStrong: true)
            }
        }
        NSColor(Look.line).setFill()
        CGRect(x: bounds.width - 1, y: 0, width: 1, height: bounds.height).fill()
    }
}

/// The bar numbers. A click moves the playhead.
private final class RollRulerView: RollArea {
    override var pointed: (PianoRollDesk.Pointed, NSCursor) { (.bars, .pointingHand) }

    override func mouseDown(with event: NSEvent) {
        let beat = surface.beat(at: point(of: event).x + surface.visible.minX)
        model.send(.setPlayhead(bar: Int(max(beat, 0) / 4)))
        desk.pasteAtPlayhead()
    }

    override func draw(_ dirtyRect: NSRect) {
        NSColor(Look.ground).setFill()
        bounds.fill()
        let left = surface.visible.minX
        if let status = model.status, let loop = status.loopBars {
            let region = CGRect(
                x: surface.x(of: Double(status.playheadBar * 4)) - left, y: 0,
                width: surface.x(of: Double(loop * 4)), height: bounds.height)
            NSColor(Look.bone).withAlphaComponent(0.1).setFill()
            region.fill()
            NSColor(Look.bone).setFill()
            CGRect(x: region.minX, y: 0, width: region.width, height: 3).fill()
        }
        let perBeat = surface.desk.pointsPerBeat
        // Single beats only have numbers if there is room for them.
        let step = perBeat >= 60 ? 1 : perBeat * 4 >= 40 ? 4 : 16
        let first = Int(surface.beat(at: left)) / step * step
        let last = Int(surface.beat(at: left + bounds.width)) + 1
        for beat in stride(from: first, through: last, by: step) {
            let x = surface.x(of: Double(beat)) - left
            let isBar = beat % 4 == 0
            NSColor(isBar ? Look.soft : Look.line).setFill()
            CGRect(x: x, y: isBar ? 0 : 18, width: 1, height: bounds.height).fill()
            write(
                isBar ? "\(beat / 4 + 1)" : "\(beat / 4 + 1).\(beat % 4 + 1)",
                at: CGPoint(x: x + 6, y: 8), color: isBar ? Look.ink : Look.soft, isStrong: isBar)
        }
        // Only the exact place while it rests. The line over the notes shows where it plays.
        if model.activity == .stopped {
            NSColor(Look.ink).setFill()
            CGRect(x: surface.x(of: model.beat) - left - 1, y: 0, width: 2, height: bounds.height)
                .fill()
        }
    }
}

/// How hard each note is played. Drag a bar, or draw over several.
private final class RollVelocityView: RollArea {
    private enum Action {
        case change(from: Double)
        case paint
    }

    private var action = Action.paint
    private var last = CGPoint.zero

    private static let margin = 10.0
    private static let reach = 6.0

    override var pointed: (PianoRollDesk.Pointed, NSCursor) { (.velocity, .resizeUpDown) }

    private var space: Double { bounds.height - 2 * Self.margin }
    private var left: Double { surface.visible.minX - PianoRollSurfaceView.keysWidth }

    private func strength(at y: Double) -> Double { 1 - (y - Self.margin) / space }

    private func x(of note: RollNote) -> Double { surface.x(of: note.beat) - left }

    private func notes(near x: Double) -> [RollNote] {
        desk.notes.filter { abs(self.x(of: $0) + 3 - x) <= Self.reach }
    }

    override func mouseDown(with event: NSEvent) {
        last = point(of: event)
        let touched = notes(near: last.x)
        // The notes of a chord lie on top of each other here, so a selected one goes first.
        if touched.contains(where: desk.isSelected) {
            action = .change(from: last.y)
            desk.startChanging(desk.selected)
        } else {
            action = .paint
            for note in touched { desk.paint(strength(at: last.y), on: note) }
        }
    }

    override func mouseDragged(with event: NSEvent) {
        let point = point(of: event)
        switch action {
        case .change(let start): desk.louder(by: (start - point.y) / space)
        case .paint:
            if abs(point.x - last.x) < Self.reach / 2 {
                for note in notes(near: point.x) { desk.paint(strength(at: point.y), on: note) }
                // `last` stays, so that a slow pointer gets past a note too.
                return
            }
            let way = min(last.x, point.x)...max(last.x, point.x)
            for note in desk.notes where way.contains(x(of: note) + 3) {
                // As high as the pointer was when it passed the note.
                let part = (x(of: note) + 3 - last.x) / (point.x - last.x)
                desk.paint(strength(at: last.y + (point.y - last.y) * part), on: note)
            }
        }
        last = point
    }

    override func mouseUp(with event: NSEvent) { desk.letGo() }

    override func draw(_ dirtyRect: NSRect) {
        NSColor(Look.ground).setFill()
        bounds.fill()
        NSGraphicsContext.saveGraphicsState()
        CGRect(
            x: PianoRollSurfaceView.keysWidth, y: 0, width: bounds.width, height: bounds.height
        ).clip()
        for line in surface.lines() where line.isBeat {
            NSColor(line.isBar ? Look.line : Look.raised).setFill()
            CGRect(x: line.x - left, y: 0, width: 1, height: bounds.height).fill()
        }
        let notes = desk.notes
        // The selected ones last, so that they are on top.
        for note in notes.filter({ !desk.isSelected($0) }) + notes.filter(desk.isSelected) {
            let x = x(of: note)
            guard x > -10, x < bounds.width + 10 else { continue }
            let height = max(note.strength * space, 2)
            let bar = CGRect(
                x: x, y: bounds.height - Self.margin - height, width: 6, height: height)
            (desk.isSelected(note) ? NSColor(Look.ink) : color).setFill()
            NSBezierPath(roundedRect: bar, xRadius: 3, yRadius: 3).fill()
        }
        NSGraphicsContext.restoreGraphicsState()
        NSColor(Look.panel).setFill()
        CGRect(x: 0, y: 0, width: PianoRollSurfaceView.keysWidth, height: bounds.height).fill()
        write("Velocity", at: CGPoint(x: 14, y: bounds.midY - 8), color: Look.soft)
        NSColor(Look.line).setFill()
        CGRect(x: 0, y: 0, width: bounds.width, height: 1).fill()
    }
}
