import AppKit
import BoneboxLook
import SwiftUI

/// The line that shows where the song is. While you follow the song, it stays in
/// place and the song glides past below it.
///
/// This moves with every picture that the screen shows. SwiftUI would build the
/// whole timeline again each time, so it talks to AppKit directly.
struct Playhead: NSViewRepresentable {
    let model: AppModel
    /// Whether it also moves the timeline. Only one of them may do that.
    var movesTimeline = false

    func makeNSView(context: Context) -> PlayheadView {
        PlayheadView(model: model, movesTimeline: movesTimeline) { [model] in model.pointsPerBeat }
    }

    func updateNSView(_ view: PlayheadView, context: Context) {
        // Reading these makes SwiftUI call this again when one of them changes.
        _ = (model.beat, model.activity, model.follows, model.pointsPerBeat)
        view.wake()
    }
}

final class PlayheadView: NSView {
    /// Where the playhead stays while the song glides past, from the left.
    private static let place = 0.3
    /// How fast it catches up after a jump. It gets there in about half a second.
    private static let catchUp = 7.0
    /// A spring for the magnet. It's a little too soft to stop at once, so that you see how
    /// the view snaps.
    private static let stiffness = 420.0
    private static let damping = 24.0

    private let model: AppModel
    private let movesTimeline: Bool
    /// The piano roll has its own zoom.
    private let pointsPerBeat: () -> Double
    private let line = CALayer()
    private var screenLink: CADisplayLink?
    private var last: CFTimeInterval?
    private var scrollWatcher: (any NSObjectProtocol)?
    private var dragWatcher: Any?
    private var magnet = Magnet()
    /// Where the spring is, from the place at the playhead, and how fast it moves.
    private var spring = (offset: 0.0, speed: 0.0)
    private var dragsSideways: Bool?

    init(
        model: AppModel, movesTimeline: Bool, startsAtPlayhead: Bool = true,
        pointsPerBeat: @escaping () -> Double
    ) {
        self.model = model
        self.movesTimeline = movesTimeline
        self.pointsPerBeat = pointsPerBeat
        isPlaced = !startsAtPlayhead
        super.init(frame: .zero)
        wantsLayer = true
        layer?.addSublayer(line)
        setAccessibilityElement(false)
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("There is no storyboard") }

    isolated deinit {
        if let scrollWatcher { NotificationCenter.default.removeObserver(scrollWatcher) }
        if let dragWatcher { NSEvent.removeMonitor(dragWatcher) }
    }

    /// A layer keeps its colour, so it needs the new one when the theme changes.
    override func viewDidChangeEffectiveAppearance() {
        super.viewDidChangeEffectiveAppearance()
        effectiveAppearance.performAsCurrentDrawingAppearance {
            line.backgroundColor = NSColor(Look.ink).cgColor
        }
    }

    /// Clicks go to the bars below.
    override func hitTest(_ point: NSPoint) -> NSView? { nil }

