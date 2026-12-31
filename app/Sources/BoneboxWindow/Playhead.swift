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
        PlayheadView(model: model, movesTimeline: movesTimeline)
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

    private let model: AppModel
    private let movesTimeline: Bool
    private let line = CALayer()
    private var screenLink: CADisplayLink?
    private var last: CFTimeInterval?
    private var scrollWatcher: (any NSObjectProtocol)?

    init(model: AppModel, movesTimeline: Bool) {
        self.model = model
        self.movesTimeline = movesTimeline
        super.init(frame: .zero)
        wantsLayer = true
        line.backgroundColor = NSColor(Look.ink).cgColor
        layer?.addSublayer(line)
        setAccessibilityElement(false)
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("There is no storyboard") }

    isolated deinit {
        if let scrollWatcher { NotificationCenter.default.removeObserver(scrollWatcher) }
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
                MainActor.assumeIsolated { model?.scrolledByHand() }
            }
        }
    }

    /// Starts to move again, after it rested because nothing happened.
    func wake() {
        screenLink?.isPaused = false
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
        let place = model.beat(at: .now) * model.pointsPerBeat
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        line.frame = CGRect(x: place - 1, y: 0, width: 2, height: bounds.height)
        CATransaction.commit()
        let isGliding =
            movesTimeline && (model.follows || !isPlaced) && glide(to: place, after: seconds)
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
    private var isPlaced = false
}
