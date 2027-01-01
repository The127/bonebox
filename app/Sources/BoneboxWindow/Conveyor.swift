import AppKit
import SwiftUI

/// What changes on the strip while the song plays. It only changes a few times a second, and
/// everything in between is movement.
@MainActor
@Observable
final class Belt {
    /// The pieces of the strip that are in view, and the next one.
    fileprivate(set) var tiles = 0..<1
    /// The notes that are played right now, by their place in the list.
    fileprivate(set) var playing: [Int] = []
    /// Where the song is when `playing` changed.
    fileprivate(set) var beat = 0.0
    fileprivate(set) var rest: String?

    /// How wide a piece is. A small one is drawn before anybody sees that it takes a moment.
    static let tile = 400.0
}

/// Moves a strip of notes below the line with every picture that the screen shows.
///
/// To draw all notes again for each picture takes most of the time that there is, and then
/// pictures get lost and the notes stutter. Here they are drawn once, and the graphics chip
/// moves them.
struct Conveyor<Strip: View>: NSViewRepresentable {
    let model: AppModel
    let pointsPerBeat: Double
    /// Where "now" is, from the left.
    let now: Double
    /// How long the strip is, in points.
    let length: Double
    /// Gets the beat and the width of the view, before the strip moves there.
    var follow: (Double, Double) -> Void = { _, _ in }
    @ViewBuilder let strip: Strip

    func makeNSView(context: Context) -> ConveyorView<Strip> { ConveyorView(strip: strip) }

    func updateNSView(_ view: ConveyorView<Strip>, context: Context) {
        // Reading these makes SwiftUI call this again when one of them changes. While the song
        // plays, the view moves by itself.
        _ = (model.activity == .stopped ? model.beat : 0, model.notesEarlierMs)
        view.update(self)
    }
}

final class ConveyorView<Strip: View>: NSView {
    private let host: NSHostingView<Strip>
    private var conveyor: Conveyor<Strip>?
    private var screenLink: CADisplayLink?

    init(strip: Strip) {
        host = NSHostingView(rootView: strip)
        super.init(frame: .zero)
        wantsLayer = true
        clipsToBounds = true
        host.sizingOptions = []
        addSubview(host)
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("There is no storyboard") }

    override var isFlipped: Bool { true }
    override func hitTest(_ point: NSPoint) -> NSView? { nil }

    override func viewDidMoveToWindow() {
        super.viewDidMoveToWindow()
        screenLink?.invalidate()
        screenLink = nil
        guard window != nil else { return }
        let screenLink = displayLink(target: self, selector: #selector(showNextPicture))
        screenLink.add(to: .main, forMode: .common)
        self.screenLink = screenLink
    }

    override func layout() {
        super.layout()
        fit()
        wake()
    }

    func update(_ conveyor: Conveyor<Strip>) {
        self.conveyor = conveyor
        host.rootView = conveyor.strip
        fit()
        wake()
    }

    /// Only the next picture moves the strip. AppKit crashes if something changes while it
    /// puts the views in their places.
    private func wake() { screenLink?.isPaused = false }

    private func fit() {
        guard let conveyor else { return }
        let frame = CGRect(x: 0, y: 0, width: conveyor.length, height: bounds.height)
        if host.frame != frame { host.frame = frame }
    }

    @objc private func showNextPicture(_ link: CADisplayLink) {
        // For the moment when people see it, and not for now.
        show(at: .now + (link.targetTimestamp - CACurrentMediaTime()))
        if conveyor?.model.activity == .stopped { link.isPaused = true }
    }

    private func show(at date: Date) {
        guard let conveyor, bounds.width > 0 else { return }
        let beat = conveyor.model.beatToPlay(at: date)
        conveyor.follow(beat, bounds.width)
        setBoundsOrigin(
            NSPoint(x: beat * conveyor.pointsPerBeat - bounds.width * conveyor.now, y: 0))
    }
}

extension Belt {
    /// Says what is in view and what is played at this beat.
    func follow(
        _ beat: Double, width: Double, now: Double, pointsPerBeat: Double, part: Notes.Track,
        symbols: [Sheet.Symbol]?
    ) {
        let left = beat * pointsPerBeat - width * now
        let first = max(Int((left / Self.tile).rounded(.down)), 0)
        let last = max(Int(((left + width) / Self.tile).rounded(.down)), 0) + 2
        if tiles != first..<max(last, first + 1) { tiles = first..<max(last, first + 1) }

        let played = part.notes.indices.filter {
            let note = part.notes[$0]
            return note.beat <= beat && beat < note.beat + note.beats
        }
        // In a score, a note can look longer than it's played.
        let current =
            symbols.map { symbols in
                symbols.indices.filter {
                    symbols[$0].beat <= beat && beat < symbols[$0].beat + symbols[$0].beats
                }
            } ?? played
        if playing != current { (playing, self.beat) = (current, beat) }

        let ahead = width * (1 - now) / pointsPerBeat
        let next = part.notes.first { $0.beat > beat }
        let isFar = next.map { $0.beat > beat + ahead } ?? true
        let text =
            played.isEmpty && isFar
            ? next.map { "Rest until bar \(Int($0.beat / 4) + 1)" } ?? "End" : nil
        if rest != text { rest = text }
    }
}
