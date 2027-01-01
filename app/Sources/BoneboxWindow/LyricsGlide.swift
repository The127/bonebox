import AppKit
import SwiftUI

/// Where the lyrics in Perform are, and the forces that move them.
///
/// They follow the song and hold on to the line that is sung, with the same magnet as the
/// timeline.
@MainActor
@Observable
final class LyricsGlide {
    /// How far the text has moved up, in points.
    private(set) var offset = 0.0
    /// The line that is sung, by its place on the page. Missing before the first one.
    private(set) var here: Int?

    /// The line below the mouse.
    private(set) var pointedLine: Int?

    /// The height of each row, from top to bottom.
    @ObservationIgnored private var rows: [Double] = []
    @ObservationIgnored var lines: [Song.Line] = []
    @ObservationIgnored private var magnet = Magnet()
    @ObservationIgnored private var speed = 0.0
    /// What is left of the way that the text jumps after it came loose.
    @ObservationIgnored private var snap = 0.0

    /// It arrives without swinging, because nobody can read a line that swings.
    private static let stiffness = 110.0
    private static let damping = 21.0

    /// Where the text belongs, with the line that is sung in its place.
    private var target: Double {
        let index = here ?? lines.firstIndex { $0.kind == .sung } ?? 0
        return rows.prefix(index).reduce(0, +)
    }

    /// The view just opened or has another size, so the text is in its place at once.
    func open(_ lines: [Song.Line], rows: [Double], at beat: Double) {
        (self.lines, self.rows, pointedLine) = (lines, rows, nil)
        var atOnce = Transaction()
        atOnce.disablesAnimations = true
        withTransaction(atOnce) { hear(beat: beat) }
        (offset, speed, snap) = (target, 0, 0)
    }

    func point(at line: Song.Line, _ isPointedAt: Bool) {
        if isPointedAt {
            pointedLine = line.id
        } else if pointedLine == line.id {
            pointedLine = nil
        }
    }

    func hear(beat: Double) {
        let now = lines.lastIndex { $0.kind == .sung && ($0.beat ?? .infinity) <= beat }
        if now != here { here = now }
    }

    /// Lets the forces work for a moment. Returns whether there is more to come.
    func move(after seconds: Double, follows: Bool) -> Bool {
        guard follows else {
            guard abs(snap) > 0.5 else { return false }
            let step = snap * min(seconds * 16, 1)
            snap -= step
            shift(by: step)
            return true
        }
        snap = 0
        let wanted = target + magnet.offset
        if abs(offset - wanted) < 0.3, abs(speed) < 4 {
            speed = 0
            if offset != wanted { offset = wanted }
            return false
        }
        // In small steps, because a spring explodes if a picture takes long.
        var next = offset
        for _ in 0..<4 {
            let force = (wanted - next) * Self.stiffness - speed * Self.damping
            speed += force * seconds / 4
            next += speed * seconds / 4
        }
        offset = next
        return true
    }

    /// Moves the text by hand. While nothing plays, nothing holds it.
    func drag(by step: Double, isFlick: Bool, model: AppModel) {
        guard model.activity != .stopped else {
            model.scrolledByHand()
            return shift(by: step)
        }
        let change = magnet.drag(
            by: step, distance: offset - target, isHeld: model.follows, isFlick: isFlick)
        switch change {
        case .caught:
            speed = 0
            model.followAgain()
            NSHapticFeedbackManager.defaultPerformer.perform(.alignment, performanceTime: .now)
        case .cameLoose:
            model.scrolledByHand()
            snap = (step < 0 ? -1 : 1) * (Magnet.strength - abs(offset - target))
            speed = 0
            NSHapticFeedbackManager.defaultPerformer.perform(.levelChange, performanceTime: .now)
        case nil:
            if !model.follows { shift(by: step) }
        }
    }

    func letGo() { magnet.release() }

    private func shift(by step: Double) {
        offset = min(max(offset + step, 0), max(rows.dropLast().reduce(0, +), 0))
    }
}

/// Moves the lyrics with every picture that the screen shows, and takes the scrolling.
struct LyricsGlider: NSViewRepresentable {
    let model: AppModel
    let glide: LyricsGlide

    func makeNSView(context: Context) -> LyricsGliderView {
        LyricsGliderView(model: model, glide: glide)
    }

    func updateNSView(_ view: LyricsGliderView, context: Context) {
        // Reading these makes SwiftUI call this again when one of them changes. While the song
        // plays, the view moves by itself.
        _ = (model.activity == .stopped ? model.beat : 0, model.follows, model.song)
        view.wake()
    }
}

final class LyricsGliderView: NSView {
    private let model: AppModel
    private let glide: LyricsGlide
    private var screenLink: CADisplayLink?
    private var last: CFTimeInterval?
    private var scrollWatcher: Any?

    init(model: AppModel, glide: LyricsGlide) {
        (self.model, self.glide) = (model, glide)
        super.init(frame: .zero)
        setAccessibilityElement(false)
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("There is no storyboard") }

    isolated deinit {
        if let scrollWatcher { NSEvent.removeMonitor(scrollWatcher) }
    }

    /// Clicks go to the lines.
    override func hitTest(_ point: NSPoint) -> NSView? { nil }

    override func viewDidMoveToWindow() {
        super.viewDidMoveToWindow()
        screenLink?.invalidate()
        screenLink = nil
        guard window != nil else { return }
        let screenLink = displayLink(target: self, selector: #selector(showNextPicture))
        screenLink.add(to: .main, forMode: .common)
        self.screenLink = screenLink
        if scrollWatcher == nil {
            scrollWatcher = NSEvent.addLocalMonitorForEvents(matching: .scrollWheel) {
                [weak self] event in
                MainActor.assumeIsolated { self?.take(event) ?? false } ? nil : event
            }
        }
    }

    func wake() { screenLink?.isPaused = false }

    private func take(_ event: NSEvent) -> Bool {
        guard window != nil, event.window === window,
            bounds.contains(convert(event.locationInWindow, from: nil))
        else { return false }
        let y = event.scrollingDeltaY
        let isWheel = event.phase == [] && event.momentumPhase == []
        glide.drag(
            by: event.hasPreciseScrollingDeltas ? -y : -y * 10,
            isFlick: event.momentumPhase != [], model: model)
        if event.phase == .ended || event.phase == .cancelled || isWheel { glide.letGo() }
        wake()
        return true
    }

    @objc private func showNextPicture(_ link: CADisplayLink) {
        let seconds = min(link.timestamp - (last ?? link.timestamp), 0.1)
        last = link.timestamp
        glide.hear(beat: model.beatToPlay(at: .now))
        let isMoving = glide.move(after: seconds, follows: model.follows)
        if !isMoving, model.activity == .stopped {
            link.isPaused = true
            last = nil
        }
    }
}