    override func viewDidMoveToWindow() {
        super.viewDidMoveToWindow()
        screenLink?.invalidate()
        screenLink = nil
        guard window != nil else { return }
        let screenLink = displayLink(target: self, selector: #selector(showNextPicture))
        screenLink.add(to: .main, forMode: .common)
        self.screenLink = screenLink
        if movesTimeline, scrollWatcher == nil, let timeline = enclosingScrollView {
            scrollWatcher = NotificationCenter.default.addObserver(
                forName: NSScrollView.willStartLiveScrollNotification, object: timeline,
                queue: .main
            ) { [weak model] _ in
                MainActor.assumeIsolated {
                    // While the song plays, the magnet decides.
                    if model?.activity == .stopped { model?.scrolledByHand() }
                }
            }
            dragWatcher = NSEvent.addLocalMonitorForEvents(matching: .scrollWheel) {
                [weak self] event in
                MainActor.assumeIsolated { self?.take(event) ?? false } ? nil : event
            }
        }
    }

    /// Moves the timeline itself while the song plays, because the scroll view knows
    /// nothing about the magnet. Returns whether the event was for this.
    private func take(_ event: NSEvent) -> Bool {
        guard model.activity != .stopped, let timeline = enclosingScrollView,
            event.window === window, window != nil,
            timeline.bounds.contains(timeline.convert(event.locationInWindow, from: nil))
        else { return false }
        if event.phase == .began || event.phase == .mayBegin { dragsSideways = nil }
        let (x, y) = (event.scrollingDeltaX, event.scrollingDeltaY)
        if dragsSideways == nil, x != 0 || y != 0 { dragsSideways = abs(x) > abs(y) }
        let isWheel = event.phase == [] && event.momentumPhase == []
        guard isWheel ? abs(x) > abs(y) : dragsSideways ?? false else { return false }

        drag(by: event.hasPreciseScrollingDeltas ? -x : -x * 10, isFlick: event.momentumPhase != [])
        if event.phase == .ended || event.phase == .cancelled || isWheel { letGo() }
        return true
    }

    /// Moves the view by hand. The song plays.
    func drag(by step: Double, isFlick: Bool) {
        guard let place = placeOfView() else { return }
        let isHeld = model.follows
        let distance = place.now - place.target
        // The view always follows a little late, so the spring starts from there.
        if isHeld, magnet.pull == 0, spring == (0, 0) { spring.offset = distance }
        switch magnet.drag(by: step, distance: distance, isHeld: isHeld, isFlick: isFlick) {
        case .caught:
            // It keeps its speed, so it swings through a little.
            spring = (distance + step, step * 60)
            model.followAgain()
            NSHapticFeedbackManager.defaultPerformer.perform(.alignment, performanceTime: .now)
        case .cameLoose:
            model.scrolledByHand()
            // Whatever it was held back by comes free at once.
            snap = (step < 0 ? -1 : 1) * (Magnet.strength - abs(spring.offset))
            spring = (0, 0)
            NSHapticFeedbackManager.defaultPerformer.perform(.levelChange, performanceTime: .now)
        case nil:
            if !isHeld { move(to: place.now + step) }
        }
        wake()
    }

    /// The fingers are gone. If the view is still held, it springs back.
    func letGo() {
        magnet.release()
    }

    /// What is left of the way that the view jumps after it came loose.
    private var snap = 0.0

    private func placeOfView() -> (now: Double, target: Double, end: Double)? {
        guard let timeline = enclosingScrollView, let song = timeline.documentView else {
            return nil
        }
        let clip = timeline.contentView.bounds
        let end = max(song.frame.width - clip.width, 0)
        let playhead = model.beat(at: .now) * pointsPerBeat()
        let target = min(max(playhead - clip.width * Self.place, 0), end)
        // Written out, because older compilers don't convert the parts of a tuple.
        return (now: Double(clip.origin.x), target: Double(target), end: Double(end))
    }

    private func move(to x: Double) {
        guard let timeline = enclosingScrollView, let end = placeOfView()?.end else { return }
        let clip = timeline.contentView
        clip.setBoundsOrigin(NSPoint(x: min(max(x, 0), end), y: clip.bounds.origin.y))
        timeline.reflectScrolledClipView(clip)
    }

    /// Lets the forces work for a moment. Returns whether they had something to do.
    private func pull(after seconds: Double) -> Bool {
        guard model.activity != .stopped, let place = placeOfView() else { return false }
        if !model.follows {
            guard abs(snap) > 0.5 else { return false }
            let step = snap * min(seconds * 16, 1)
            snap -= step
            move(to: place.now + step)
            return true
        }
        snap = 0
        let wanted = magnet.offset
        let isResting =
            abs(spring.offset - wanted) < 0.3 && abs(spring.speed) < 4 && wanted == 0
        if isResting {
            spring = (0, 0)
            return false
        }
        // In small steps, because a spring explodes if a picture takes long.
        for _ in 0..<4 {
            let time = seconds / 4
            let force = (wanted - spring.offset) * Self.stiffness - spring.speed * Self.damping
            spring.speed += force * time
            spring.offset += spring.speed * time
        }
        move(to: place.target + spring.offset)
        return true
    }

    /// Starts to move again, after it rested because nothing happened.
    func wake() {
        screenLink?.isPaused = false
        // The first picture of the screen can take a while after the view opened.
        if model.activity == .stopped { placeLine() }
    }

    private func placeLine() {
        let place = model.beat(at: .now) * pointsPerBeat()
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        line.frame = CGRect(x: place - 1, y: 0, width: 2, height: bounds.height)
        CATransaction.commit()
    }

    @objc private func showNextPicture(_ link: CADisplayLink) {
        let seconds = min(link.timestamp - (last ?? link.timestamp), 0.1)
        last = link.timestamp
        let isMoving = show(after: seconds)
        if !isMoving {
            link.isPaused = true
            last = nil
        }
    }

    /// Returns whether there is more to come.
    func show(after seconds: Double) -> Bool {
        placeLine()
        let place = model.beat(at: .now) * pointsPerBeat()
        let isPulled = movesTimeline && pull(after: seconds)
        let isGliding =
            movesTimeline && !isPulled && (model.follows || !isPlaced)
            && glide(to: place, after: seconds)
        return model.activity != .stopped || isGliding
    }

    private func glide(to place: Double, after seconds: Double) -> Bool {
        guard let timeline = enclosingScrollView, let song = timeline.documentView else {
            return false
        }
        let clip = timeline.contentView
        let now = clip.bounds.origin.x
        let width = clip.bounds.width
        // While nothing plays, the timeline only moves if the playhead is out of view.
        let isSeen = place >= now && place <= now + width
        if model.activity == .stopped, isSeen, last != nil, !isCatchingUp {
            isPlaced = true
            return false
        }

        let end = max(song.frame.width - width, 0)
        let target = min(max(place - width * Self.place, 0), end)
        let distance = target - now
        isCatchingUp = abs(distance) > 0.5
        // At least half a point, because the screen rounds smaller steps away.
        // A timeline that just opened is in the right place at once.
        let share = isPlaced ? min(seconds * Self.catchUp, 1) : 1
        isPlaced = isPlaced || (width > 0 && end > 0)
        let step = max(abs(distance) * share, min(abs(distance), 0.5))
        let next = now + (distance < 0 ? -step : step)
        clip.setBoundsOrigin(NSPoint(x: next, y: clip.bounds.origin.y))
        timeline.reflectScrolledClipView(clip)
        return isCatchingUp
    }

    private var isCatchingUp = false
    /// Whether the timeline was moved to the playhead since it opened.
    private var isPlaced: Bool
}
